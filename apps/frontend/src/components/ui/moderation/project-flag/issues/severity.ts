import type { ReviewLabel } from '../local-run'

/** How much a review issue matters, most important first. Unrated issues have no listed severity. */
export type Severity = 'critical' | 'high' | 'low' | 'unrated'
export const severityOrder: readonly Severity[] = ['critical', 'high', 'low', 'unrated']
export const severityLabels: Record<Severity, string> = {
	critical: 'Critical',
	high: 'High',
	low: 'Low',
	unrated: 'Unrated',
}

type Rated = Exclude<Severity, 'unrated'>
const ratedOrder: readonly Rated[] = ['critical', 'high', 'low']

/** Severity agreed with moderators for each checklist issue, before its toggles adjust it. Tech review issues are left out, as run results drop them. */
const listedSeverities: Readonly<Record<string, Rated>> = {
	'icon-inappropriate': 'critical',
	'permissions-prohibited-external-content': 'critical',
	'reupload-reupload': 'critical',
	'reupload-insufficient-fork': 'critical',
	'reupload-identity-verification': 'critical',
	'reupload-identity-verification-server': 'critical',
	'rules-cheat-or-hack-advertising': 'critical',
	'rules-prohibited-content': 'critical',
	'undefined-project-no-versions': 'critical',
	'description-clarity': 'high',
	disclosures: 'high',
	'gallery-not-relevant': 'high',
	'gallery-showcase-clarity': 'high',
	'flashing-icon-issue': 'high',
	'icon-similarities': 'high',
	'license-invalid-link': 'high',
	'permissions-invalid-permissions': 'high',
	'permissions-missing-permissions': 'high',
	'permissions-non-commercial-external-content': 'high',
	'permissions-excessive-overrides': 'high',
	'reupload-unclear-fork': 'high',
	'reupload-request-proof': 'high',
	'reupload-request-proof-server': 'high',
	'reupload-custom-pack-prohibited': 'high',
	'reupload-missing-attribution': 'high',
	'reupload-custom-pack-verification': 'high',
	'rules-paid-access-server': 'high',
	'rules-server-side-opt-in': 'high',
	'rules-ai-generated': 'high',
	'rules-ai-images': 'high',
	'temp-server': 'high',
	'title-similarities': 'high',
	'versions-vanilla-assets': 'high',
	'versions-redist-libs': 'high',
	'versions-incorrect-project-type': 'high',
	'versions-incorrect-additional-files': 'high',
	'categories-inaccurate': 'low',
	'description-insufficient': 'low',
	'description-non-english': 'low',
	'description-headers-as-body': 'low',
	'description-image-only': 'low',
	'description-non-standard-text': 'low',
	'gallery-insufficient': 'low',
	'license-no-source': 'low',
	links: 'low',
	'metadata-environment': 'low',
	'metadata-dependencies': 'low',
	'metadata-game-versions': 'low',
	'versions-alternate-versions': 'low',
	'summary-insufficient': 'low',
	'summary-non-english': 'low',
	'summary-formatting': 'low',
	'slug-misused': 'low',
	'title-useless-info': 'low',
}

/** Toggles that raise an issue one level when picked for it. */
const raisingToggles: Readonly<Record<string, string>> = {
	'categories-inaccurate': 'categories-optimization-misused',
	'description-insufficient': 'description-unfinished',
	'license-no-source': 'license-fork',
	'rules-ai-generated': 'rules-ai-fork',
	'rules-server-side-opt-in': 'rules-server-side-opt-in-dupes',
}

/** Disclosure toggles for wording problems only, such as `aic-disclosure-non_english`; an issue raised only for these is one level lower. */
const minorDisclosureToggle = /-(non_english|formatting)/

