export const FLAG_BUILDER_MODULE = 'FlagBuilder'

/** Whether a module script declares a top-level `tuning` set to `true`, ignoring comments and strings. */
export function isTuningEnabled(script: string) {
	return [
		...script.matchAll(
			/\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|(^[\t ]*(?:export\s+)?(?:const|let)\s+tuning\s*=\s*true\s*;)/gm,
		),
	].some((match) => match[1])
}
