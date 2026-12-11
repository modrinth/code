import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { queryOptions } from '@tanstack/vue-query'

import { dbDelete, dbGet, dbPut, LOCAL_FLAG_RUNS_STORE } from '~/services/moderation/db'

import { tuningOutcomes } from './tuning/resolve-checks'

const draftOutcomeNames = new Set<string>(tuningOutcomes)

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
		(value.flag_outcome === 'manual_review' || value.flag_outcome === 'withheld') &&
		(value.draft_flag_outcome == null ||
			(value.draft_flag_outcome !== 'approved' &&
				draftOutcomeNames.has(String(value.draft_flag_outcome)))) &&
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
	const data: unknown = JSON.parse(json)
	if (!record(data) || typeof data.id !== 'string' || !Array.isArray(data.results)) {
		throw new Error('Choose a run export with an id and a results array.')
	}
	const results: ProjectFlagRunResult[] = []
	const labels = new Map<string, ReviewLabel>()
	const ids = new Set<string>()
	for (const [index, row] of data.results.entries()) {
		if (!result(row)) throw new Error(`Invalid project result at row ${index + 1}.`)
		const id = row.project.id
		if (ids.has(id)) throw new Error(`Duplicate result for project ${id}.`)
		ids.add(id)
		results.push(row)
		if (record(row) && 'review_outcome' in row) labels.set(id, label(row, id))
	}
	return {
		id: data.id,
		startedAt: typeof data.started_at === 'string' ? data.started_at : null,
		local: { results, projects: [] },
		labels,
	}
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
	filename: string
	/** When the exported run started, if the file records it. */
	startedAt: string | null
	savedAt: string
	projects: number
	reviewed: number
}

const LOCAL_RUNS_INDEX_KEY = 'index'

export const localRunsKey = ['moderation', 'project-flag', 'local-runs'] as const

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

async function localRunIndex() {
	return (await dbGet<LocalRunSummary[]>(LOCAL_FLAG_RUNS_STORE, LOCAL_RUNS_INDEX_KEY)) ?? []
}

/** Run files saved in this browser, most recently saved first. */
export function localRunsOptions() {
	return queryOptions({
		queryKey: localRunsKey,
		queryFn: localRunIndex,
		staleTime: Infinity,
		enabled: import.meta.client,
	})
}

/** A saved run file, read and checked again; null when it is no longer saved. */
export function localRunOptions(localId: string) {
	return queryOptions({
		queryKey: [...localRunsKey, localId] as const,
		shallow: true,
		queryFn: async (): Promise<LoadedLocalRun | null> => {
			const [summary] = (await localRunIndex()).filter((run) => run.localId === localId)
			const file = await dbGet<Blob>(LOCAL_FLAG_RUNS_STORE, localId)
			if (!summary || !file) return null
			return { ...(await readLocalRun(file)), filename: summary.filename, localId }
		},
		staleTime: Infinity,
		enabled: import.meta.client,
	})
}

/** Reads a run export and saves it in this browser, replacing an earlier copy of the same file. Throws a readable error when the file is not a valid run. */
export async function saveLocalRun(file: File): Promise<LoadedLocalRun> {
	const run = await readLocalRun(file)
	const index = await localRunIndex()
	const replaced = index.filter((entry) => entry.runId === run.id && entry.filename === file.name)
	const localId = crypto.randomUUID()
	await dbPut(LOCAL_FLAG_RUNS_STORE, localId, file)
	await dbPut(LOCAL_FLAG_RUNS_STORE, LOCAL_RUNS_INDEX_KEY, [
		{
			localId,
			runId: run.id,
			filename: file.name,
			startedAt: run.startedAt,
			savedAt: new Date().toISOString(),
			projects: run.local.results.length,
			reviewed: run.labels.size,
		},
		...index.filter((entry) => !replaced.includes(entry)),
	] satisfies LocalRunSummary[])
	await Promise.all(replaced.map((entry) => dbDelete(LOCAL_FLAG_RUNS_STORE, entry.localId)))
	return { ...run, filename: file.name, localId }
}

export async function removeLocalRun(localId: string) {
	const index = await localRunIndex()
	await dbPut(
		LOCAL_FLAG_RUNS_STORE,
		LOCAL_RUNS_INDEX_KEY,
		index.filter((entry) => entry.localId !== localId),
	)
	await dbDelete(LOCAL_FLAG_RUNS_STORE, localId)
}
