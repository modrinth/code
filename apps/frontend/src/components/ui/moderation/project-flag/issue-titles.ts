import { reviewPanels } from '@modrinth/moderation/src/data/issues'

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

function collectIssueTitles() {
	const titles = new Map<string, string>()
	const seen = new WeakSet<object>()
	const visit = (value: unknown) => {
		if (!value || typeof value !== 'object' || seen.has(value)) return
		seen.add(value)
		if (isIssue(value) && !titles.has(value.id)) titles.set(value.id, value.title)
		for (const child of Object.values(value)) visit(child)
	}
	visit(reviewPanels)
	return titles
}

/** Issue titles by issue ID, read from the moderation checklist definitions. */
export const issueTitles: ReadonlyMap<string, string> = collectIssueTitles()
