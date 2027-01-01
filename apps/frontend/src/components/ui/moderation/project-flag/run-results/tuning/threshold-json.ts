import type { Parameter } from '../../tuning-parameters.ts'

export type ThresholdEntry = readonly [Parameter, Parameter['initial']]

export function thresholdJsonKeys(parameters: Parameter[]) {
	const nameCounts = new Map<string, number>()
	for (const { name } of parameters) {
		nameCounts.set(name, (nameCounts.get(name) ?? 0) + 1)
	}
	return new Map(
		parameters.map((parameter) => {
			const { name, ruleId } = parameter
			const key = nameCounts.get(name) === 1 && !name.startsWith('/') ? name : `/${ruleId}/${name}`
			return [key, parameter] as const
		}),
	)
}

export function parseThresholdJson(json: string, keys: ReadonlyMap<string, Parameter>) {
	let parsed: unknown
	try {
		parsed = JSON.parse(json)
	} catch {
		throw new Error('Enter valid JSON.')
	}
	if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
		throw new Error('Thresholds must be a JSON object with one value per key.')
	}

	return Object.entries(parsed).map(([key, value]): ThresholdEntry => {
		const parameter = keys.get(key)
		if (!parameter) throw new Error(`Unknown threshold “${key}”.`)
		if (typeof value !== parameter.type || (typeof value === 'number' && !Number.isFinite(value))) {
			const expected = parameter.type === 'number' ? 'finite number' : parameter.type
			throw new Error(`“${key}” must be a ${expected}.`)
		}
		return [parameter, value]
	})
}
