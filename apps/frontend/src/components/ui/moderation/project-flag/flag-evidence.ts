import type { ProjectFlag } from '@modrinth/api-client'

/** A flag's evidence, without the issues it applies, which are displayed separately. */
export function flagEvidence<T extends ProjectFlag>(flag: T): Omit<T, 'apply_issues'> {
	const { apply_issues: _applyIssues, ...evidence } = flag
	return evidence
}
