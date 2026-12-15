import { reviewPanels } from '@modrinth/moderation/src/data/issues'
import { techReviewPanel } from '@modrinth/moderation/src/data/issues/tech-review'

function isIssue(value: object): value is { id: string; title: string; category: string } {
	return (
		'id' in value &&
		typeof value.id === 'string' &&
		'title' in value &&
		typeof value.title === 'string' &&
		'category' in value &&
		typeof value.category === 'string'
	)
}

/** Titles of the issues found anywhere inside these checklist definitions, by issue ID. */
function collectIssueTitles(definitions: unknown) {
	const titles = new Map<string, string>()
	const seen = new WeakSet<object>()
	const visit = (value: unknown) => {
		if (!value || typeof value !== 'object' || seen.has(value)) return
		seen.add(value)
		if (isIssue(value) && !titles.has(value.id)) titles.set(value.id, value.title)
		for (const child of Object.values(value)) visit(child)
	}
	visit(definitions)
	return titles
}

/** Issue titles by issue ID, read from the moderation checklist definitions. */
export const issueTitles: ReadonlyMap<string, string> = collectIssueTitles(reviewPanels)

/** Issues raised from the tech review panel, which run results leave out of recorded reviews. */
export const techReviewIssueIds: ReadonlySet<string> = new Set(
	collectIssueTitles(techReviewPanel).keys(),
)