const prohibitedContent = 'rules-prohibited-content'
const prohibitedToggle = (name: string) => `${prohibitedContent}-${name}`
const criticalProhibitedToggles = new Set(
	[
		'objectionable',
		'harmful',
		'misleading',
		'discriminatory',
		'illegal-activity',
		'impersonation',
	].map(prohibitedToggle),
)
const lowProhibitedToggles = new Set(
	['mojang-bypass', 'profanity', 'false-endorsement'].map(prohibitedToggle),
)
/** Piracy is rated High, over the Critical rating of the illegal activity toggle it sits under. */
const piracyToggle = prohibitedToggle('illegal-activity-piracy')
const illegalActivityToggle = prohibitedToggle('illegal-activity')

function own<T>(record: Readonly<Record<string, T>>, key: string) {
	return Object.hasOwn(record, key) ? record[key] : undefined
}

function shift(severity: Rated, levels: number): Rated {
	const index = ratedOrder.indexOf(severity) - levels
	return ratedOrder[Math.min(ratedOrder.length - 1, Math.max(0, index))]
}

/** The most important of these severities; null when there are none. */
export function highestSeverity(severities: Iterable<Severity>): Severity | null {
	let highest: Severity | null = null
	for (const severity of severities) {
		if (!highest || severityOrder.indexOf(severity) < severityOrder.indexOf(highest)) {
			highest = severity
		}
	}
	return highest
}

const prohibitedToggleSeverity = (toggle: string): Rated =>
	criticalProhibitedToggles.has(toggle)
		? 'critical'
		: lowProhibitedToggles.has(toggle)
			? 'low'
			: 'high'

/** Prohibited content is rated by its most serious toggle: some are Critical, some Low and the rest High. */
function prohibitedContentRating(toggles: readonly string[], listed: Rated): IssueRating {
	const rated = toggles.includes(piracyToggle)
		? toggles.filter((toggle) => toggle !== illegalActivityToggle)
		: toggles
	const severity = highestSeverity(rated.map(prohibitedToggleSeverity))
	if (!severity || severity === listed) return { severity: listed, modifiers: [] }
	return {
		severity,
		modifiers: rated.filter((toggle) => prohibitedToggleSeverity(toggle) === severity),
	}
}

/** An issue's severity on one review, with what moved it off its listed severity. */
export interface IssueRating {
	severity: Severity
	/** The toggles, or other issues of the review, that changed the listed severity; empty when it applies. */
	modifiers: readonly string[]
}

/**
 * How much one of a review's issues matters: its listed severity, adjusted by the toggles moderators picked
 * for it. Without recorded toggles, the issue keeps its listed severity.
 */
export function issueRating(
	issueId: string,
	label: Pick<ReviewLabel, 'issue_ids' | 'issue_toggle_ids'>,
): IssueRating {
	const listed = own(listedSeverities, issueId)
	if (!listed) return { severity: 'unrated', modifiers: [] }
	const toggles = label.issue_toggle_ids?.get(issueId) ?? []
	if (issueId === prohibitedContent) return prohibitedContentRating(toggles, listed)
	if (issueId === 'metadata-game-versions' && label.issue_ids?.includes('metadata-loaders')) {
		return { severity: 'high', modifiers: ['metadata-loaders'] }
	}
	const raising = own(raisingToggles, issueId)
	if (raising && toggles.includes(raising)) {
		return { severity: shift(listed, 1), modifiers: [raising] }
	}
	if (
		issueId === 'disclosures' &&
		toggles.length &&
		toggles.every((toggle) => minorDisclosureToggle.test(toggle))
	) {
		return { severity: shift(listed, -1), modifiers: toggles }
	}
	return { severity: listed, modifiers: [] }
}

export function issueSeverity(
	issueId: string,
	label: Pick<ReviewLabel, 'issue_ids' | 'issue_toggle_ids'>,
): Severity {
	return issueRating(issueId, label).severity
}

/** Each issue of a review with its severity, most important first. */
export function reviewIssueSeverities(label: Pick<ReviewLabel, 'issue_ids' | 'issue_toggle_ids'>) {
	return (label.issue_ids ?? [])
		.map((id) => ({ id, severity: issueSeverity(id, label) }))
		.sort((a, b) => severityOrder.indexOf(a.severity) - severityOrder.indexOf(b.severity))
}
