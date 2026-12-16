import type { Thresholds } from '../../resolve-checks'

export function updateThresholdSource(source: string, thresholds: Thresholds) {
	const skip = String.raw`(?:\s|//[^\n]*|/\*[\s\S]*?\*/)*`
	const declarations = [
		...source.matchAll(
			/\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|(^[\t ]*const\s+thresholds\s*=\s*#\{)/gm,
		),
	].filter((match) => match[1])
	if (declarations.length !== 1) {
		throw new Error('Expected one const thresholds map in the rule.')
	}
	const declaration = declarations[0]!
	const entry = new RegExp(
		String.raw`${skip}("(?:[^"\\]|\\.)*"|[a-zA-Z_]\w*)${skip}:${skip}(true|false|"(?:[^"\\]|\\.)*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)${skip}(,|(?=\}))`,
		'dy',
	)
	const end = new RegExp(String.raw`${skip}\}\s*;`, 'y')
	const replacements: { start: number; end: number; value: string }[] = []
	const keys = new Set<string>()
	let offset = declaration.index! + declaration[0].length
	while (offset < source.length) {
		end.lastIndex = offset
		if (end.test(source)) break
		entry.lastIndex = offset
		const match = entry.exec(source)
		if (!match) throw new Error('Threshold values must be a map of numbers, booleans, or strings.')
		offset = entry.lastIndex
		const [, rawKey, rawValue] = match
		const key: string = rawKey.startsWith('"') ? JSON.parse(rawKey) : rawKey
		if (keys.has(key)) throw new Error(`Duplicate threshold “${key}”.`)
		keys.add(key)
		if (!Object.hasOwn(thresholds, key)) continue

		const value = thresholds[key]
		if (typeof value !== typeof JSON.parse(rawValue)) {
			throw new Error(`The saved type of “${key}” has changed since this run.`)
		}
		if (value === JSON.parse(rawValue)) continue
		const [start, stop] = match.indices![2]
		let literal = JSON.stringify(value)
		if (typeof value === 'number' && /^-?\d+$/.test(literal) && /[.eE]/.test(rawValue)) {
			literal += '.0'
		}
		replacements.push({ start, end: stop, value: literal })
	}
	if (offset >= source.length) throw new Error('The thresholds map is incomplete.')
	for (const key of Object.keys(thresholds)) {
		if (!keys.has(key)) throw new Error(`“${key}” is missing from the saved rule thresholds.`)
	}

	for (const { start, end, value } of replacements.reverse()) {
		source = source.slice(0, start) + value + source.slice(end)
	}
	return source
}
