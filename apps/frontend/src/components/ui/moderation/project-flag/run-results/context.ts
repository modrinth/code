import type { ProjectFlagRunResult } from '@modrinth/api-client'
import type { TableColumn } from '@modrinth/ui'
import { type ComputedRef, inject, type InjectionKey, provide } from 'vue'

import type { ReviewLabel } from '../local-run'
import { type TuningOutcome, wouldFlag } from '../tuning/resolve-checks'
import type { RunTuning } from '../tuning/use-run-tuning'

export type RunResultsTab = 'projects' | 'rules' | 'flags' | 'issues' | 'errors'

export interface RunResultsContext {
	/** Recorded moderator reviews, keyed by project ID; empty for unlabelled runs. */
	labels: ComputedRef<ReadonlyMap<string, ReviewLabel>>
	/** Rules outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ComputedRef<ReadonlyMap<string, TuningOutcome | null>>
	/** Rules outcome per project at the run's own thresholds, for tuning runs. */
	originalOutcomes: ComputedRef<ReadonlyMap<string, TuningOutcome | null> | undefined>
	tuning: RunTuning
	tuningRun: ComputedRef<boolean>
	readOnly: ComputedRef<boolean>
}

const key: InjectionKey<RunResultsContext> = Symbol('run-results')

export function provideRunResults(context: RunResultsContext) {
	provide(key, context)
}

export function injectRunResults() {
	const context = inject(key)
	if (!context)
		throw new Error('injectRunResults() needs provideRunResults() in a parent component')
	return context
}

/** What a rule did on a project. */
export type RuleResult = 'flagged' | 'candidate' | 'error' | 'not_flagged'
export const ruleResults: RuleResult[] = ['flagged', 'candidate', 'error', 'not_flagged']
export const ruleResultLabels: Record<RuleResult, string> = {
	flagged: 'Flagged',
	candidate: 'Candidate',
	error: 'Error',
	not_flagged: 'Not flagged',
}

export function ruleResult(row: ProjectFlagRunResult, ruleId: string): RuleResult {
	const rule = row.rules[ruleId]
	if (rule?.error != null) return 'error'
	if (rule?.flags.some(wouldFlag)) return 'flagged'
	return rule?.flags.length ? 'candidate' : 'not_flagged'
}

export function plural(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}

/** Adds space between table columns, since the shared table only pads its outer edges. */
export function spacedColumns(columns: TableColumn[]): TableColumn[] {
	return columns.map((column, index) =>
		index === columns.length - 1
			? column
			: {
					...column,
					headerClass: `${column.headerClass ?? ''} pr-2.5`,
					cellClass: `${column.cellClass ?? ''} pr-2.5`,
				},
	)
}

/** How often a rule or flag fires, and how that lines up with recorded reviews. */
export type CardStats = {
	flagged: number
	/** Flagged at the run's own thresholds. */
	original: number
	/** Projects that reached the rule or flag, flagged or not. */
	candidates: number
	/** Flagged projects with a recorded review. */
	reviewed: number
	/** Flagged projects that moderators rejected or withheld. */
	restricted: number
	/** Flagged projects that nothing else flags. */
	unique: number
	/** Of those, the ones moderators approved. */
	uniqueApproved: number
}

export function emptyStats(): CardStats {
	return {
		flagged: 0,
		original: 0,
		candidates: 0,
		reviewed: 0,
		restricted: 0,
		unique: 0,
		uniqueApproved: 0,
	}
}

export function countFlagged(
	stats: CardStats,
	review: ReviewLabel['review_outcome'] | undefined,
	unique: boolean,
) {
	stats.flagged++
	if (review) {
		stats.reviewed++
		if (review !== 'approved') stats.restricted++
	}
	if (unique) {
		stats.unique++
		if (review === 'approved') stats.uniqueApproved++
	}
}

/** Share of reviewed, flagged projects that moderators rejected or withheld; null with none reviewed. */
export function precision(stats: CardStats) {
	return stats.reviewed ? stats.restricted / stats.reviewed : null
}

/** Orders rule or flag cards by a sort key, leaving cards without a precision last. */
export function compareCards(
	key: 'flagged' | 'precision' | 'unique' | 'name',
	a: { stats: CardStats },
	b: { stats: CardStats },
) {
	switch (key) {
		case 'flagged':
			return b.stats.flagged - a.stats.flagged
		case 'unique':
			return b.stats.unique - a.stats.unique
		case 'precision': {
			const precisionA = precision(a.stats)
			const precisionB = precision(b.stats)
			if (precisionA === null || precisionB === null)
				return Number(precisionA === null) - Number(precisionB === null)
			return precisionA - precisionB
		}
		case 'name':
			return 0
	}
}
