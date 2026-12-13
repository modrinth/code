import type { FlagOutcome, ProjectFlagRunResult } from '@modrinth/api-client'

import { tuningOutcomes } from './tuning/resolve-checks.ts'

const flagOutcomes = new Set<string>(tuningOutcomes.filter((value) => value !== 'approved'))

/** Outcome names in run files recorded before Labrinth renamed them. */
const legacyFlagOutcomes: Readonly<Record<string, FlagOutcome>> = {
	withheld: 'withhold',
	manual_review: 'manual_review_low',
}

function knownFlagOutcome(value: unknown) {
	return (
		typeof value === 'string' &&
		(flagOutcomes.has(value) || Object.hasOwn(legacyFlagOutcomes, value))
	)
}

/** Renames legacy flag outcomes in place, so the rest of the frontend sees only current names. */
function renameLegacyOutcomes(row: ProjectFlagRunResult) {
	const flagLists = [row.effective_flags, ...Object.values(row.rules).map((rule) => rule.flags)]
	for (const flag of flagLists.flat()) {
		const outcome: string = flag.flag_outcome
		if (Object.hasOwn(legacyFlagOutcomes, outcome)) flag.flag_outcome = legacyFlagOutcomes[outcome]
	}
}

export interface ReviewLabel {
	review_outcome: 'approved' | 'rejected' | 'withheld'
	issue_ids: string[] | null
}

