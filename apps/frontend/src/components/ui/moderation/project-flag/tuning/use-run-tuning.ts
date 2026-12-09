import type { FlagComparison, ProjectFlagRunResult } from '@modrinth/api-client'
import { useLocalStorage } from '@vueuse/core'
import { computed, type MaybeRefOrGetter, shallowRef, toValue } from 'vue'

import { projectOutcome, type RuleThresholds, type TuningOutcome, wouldFlag } from './resolve-checks'
import { previewResult } from './run-preview'
import type { ThresholdEntry } from './threshold-json'
import { collectTuningParameters, type Parameter } from './tuning-parameters'

export type OutcomeCounts = Record<TuningOutcome, number>
export type FlagCounts = { original: number; tuned: number }

export function flagCountKey(ruleId: string, flagKey: string) {
	return `${ruleId}\u0000${flagKey}`
}

function countOutcomes(rows: { outcome: TuningOutcome | null }[] | undefined): OutcomeCounts {
	const counts: OutcomeCounts = { approved: 0, manual_review: 0, withheld: 0 }
	for (const { outcome } of rows ?? []) if (outcome) counts[outcome]++
	return counts
}

function countFlags(rows: ProjectFlagRunResult[] | undefined) {
	const counts = new Map<string, number>()
	const seen = new Set<string>()
	for (const row of rows ?? []) {
		seen.clear()
		for (const [ruleId, rule] of Object.entries(row.rules)) {
			for (const flag of rule.flags) {
				if (!wouldFlag(flag)) continue
				const countKey = flagCountKey(ruleId, flag.key)
				if (seen.has(countKey)) continue
				seen.add(countKey)
				counts.set(countKey, (counts.get(countKey) ?? 0) + 1)
			}
		}
	}
	return counts
}

/**
 * Threshold overrides for a tuning run, saved in this browser per run, and the run results
 * re-evaluated against them. Previews only recompute when a threshold is committed.
 *
 * @param tunable Whether thresholds can be overridden; when false the preview uses the run values.
 * @param enabled Whether the rows are tuning candidates that need a preview at all.
 */
