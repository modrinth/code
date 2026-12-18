import type { FlagOutcome, ProjectFlagRunResult } from '@modrinth/api-client'

import { tuningOutcomes } from './resolve-checks.ts'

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
	/** Null when the review's issues couldn't all be identified. */
	issue_ids: string[] | null
	/**
	 * Toggles moderators picked for each issue, by issue ID, read from the label's `issues` list. Missing for
	 * labels recorded without that list, and for issues whose toggles it doesn't give.
	 */
	issue_toggle_ids?: ReadonlyMap<string, readonly string[]>
}

function record(value: unknown): value is Record<string, unknown> {
	return value !== null && typeof value === 'object' && !Array.isArray(value)
}

function strings(value: unknown): value is string[] {
	return Array.isArray(value) && value.every((item) => typeof item === 'string')
}

function scalar(value: unknown) {
	return ['string', 'number', 'boolean'].includes(typeof value)
}

const comparisons = ['>', '>=', '<', '<=', '==', '!=']

/** A value as an error message shows it: missing, a list, an object, or its JSON. */
function describe(value: unknown) {
	if (value === undefined) return 'missing'
	if (Array.isArray(value)) return 'a list'
	if (record(value)) return 'an object'
	const json = JSON.stringify(value)
	return json.length > 60 ? `${json.slice(0, 59)}…` : json
}

/** Says which field of a run file is wrong, what it holds and what it should hold. */
function invalid(path: string, value: unknown, expected: string) {
	return `${path} is ${describe(value)}, expected ${expected}`
}

/** The first problem among a list's items, each checked at its own index. */
function listProblem(
	value: unknown,
	path: string,
	item: (value: unknown, path: string) => string | null,
) {
	if (!Array.isArray(value)) return invalid(path, value, 'a list')
	for (const [index, entry] of value.entries()) {
		const problem = item(entry, `${path}[${index}]`)
		if (problem) return problem
	}
	return null
}

function conditionProblem(value: unknown, path: string): string | null {
	if (!record(value)) return invalid(path, value, 'a condition object')
	if ('all' in value) return listProblem(value.all, `${path}.all`, conditionProblem)
	if ('any' in value) return listProblem(value.any, `${path}.any`, conditionProblem)
	if ('kind' in value) {
		if (value.kind !== 'all' && value.kind !== 'any') {
			return invalid(`${path}.kind`, value.kind, '"all" or "any"')
		}
		return listProblem(value.conditions, `${path}.conditions`, conditionProblem)
	}
	const [name, observed, threshold] =
		'param' in value
			? (['param', 'value', 'threshold'] as const)
			: (['name', 'project_value', 'rule_value'] as const)
	if (typeof value[name] !== 'string') return invalid(`${path}.${name}`, value[name], 'text')
	if (!comparisons.includes(String(value.op))) {
		return invalid(`${path}.op`, value.op, `one of ${comparisons.join(' ')}`)
	}
	if (value[observed] !== null && !scalar(value[observed])) {
		return invalid(`${path}.${observed}`, value[observed], 'null, a number, text or a boolean')
	}
	if (!scalar(value[threshold])) {
		return invalid(`${path}.${threshold}`, value[threshold], 'a number, text or a boolean')
	}
	return null
}

function detectedIssueProblem(value: unknown, path: string) {
	if (!record(value)) return invalid(path, value, 'an issue object')
	if (typeof value.issue_id !== 'string') return invalid(`${path}.issue_id`, value.issue_id, 'text')
	if (!strings(value.toggle_ids)) {
		return invalid(`${path}.toggle_ids`, value.toggle_ids, 'a list of text')
	}
	return null
}

function flagProblem(value: unknown, path: string): string | null {
	if (!record(value)) return invalid(path, value, 'a flag object')
	if (typeof value.key !== 'string') return invalid(`${path}.key`, value.key, 'text')
	if (!knownFlagOutcome(value.flag_outcome)) {
		const outcomes = [...flagOutcomes].join(', ')
		return invalid(`${path}.flag_outcome`, value.flag_outcome, `one of ${outcomes}`)
	}
	return (
		(value.flag_when == null ? null : conditionProblem(value.flag_when, `${path}.flag_when`)) ??
		(value.checks == null ? null : listProblem(value.checks, `${path}.checks`, conditionProblem)) ??
		(value.detects_issues == null
			? null
			: listProblem(value.detects_issues, `${path}.detects_issues`, detectedIssueProblem))
	)
}

function ruleProblem(rule: unknown, path: string) {
	if (!record(rule)) return invalid(path, rule, 'a rule object')
	if (rule.name !== null && typeof rule.name !== 'string') {
		return invalid(`${path}.name`, rule.name, 'null or text')
	}
	if (rule.error !== null && typeof rule.error !== 'string') {
		return invalid(`${path}.error`, rule.error, 'null or text')
	}
	if (!Array.isArray(rule.log)) return invalid(`${path}.log`, rule.log, 'a list')
	return listProblem(rule.flags, `${path}.flags`, flagProblem)
}

