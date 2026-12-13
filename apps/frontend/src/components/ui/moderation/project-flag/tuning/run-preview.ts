import type { PersistedProjectFlag, ProjectFlag, ProjectFlagRunResult } from '@modrinth/api-client'

import {
	candidateResult,
	conditionMatches,
	flagCondition,
	projectOutcome,
	resolveFlagCondition,
	type RuleThresholds,
	type TuningOutcome,
	wouldFlag,
} from './resolve-checks.ts'

export const tuningOutcomeLabels: Record<TuningOutcome, string> = {
	manual_review_always: 'Manual review (always)',
	reject: 'Rejected',
	manual_review_high: 'Manual review (high)',
	withhold: 'Withheld',
	manual_review_low: 'Manual review (low)',
	approved: 'Approved',
}

export function isTuningRun(rows: ProjectFlagRunResult[]) {
	return rows.some(
		(row) =>
			row.effective_flags.some((flag) => candidateResult(flag) !== undefined) ||
			Object.values(row.rules).some((rule) =>
				rule.flags.some((flag) => candidateResult(flag) !== undefined),
			),
	)
}

export function previewResult(row: ProjectFlagRunResult, thresholds: RuleThresholds) {
	const recorded = new Map(row.effective_flags.map((flag) => [flag.key, flag]))
	const candidateKeys = new Set<string>()
	const emitted = new Map<string, ProjectFlag>()
	let rules = row.rules
	for (const [id, rule] of Object.entries(row.rules)) {
		const overrides = thresholds[id]
		let flags: typeof rule.flags | undefined
		for (const [index, flag] of rule.flags.entries()) {
			candidateKeys.add(flag.key)
			let preview = flag
			const condition = overrides && flagCondition(flag)
			if (condition) {
				const flag_when = resolveFlagCondition(condition, overrides)
				preview = { ...flag, flag_when, would_flag: conditionMatches(flag_when) }
				delete preview.checks
				delete preview.passed
				flags ??= rule.flags.slice()
				flags[index] = preview
			}
			if (wouldFlag(preview)) {
				emitted.set(flag.key, {
					...preview,
					retain_when_resolved:
						preview.retain_when_resolved || emitted.get(flag.key)?.retain_when_resolved || false,
				})
			}
		}
		if (flags) {
			if (rules === row.rules) rules = { ...rules }
			rules[id] = { ...rule, flags }
		}
	}

	const effective = new Map<string, PersistedProjectFlag>()
	for (const flag of recorded.values()) {
		if ((!flag.active || !candidateKeys.has(flag.key)) && wouldFlag(flag)) {
			effective.set(flag.key, flag)
		}
	}
	for (const flag of emitted.values()) {
		effective.set(flag.key, {
			...flag,
			active: true,
			retain_when_resolved:
				flag.retain_when_resolved || recorded.get(flag.key)?.retain_when_resolved || false,
		})
	}
	const effective_flags = [...effective.values()].sort((a, b) => a.key.localeCompare(b.key, 'en'))
	const outcome =
		row.error === null
			? projectOutcome(
					effective_flags.map(({ flag_outcome, draft_flag_outcome }) => ({
						flag_outcome,
						draft_flag_outcome,
					})),
					{},
				)
			: null

	return {
		...row,
		rules,
		effective_flags,
		num_flags: effective_flags.length,
		proposed_review_outcome:
			outcome === 'approved'
				? 'approved'
				: outcome === 'withhold'
					? 'withheld'
					: outcome === 'reject'
						? 'rejected'
						: null,
		outcome,
	}
}
