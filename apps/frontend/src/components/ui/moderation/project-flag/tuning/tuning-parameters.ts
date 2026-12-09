import type {
	DraftFlagOutcome,
	FlagComparison,
	FlagCondition,
	ProjectFlag,
	ProjectFlagRunResult,
} from '@modrinth/api-client'

import { draftOutcome, flagCondition, tuningOutcomes } from './resolve-checks.ts'

type Op = FlagComparison['op']
type BaseParameter = { name: string; ruleId: string; ruleName: string; ops: Op[] }
export type NumericParameter = BaseParameter & {
	type: 'number'
	initial: number
	min: number
	max: number
	step: number
	bins: { min: number; max: number; start: number; end: number }[]
	/** Every recorded project value, sorted ascending. */
	observed: number[]
}
type BooleanParameter = BaseParameter & {
	type: 'boolean'
	initial: boolean
	bins: [number, number]
}
type StringParameter = BaseParameter & {
	type: 'string'
	initial: string
	values: [string, number][]
}
export type Parameter = NumericParameter | BooleanParameter | StringParameter

/** A flag key emitted by a rule, and the thresholds its condition compares against. */
export type TuningFlag = { key: string; name: string; parameters: string[] }
export type TuningRule = {
	id: string
	name: string
	flags: TuningFlag[]
	parameters: Parameter[]
	/** Outcomes the rule's flags apply, most severe first. */
	outcomes: DraftFlagOutcome[]
}

const BIN_COUNT = 48
const thresholdFormat = new Intl.NumberFormat('en-US', { maximumSignificantDigits: 15 })

export function formatThreshold(value: number) {
	return thresholdFormat.format(value)
}

function* comparisons(condition: FlagCondition): Generator<FlagComparison> {
	if ('op' in condition) {
		yield condition
	} else {
		for (const child of 'all' in condition ? condition.all : condition.any)
			yield* comparisons(child)
	}
}

export function collectTuningParameters(rows: ProjectFlagRunResult[]) {
	type Observation = {
		initial: FlagComparison['rule_value']
		ops: Set<Op>
		values: NonNullable<FlagComparison['project_value']>[]
	}
	type RuleEntry = {
		name: string
		thresholds: Map<string, Observation>
		flags: Map<string, { name: string; parameters: Set<string> }>
		outcomes: Set<DraftFlagOutcome>
	}
	const rules = new Map<string, RuleEntry>()
	for (const row of rows) {
		for (const [id, rule] of Object.entries(row.rules)) {
			let entry = rules.get(id)
			if (!entry) {
				entry = {
					name: rule.name ?? id,
					thresholds: new Map(),
					flags: new Map(),
					outcomes: new Set(),
				}
				rules.set(id, entry)
			}
			for (const flag of rule.flags) {
				entry.outcomes.add(draftOutcome(flag))
				let flagEntry = entry.flags.get(flag.key)
				if (!flagEntry) {
					flagEntry = { name: flag.name ?? flag.key, parameters: new Set() }
					entry.flags.set(flag.key, flagEntry)
				}
				const condition = flagCondition(flag)
				if (!condition) continue
				for (const { name: param, op, rule_value: threshold, project_value: value } of comparisons(
					condition,
				)) {
					let observation = entry.thresholds.get(param)
					if (!observation) {
						observation = { initial: threshold, ops: new Set(), values: [] }
						entry.thresholds.set(param, observation)
					}
					observation.ops.add(op)
					flagEntry.parameters.add(param)
					if (value !== null && typeof value === typeof threshold) observation.values.push(value)
				}
			}
		}
	}

	const tuningRules: TuningRule[] = []
	for (const [ruleId, rule] of rules) {
		const parameters = [...rule.thresholds]
			.map(([name, { initial, ops, values }]) =>
				createParameter({ ruleId, ruleName: rule.name, name, ops: [...ops] }, initial, values),
			)
			.sort((a, b) => a.name.localeCompare(b.name, 'en'))
		const flags = [...rule.flags]
			.map(([key, { name, parameters }]) => ({
				key,
				name,
				parameters: [...parameters].sort((a, b) => a.localeCompare(b, 'en')),
			}))
			.sort((a, b) => a.name.localeCompare(b.name, 'en'))
		const outcomes = [...rule.outcomes].sort(
			(a, b) => tuningOutcomes.indexOf(a) - tuningOutcomes.indexOf(b),
		)
		tuningRules.push({ id: ruleId, name: rule.name, flags, parameters, outcomes })
	}
	tuningRules.sort((a, b) => a.name.localeCompare(b.name, 'en'))

	return {
		rules: tuningRules,
		parameters: tuningRules.flatMap((rule) => rule.parameters),
		untunableRules: tuningRules.filter((rule) => !rule.parameters.length).map((rule) => rule.name),
	}
}

