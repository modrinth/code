export function parseJavaArgs(input: string): string[] | null {
	const args: string[] = []
	let arg = ''
	let quote: '"' | "'" | null = null
	let started = false

	for (let index = 0; index < input.length; index++) {
		const char = input[index]
		if (quote) {
			const next = input[index + 1]
			if (char === quote) {
				quote = null
			} else if (quote === '"' && char === '\\' && (next === '"' || next === '\\')) {
				arg += next
				index++
			} else {
				arg += char
			}
		} else if (/\s/.test(char)) {
			if (started) args.push(arg)
			arg = ''
			started = false
		} else {
			started = true
			if (char === '"' || char === "'") {
				quote = char
			} else {
				arg += char
			}
		}
	}

	if (quote) return null
	if (started) args.push(arg)
	return args
}

export function formatJavaArgs(args: readonly string[]): string {
	return args
		.map((arg) => (arg && !/[\s"']/.test(arg) ? arg : '"' + arg.replace(/[\\"]/g, '\\$&') + '"'))
		.join(' ')
}
