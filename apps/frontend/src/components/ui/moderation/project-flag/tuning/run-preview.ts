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
} from './resolve-checks'

export const tuningOutcomeLabels: Record<TuningOutcome, string> = {
	approved: 'Approved',
	manual_review: 'Manual review',
	withheld: 'Withheld',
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
	const rules = Object.entries(row.rules).map(([id, rule]) => {
		const overrides = thresholds[id]
		const flags = rule.flags.map((flag) => {
			candidateKeys.add(flag.key)
			let preview = flag
			const condition = overrides && flagCondition(flag)
			if (condition) {
				const flag_when = resolveFlagCondition(condition, overrides)
				preview = { ...flag, flag_when, would_flag: conditionMatches(flag_when) }
				delete preview.checks
				delete preview.passed
			}
			if (wouldFlag(preview)) {
				emitted.set(flag.key, {
					...preview,
					retain_when_resolved:
						preview.retain_when_resolved || emitted.get(flag.key)?.retain_when_resolved || false,
				})
			}
			return preview
		})
		return [id, { ...rule, flags }] as const
	})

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
					effective_flags.map(({ flag_outcome }) => ({ flag_outcome })),
					{},
				)
			: null

	return {
		...row,
		rules: Object.fromEntries(rules),
		effective_flags,
		num_flags: effective_flags.length,
		proposed_review_outcome: outcome === 'manual_review' ? null : outcome,
		outcome,
	}
}