function sliderStep(min: number, max: number) {
	if (min === max) return 1
	const range = max - min
	const step = Number.isFinite(range) ? range / 2000 : max / 2000 - min / 2000
	return Math.max(Number.MIN_VALUE, 10 ** Math.floor(Math.log10(step)))
}

function createParameter(
	parameter: BaseParameter,
	initial: FlagComparison['rule_value'],
	values: NonNullable<FlagComparison['project_value']>[],
): Parameter {
	if (typeof initial === 'number') {
		const observed = values
			.filter((value): value is number => typeof value === 'number' && Number.isFinite(value))
			.sort((a, b) => a - b)
		const min = Math.min(initial, observed[0] ?? initial)
		const max = Math.max(initial, observed.at(-1) ?? initial)
		const binCount = min === max ? 1 : BIN_COUNT
		let start = 0
		let low = min
		const bins = Array.from({ length: binCount }, (_, index) => {
			const last = index === binCount - 1
			const fraction = (index + 1) / binCount
			const high = Math.min(max, Math.max(low, min * (1 - fraction) + max * fraction))
			const end = last ? observed.length : lowerBound(observed, high, true, start)
			const bin = { min: low, max: high, start, end }
			start = end
			low = high
			return bin
		})
		return {
			...parameter,
			type: 'number',
			initial,
			min,
			max,
			step: sliderStep(min, max),
			bins,
			observed,
		}
	} else if (typeof initial === 'boolean') {
		const enabled = values.filter((value) => value === true).length
		return { ...parameter, type: 'boolean', initial, bins: [values.length - enabled, enabled] }
	} else {
		const counts = new Map<string, number>()
		for (const value of values) {
			if (typeof value === 'string') counts.set(value, (counts.get(value) ?? 0) + 1)
		}
		return {
			...parameter,
			type: 'string',
			initial,
			values: [...counts].sort(([a], [b]) => a.localeCompare(b, 'en')),
		}
	}
}

/** Index of the first value in `sorted` that is not less than (or, if `inclusive` is false, not at most) `target`. */
function lowerBound(
	sorted: number[],
	target: number,
	inclusive: boolean,
	low = 0,
	high = sorted.length,
) {
	while (low < high) {
		const middle = (low + high) >>> 1
		if (inclusive ? sorted[middle] < target : sorted[middle] <= target) low = middle + 1
		else high = middle
	}
	return low
}

/**
 * How many recorded values satisfy `value <op> threshold`, so a slider can show the effect of a
 * threshold while it is being dragged without re-running the whole preview.
 */
export function countMatching(
	sorted: number[],
	op: Op,
	threshold: number,
	start = 0,
	end = sorted.length,
) {
	switch (op) {
		case '>':
			return end - lowerBound(sorted, threshold, false, start, end)
		case '>=':
			return end - lowerBound(sorted, threshold, true, start, end)
		case '<':
			return lowerBound(sorted, threshold, true, start, end) - start
		case '<=':
			return lowerBound(sorted, threshold, false, start, end) - start
		case '==':
			return (
				lowerBound(sorted, threshold, false, start, end) -
				lowerBound(sorted, threshold, true, start, end)
			)
		case '!=':
			return end - start - countMatching(sorted, '==', threshold, start, end)
	}
}
