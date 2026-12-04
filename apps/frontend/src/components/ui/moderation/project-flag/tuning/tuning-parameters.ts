import type { FlagComparison, FlagCondition, ProjectFlagRunResult } from '@modrinth/api-client'

import { flagCondition } from './resolve-checks.ts'

type BaseParameter = { name: string; ruleId: string; ruleName: string }
type NumericParameter = BaseParameter & {
	type: 'number'
	initial: number
	min: number
	max: number
	bins: number[]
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
		values: NonNullable<FlagComparison['project_value']>[]
	}
	const rules = new Map<string, { name: string; thresholds: Map<string, Observation> }>()
	for (const row of rows) {
		for (const [id, rule] of Object.entries(row.rules)) {
			const entry = rules.get(id) ?? { name: rule.name ?? id, thresholds: new Map() }
			rules.set(id, entry)
			for (const flag of rule.flags) {
				const condition = flagCondition(flag)
				if (!condition) continue
				for (const { name: param, rule_value: threshold, project_value: value } of comparisons(
					condition,
				)) {
					const observation = entry.thresholds.get(param) ?? { initial: threshold, values: [] }
					entry.thresholds.set(param, observation)
					if (value !== null && typeof value === typeof threshold) observation.values.push(value)
				}
			}
		}
	}

	const parameters: Parameter[] = []
	for (const [ruleId, rule] of rules) {
		for (const [name, { initial, values }] of rule.thresholds) {
			parameters.push(createParameter({ ruleId, ruleName: rule.name, name }, initial, values))
		}
	}
	return {
		parameters: parameters.sort(
			(a, b) => a.ruleName.localeCompare(b.ruleName, 'en') || a.name.localeCompare(b.name, 'en'),
		),
		untunableRules: [...rules.values()]
			.filter((rule) => !rule.thresholds.size)
			.map((rule) => rule.name),
	}
}

function createParameter(
	parameter: BaseParameter,
	initial: FlagComparison['rule_value'],
	values: NonNullable<FlagComparison['project_value']>[],
): Parameter {
	if (typeof initial === 'number') {
		const numbers = values.filter((value): value is number => typeof value === 'number')
		let min = initial
		let max = initial
		for (const value of numbers) {
			min = Math.min(min, value)
			max = Math.max(max, value)
		}
		const bins = Array<number>(20).fill(0)
		for (const value of numbers) {
			const relativeValue = min === max ? 0.5 : (value - min) / (max - min)
			bins[Math.min(bins.length - 1, Math.floor(relativeValue * bins.length))]++
		}
		return { ...parameter, type: 'number', initial, min, max, bins }
	} else if (typeof initial === 'boolean') {
		const enabled = values.filter((value) => value === true).length
		return { ...parameter, type: 'boolean', initial, bins: [values.length - enabled, enabled] }
	} else {
		const counts = new Map<string, number>()
		for (const value of values) {
			if (typeof value === 'string') counts.set(value, (counts.get(value) ?? 0) + 1)
		}
		return { ...parameter, type: 'string', initial, values: [...counts] }
	}
}
