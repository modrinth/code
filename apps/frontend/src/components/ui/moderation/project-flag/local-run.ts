import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { shallowRef } from 'vue'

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
	return { id: data.id, local: { results, projects: [] }, labels }
}

export type LoadedLocalRun = ReturnType<typeof parseLocalRun> & {
	filename: string
	previewId: string
}

/** The run file most recently opened from the run history, kept in memory for the local run page. */
export const openedLocalRun = shallowRef<LoadedLocalRun>()

/** Reads a run export into memory. Throws a readable error when the file is not a valid run. */
export async function openLocalRun(file: File) {
	let run: ReturnType<typeof parseLocalRun>
	try {
		run = parseLocalRun(await file.text())
	} catch (cause) {
		throw new Error(
			cause instanceof SyntaxError
				? 'The file contains invalid JSON.'
				: cause instanceof Error
					? cause.message
					: String(cause),
		)
	}
	openedLocalRun.value = { ...run, filename: file.name, previewId: `local-${crypto.randomUUID()}` }
}