export function useRunTuning(
	runId: MaybeRefOrGetter<string>,
	rows: MaybeRefOrGetter<ProjectFlagRunResult[] | undefined>,
	tunable: MaybeRefOrGetter<boolean>,
	enabled: MaybeRefOrGetter<boolean>,
	persist = true,
) {
	const stored = persist
		? useLocalStorage<RuleThresholds>(
				`moderation-project-flag-tuning:${toValue(runId)}`,
				{},
				{ shallow: true, initOnMounted: true },
			)
		: shallowRef<RuleThresholds>({})

	const tuning = computed(() =>
		collectTuningParameters(toValue(tunable) ? (toValue(rows) ?? []) : []),
	)
	const draft = shallowRef<{ parameter: Parameter; value: number }>()
	const draftRuleId = computed(() => draft.value?.parameter.ruleId)

	function setDraftThreshold(parameter: Parameter, value: number | undefined) {
		if (value !== undefined) {
			if (Number.isFinite(value)) draft.value = { parameter, value }
		} else if (draft.value?.parameter === parameter) {
			draft.value = undefined
		}
	}

	const parametersByRule = computed(() => {
		const byRule = new Map<string, Map<string, Parameter>>()
		for (const parameter of tuning.value.parameters) {
			const rule = byRule.get(parameter.ruleId) ?? new Map<string, Parameter>()
			rule.set(parameter.name, parameter)
			byRule.set(parameter.ruleId, rule)
		}
		return byRule
	})

	/** Stored overrides that still match a threshold in this run, with the same value type. */
	const thresholds = computed<RuleThresholds>(() => {
		const result: Record<string, Record<string, FlagComparison['rule_value']>> = {}
		for (const [ruleId, values] of Object.entries(stored.value ?? {})) {
			const parameters = parametersByRule.value.get(ruleId)
			if (!parameters || !values) continue
			for (const [name, value] of Object.entries(values)) {
				const parameter = parameters.get(name)
				if (!parameter || typeof value !== typeof parameter.initial) continue
				if (value === parameter.initial) continue
				result[ruleId] = { ...result[ruleId], [name]: value }
			}
		}
		return result
	})
	const changedCount = computed(() =>
		Object.values(thresholds.value).reduce(
			(count, values) => count + Object.keys(values ?? {}).length,
			0,
		),
	)

	function thresholdValue(parameter: Parameter) {
		const values = thresholds.value[parameter.ruleId]
		return values && Object.hasOwn(values, parameter.name)
			? values[parameter.name]
			: parameter.initial
	}

	function withoutKey<T>(record: Readonly<Record<string, T>> | undefined, key: string) {
		return Object.fromEntries(Object.entries(record ?? {}).filter(([name]) => name !== key))
	}

	function setThreshold(parameter: Parameter, value: FlagComparison['rule_value']) {
		setDraftThreshold(parameter, undefined)
		if (value === thresholdValue(parameter)) return
		applyThresholds([[parameter, value]])
	}

	function applyThresholds(entries: ThresholdEntry[]) {
		const next = new Map(Object.entries(stored.value ?? {}))
		const updates = new Map<string, Map<string, Parameter['initial']>>()
		for (const [parameter, value] of entries) {
			const { ruleId, name, initial } = parameter
			let values = updates.get(ruleId)
			if (!values) {
				values = new Map(Object.entries(next.get(ruleId) ?? {}))
				updates.set(ruleId, values)
			}
			if (value === initial) values.delete(name)
			else values.set(name, value)
		}
		for (const [ruleId, values] of updates) {
			if (values.size) next.set(ruleId, Object.fromEntries(values))
			else next.delete(ruleId)
		}
		if (updates.size) stored.value = Object.fromEntries(next)
	}

	function resetThresholds(ruleId?: string) {
		stored.value = ruleId === undefined ? {} : withoutKey(stored.value, ruleId)
	}

	const originalByRow = new WeakMap<ProjectFlagRunResult, ReturnType<typeof previewResult>>()
	const originalPreview = computed(() => {
		if (!toValue(enabled)) return
		return toValue(rows)?.map((row) => {
			const cached = originalByRow.get(row)
			if (cached) return cached
			const result = previewResult(row, {})
			originalByRow.set(row, result)
			return result
		})
	})
	const preview = computed(() => {
		const original = originalPreview.value
		if (!original || !changedCount.value) return original
		const overrides = thresholds.value
		const changedRules = Object.keys(overrides)
		return toValue(rows)?.map((row, index) =>
			changedRules.some((id) => row.rules[id]?.flags.length)
				? previewResult(row, overrides)
				: original[index],
		)
	})
	const outcomes = computed(
		() => new Map(preview.value?.map((row) => [row.project.id, row.outcome])),
	)
	const originalOutcomes = computed(
		() => new Map(originalPreview.value?.map((row) => [row.project.id, row.outcome])),
	)
	const originalOutcomeCounts = computed(() => countOutcomes(originalPreview.value))
	const committedOutcomeCounts = computed(() =>
		preview.value === originalPreview.value
			? originalOutcomeCounts.value
			: countOutcomes(preview.value),
	)
	const originalFlagCounts = computed(() => countFlags(originalPreview.value))
	const committedFlagCounts = computed(() => {
		const original = originalFlagCounts.value
		const tuned = preview.value === originalPreview.value ? original : countFlags(preview.value)
		const counts = new Map<string, FlagCounts>()
		for (const key of new Set([...original.keys(), ...tuned.keys()])) {
			counts.set(key, { original: original.get(key) ?? 0, tuned: tuned.get(key) ?? 0 })
		}
		return counts
	})

	// During a drag, only replay candidates that share a key with the edited rule.
	// The project list and stored thresholds update when the slider commits.
	const draftRows = computed(() => {
		const ruleId = draftRuleId.value
		const committed = preview.value
		if (!ruleId || !committed) return []
		return (toValue(rows) ?? []).flatMap((row, index) => {
			const changedFlags = row.rules[ruleId]?.flags
			if (!changedFlags?.length) return []
			const keys = new Set(changedFlags.map((flag) => flag.key))
			const rules = Object.fromEntries(
				Object.entries(row.rules).flatMap(([id, rule]) => {
					const flags = rule.flags.filter((flag) => keys.has(flag.key))
					return flags.length ? [[id, { ...rule, flags }]] : []
				}),
			)
			return [
				{
					row: {
						...row,
						rules,
						effective_flags: row.effective_flags.filter((flag) => keys.has(flag.key)),
					},
					previous: committed[index].outcome,
					unaffected: projectOutcome(
						committed[index].effective_flags.filter((flag) => !keys.has(flag.key)),
						{},
					),
				},
			]
		})
	})
	const liveCounts = computed(() => {
		const current = draft.value
		if (!current || current.value === thresholdValue(current.parameter)) return
		const { ruleId, name, initial } = current.parameter
		const overrides = { ...thresholds.value }
		const values = { ...overrides[ruleId], [name]: current.value }
		if (current.value === initial) delete values[name]
		overrides[ruleId] = Object.keys(values).length ? values : undefined
		const outcomes = { ...committedOutcomeCounts.value }
		const flags = new Map(committedFlagCounts.value)
		const counts = countFlags(
			draftRows.value.map(({ row, previous, unaffected }) => {
				const result = previewResult(row, overrides)
				if (previous && result.outcome) {
					const next =
						unaffected === 'withheld' || result.outcome === 'withheld'
							? 'withheld'
							: unaffected === 'manual_review' || result.outcome === 'manual_review'
								? 'manual_review'
								: 'approved'
					outcomes[previous]--
					outcomes[next]++
				}
				return { ...result, rules: { [ruleId]: result.rules[ruleId] } }
			}),
		)
		for (const flag of tuning.value.rules.find((rule) => rule.id === ruleId)?.flags ?? []) {
			const key = flagCountKey(ruleId, flag.key)
			flags.set(key, { original: flags.get(key)?.original ?? 0, tuned: counts.get(key) ?? 0 })
		}
		return { flags, outcomes }
	})

	return {
		rules: computed(() => tuning.value.rules),
		thresholds,
		changedCount,
		thresholdValue,
		setThreshold,
		setDraftThreshold,
		applyThresholds,
		resetThresholds,
		preview,
		outcomes,
		originalOutcomes,
		outcomeCounts: computed(() => ({
			original: originalOutcomeCounts.value,
			tuned: liveCounts.value?.outcomes ?? committedOutcomeCounts.value,
		})),
		flagCounts: computed(() => liveCounts.value?.flags ?? committedFlagCounts.value),
	}
}

export type RunTuning = ReturnType<typeof useRunTuning>
