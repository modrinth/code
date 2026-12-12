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

/** How often a rule or flag fires. */
export type CardStats = {
	flagged: number
	/** Flagged at the run's own thresholds. */
	original: number
}

export function emptyStats(): CardStats {
	return { flagged: 0, original: 0 }
}

/** Orders rule or flag cards by a sort key. */
export function compareCards(
	key: 'flagged' | 'name',
	a: { stats: CardStats },
	b: { stats: CardStats },
) {
	return key === 'flagged' ? b.stats.flagged - a.stats.flagged : 0
}
