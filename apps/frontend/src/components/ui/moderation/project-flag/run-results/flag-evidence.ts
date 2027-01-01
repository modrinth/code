import type { ProjectFlag } from '@modrinth/api-client'

/** A flag's evidence, without its source rule or the issues it applies. */
export function flagEvidence<T extends ProjectFlag>(flag: T): Omit<T, 'apply_issues' | 'rule'> {
	const { apply_issues: _applyIssues, rule: _rule, ...evidence } = flag
	return evidence
}