/** The first field that keeps a run row from being a project result, or null when it is one. */
function resultProblem(row: unknown) {
	if (!record(row)) return invalid('the row', row, 'an object')
	const project = row.project
	if (!record(project)) return invalid('project', project, 'an object')
	if (typeof project.id !== 'string' || !project.id) {
		return invalid('project.id', project.id, 'non-empty text')
	}
	if (typeof project.title !== 'string') return invalid('project.title', project.title, 'text')
	if (row.error !== null && typeof row.error !== 'string') {
		return invalid('error', row.error, 'null or text')
	}
	if (typeof row.num_flags !== 'number') return invalid('num_flags', row.num_flags, 'a number')
	const effective = listProblem(row.effective_flags, 'effective_flags', flagProblem)
	if (effective) return effective
	if (!record(row.rules)) return invalid('rules', row.rules, 'an object')
	for (const [id, rule] of Object.entries(row.rules)) {
		const problem = ruleProblem(rule, `rules.${id}`)
		if (problem) return problem
	}
	return null
}

/** Throws an error naming the row, its project and the first invalid field. */
function assertResult(row: unknown, index: number): asserts row is ProjectFlagRunResult {
	const problem = resultProblem(row)
	if (!problem) return
	const id = record(row) && record(row.project) ? row.project.id : null
	const project = typeof id === 'string' && id ? ` (project ${id})` : ''
	throw new Error(`Invalid project result at row ${index + 1}${project}: ${problem}.`)
}

function label(row: Record<string, unknown>, id: string): ReviewLabel {
	const outcome = row.review_outcome
	const issues = row.issue_ids
	const fail = (problem: string) => new Error(`Invalid review label for project ${id}: ${problem}.`)
	if (outcome !== 'approved' && outcome !== 'rejected' && outcome !== 'withheld') {
		throw fail(invalid('review_outcome', outcome, '"approved", "rejected" or "withheld"'))
	}
	if (issues !== null && !strings(issues)) {
		throw fail(invalid('issue_ids', issues, 'null or a list of text'))
	}
	const toggles = issueToggleIds(row.issues)
	return {
		review_outcome: outcome,
		issue_ids: issues,
		...(toggles && { issue_toggle_ids: toggles }),
	}
}

/**
 * Toggles per issue from a label's `issues` list of `{ id, toggleIds }`, merging repeats of an issue. Entries
 * without a list of toggles are skipped, so their issue's toggles stay unknown.
 */
function issueToggleIds(issues: unknown) {
	if (!Array.isArray(issues)) return undefined
	const toggles = new Map<string, string[]>()
	for (const issue of issues) {
		if (!record(issue) || typeof issue.id !== 'string' || !strings(issue.toggleIds)) continue
		toggles.set(issue.id, [...new Set([...(toggles.get(issue.id) ?? []), ...issue.toggleIds])])
	}
	return toggles
}

/** The review without some of its issues and their toggles. */
export function withoutIssues(label: ReviewLabel, dropped: ReadonlySet<string>): ReviewLabel {
	const toggles = label.issue_toggle_ids
	return {
		...label,
		issue_ids: label.issue_ids?.filter((id) => !dropped.has(id)) ?? null,
		...(toggles && {
			issue_toggle_ids: new Map([...toggles].filter(([id]) => !dropped.has(id))),
		}),
	}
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
		assertResult(row, index)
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
	/** Replaces a value with `update`'s result atomically, so concurrent tabs can't lose each other's writes. */
	update<T>(key: string, update: (current: T | null) => T): Promise<void>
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
	function withNames(index: LocalRunSummary[] | null) {
		return (index ?? []).map((entry) => ({ ...entry, name: entry.name ?? null }))
	}

	async function list() {
		return withNames(await storage.get<LocalRunSummary[]>(LOCAL_RUNS_INDEX_KEY))
	}

	function updateIndex(update: (index: LocalRunSummary[]) => LocalRunSummary[]) {
		return storage.update<LocalRunSummary[]>(LOCAL_RUNS_INDEX_KEY, (index) =>
			update(withNames(index)),
		)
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
		const localId = crypto.randomUUID()
		await storage.put(localId, file)
		let replaced: LocalRunSummary[] = []
		await updateIndex((index) => {
			replaced = index.filter((entry) => entry.runId === run.id && entry.filename === file.name)
			return [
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
			]
		})
		await Promise.all(replaced.map((entry) => storage.delete(entry.localId)))
		return { ...run, filename: file.name, localId }
	}

	/** Renames a saved run. A blank name clears it, so the run is shown by its ID. */
	async function rename(localId: string, name: string) {
		let renamed: LocalRunSummary | undefined
		await updateIndex((index) => {
			const summary = index.find((entry) => entry.localId === localId)
			if (!summary) throw new Error('This local run is no longer saved in this browser.')
			renamed = { ...summary, name: normalizeRunName(name) }
			return index.map((entry) => (entry === summary ? renamed! : entry))
		})
		return renamed!
	}

	async function remove(localId: string) {
		await updateIndex((index) => index.filter((entry) => entry.localId !== localId))
		await storage.delete(localId)
	}

	return { list, load, save, rename, remove }
}

export type LocalRunStore = ReturnType<typeof createLocalRunStore>