function record(value: unknown): value is Record<string, unknown> {
	return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function scalar(value: unknown) {
	return ['string', 'number', 'boolean'].includes(typeof value)
}

function condition(value: unknown): boolean {
	if (!record(value)) return false
	if ('all' in value) return Array.isArray(value.all) && value.all.every(condition)
	if ('any' in value) return Array.isArray(value.any) && value.any.every(condition)
	if ('kind' in value)
		return (
			(value.kind === 'all' || value.kind === 'any') &&
			Array.isArray(value.conditions) &&
			value.conditions.every(condition)
		)
	const legacy = 'param' in value
	const observed = legacy ? value.value : value.project_value
	return (
		typeof (legacy ? value.param : value.name) === 'string' &&
		['>', '>=', '<', '<=', '==', '!='].includes(String(value.op)) &&
		(observed === null || scalar(observed)) &&
		scalar(legacy ? value.threshold : value.rule_value)
	)
}

function flag(value: unknown) {
	return (
		record(value) &&
		typeof value.key === 'string' &&
		knownFlagOutcome(value.flag_outcome) &&
		(value.flag_when == null || condition(value.flag_when)) &&
		(value.checks == null || (Array.isArray(value.checks) && value.checks.every(condition))) &&
		(value.details == null || (Array.isArray(value.details) && value.details.every(record)))
	)
}

function result(row: unknown): row is ProjectFlagRunResult {
	return (
		record(row) &&
		record(row.project) &&
		typeof row.project.id === 'string' &&
		row.project.id.length > 0 &&
		typeof row.project.title === 'string' &&
		(row.error === null || typeof row.error === 'string') &&
		typeof row.num_flags === 'number' &&
		Array.isArray(row.effective_flags) &&
		row.effective_flags.every(flag) &&
		record(row.rules) &&
		Object.values(row.rules).every(
			(rule) =>
				record(rule) &&
				(rule.name === null || typeof rule.name === 'string') &&
				(rule.error === null || typeof rule.error === 'string') &&
				Array.isArray(rule.log) &&
				Array.isArray(rule.flags) &&
				rule.flags.every(flag),
		)
	)
}

function label(row: Record<string, unknown>, id: string): ReviewLabel {
	const outcome = row.review_outcome
	const issues = row.issue_ids
	if (
		(outcome !== 'approved' && outcome !== 'rejected' && outcome !== 'withheld') ||
		(issues !== null && !(Array.isArray(issues) && issues.every((id) => typeof id === 'string')))
	) {
		throw new Error(`Invalid review label for project ${id}.`)
	}
	return { review_outcome: outcome, issue_ids: issues }
}

export function parseLocalRun(json: string) {
	const input: unknown = JSON.parse(json)
	const data = record(input) && record(input.run) ? { ...input.run, results: input.results } : input
	if (!record(data) || typeof data.id !== 'string' || !Array.isArray(data.results)) {
		throw new Error('Choose a run export with an id and a results array.')
	}
	if (data.name !== undefined && data.name !== null && typeof data.name !== 'string') {
		throw new Error('The run name must be text.')
	}
	const results: ProjectFlagRunResult[] = []
	const labels = new Map<string, ReviewLabel>()
	const ids = new Set<string>()
	for (const [index, row] of data.results.entries()) {
		if (record(row) && row.skipped === true) continue
		if (record(row) && record(row.project) && row.project.title === null) {
			row.project.title = row.project.id
		}
		if (!result(row)) throw new Error(`Invalid project result at row ${index + 1}.`)
		const id = row.project.id
		if (ids.has(id)) throw new Error(`Duplicate result for project ${id}.`)
		ids.add(id)
		renameLegacyOutcomes(row)
		results.push(row)
		if (record(row) && 'review_outcome' in row) labels.set(id, label(row, id))
	}
	return {
		id: data.id,
		name: normalizeRunName(data.name),
		startedAt: typeof data.started_at === 'string' ? data.started_at : null,
		local: { results, projects: [] },
		labels,
	}
}

/** A run name with surrounding whitespace removed; null when nothing is left. */
export function normalizeRunName(name: unknown) {
	return typeof name === 'string' && name.trim() ? name.trim() : null
}

/** How a run is named in the UI: its name, or its ID when it has none. */
export function runDisplayName(run: { name: string | null; id: string }) {
	return run.name ?? run.id
}

export type LoadedLocalRun = ReturnType<typeof parseLocalRun> & {
	filename: string
	/** ID of the saved copy in this browser. */
	localId: string
}

/** A run file saved in this browser, as listed in the run history. */
export interface LocalRunSummary {
	localId: string
	/** ID of the server run the file was exported from. */
	runId: string
	/** The file's name for the run, or the one it was renamed to here. */
	name: string | null
	filename: string
	/** When the exported run started, if the file records it. */
	startedAt: string | null
	savedAt: string
	projects: number
	reviewed: number
}

/** Key-value storage that keeps local runs, such as an IndexedDB object store. */
export interface LocalRunStorage {
	get<T>(key: string): Promise<T | null>
	put(key: string, value: unknown): Promise<void>
	delete(key: string): Promise<void>
}

const LOCAL_RUNS_INDEX_KEY = 'index'

function readableError(cause: unknown) {
	if (cause instanceof SyntaxError) return 'The file contains invalid JSON.'
	return cause instanceof Error ? cause.message : String(cause)
}

async function readLocalRun(file: Blob) {
	try {
		return parseLocalRun(await file.text())
	} catch (cause) {
		throw new Error(readableError(cause))
	}
}

/**
 * Run files saved in storage. Each file is kept exactly as opened, so its results are read and
 * checked again on every load; the run's name lives in the index, so renaming never rewrites it.
 */
export function createLocalRunStore(storage: LocalRunStorage) {
	async function list() {
		const index = (await storage.get<LocalRunSummary[]>(LOCAL_RUNS_INDEX_KEY)) ?? []
		return index.map((entry) => ({ ...entry, name: entry.name ?? null }))
	}

	async function load(localId: string): Promise<LoadedLocalRun | null> {
		const summary = (await list()).find((run) => run.localId === localId)
		const file = await storage.get<Blob>(localId)
		if (!summary || !file) return null
		return {
			...(await readLocalRun(file)),
			name: summary.name,
			filename: summary.filename,
			localId,
		}
	}

	/** Reads a run export and saves it, replacing an earlier copy of the same file. Throws a readable error when the file is not a valid run. */
	async function save(file: File): Promise<LoadedLocalRun> {
		const run = await readLocalRun(file)
		const index = await list()
		const replaced = index.filter((entry) => entry.runId === run.id && entry.filename === file.name)
		const localId = crypto.randomUUID()
		await storage.put(localId, file)
		await storage.put(LOCAL_RUNS_INDEX_KEY, [
			{
				localId,
				runId: run.id,
				name: run.name,
				filename: file.name,
				startedAt: run.startedAt,
				savedAt: new Date().toISOString(),
				projects: run.local.results.length,
				reviewed: run.labels.size,
			},
			...index.filter((entry) => !replaced.includes(entry)),
		] satisfies LocalRunSummary[])
		await Promise.all(replaced.map((entry) => storage.delete(entry.localId)))
		return { ...run, filename: file.name, localId }
	}

	/** Renames a saved run. A blank name clears it, so the run is shown by its ID. */
	async function rename(localId: string, name: string) {
		const index = await list()
		const summary = index.find((entry) => entry.localId === localId)
		if (!summary) throw new Error('This local run is no longer saved in this browser.')
		const renamed = { ...summary, name: normalizeRunName(name) }
		await storage.put(
			LOCAL_RUNS_INDEX_KEY,
			index.map((entry) => (entry === summary ? renamed : entry)),
		)
		return renamed
	}

	async function remove(localId: string) {
		const index = await list()
		await storage.put(
			LOCAL_RUNS_INDEX_KEY,
			index.filter((entry) => entry.localId !== localId),
		)
		await storage.delete(localId)
	}

	return { list, load, save, rename, remove }
}

export type LocalRunStore = ReturnType<typeof createLocalRunStore>
