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

function isLabelledToggle(value: object): value is { id: string; label: string } {
	return (
		'type' in value &&
		value.type === 'toggle' &&
		'id' in value &&
		typeof value.id === 'string' &&
		'label' in value &&
		typeof value.label === 'string'
	)
}

/** The first text `pick` finds for each ID anywhere inside these checklist definitions. */
function collectById(definitions: unknown, pick: (value: object) => [string, string] | undefined) {
	const found = new Map<string, string>()
	const seen = new WeakSet<object>()
	const visit = (value: unknown) => {
		if (!value || typeof value !== 'object' || seen.has(value)) return
		seen.add(value)
		const entry = pick(value)
		if (entry && !found.has(entry[0])) found.set(...entry)
		for (const child of Object.values(value)) visit(child)
	}
	visit(definitions)
	return found
}

const collectIssueTitles = (definitions: unknown) =>
	collectById(definitions, (value) => (isIssue(value) ? [value.id, value.title] : undefined))

/** Issue titles by issue ID, read from the moderation checklist definitions. */
export const issueTitles: ReadonlyMap<string, string> = collectIssueTitles(reviewPanels)

/** Labels of the toggles with a fixed label by toggle ID, read from the moderation checklist definitions. */
export const toggleLabels: ReadonlyMap<string, string> = collectById(reviewPanels, (value) =>
	isLabelledToggle(value) ? [value.id, value.label] : undefined,
)

/** Issues raised from the tech review panel, which run results leave out of recorded reviews. */
export const techReviewIssueIds: ReadonlySet<string> = new Set(
	collectIssueTitles(techReviewPanel).keys(),
)
