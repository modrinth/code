import type { Labrinth } from '@modrinth/api-client'

export const moderationQueueLabels: Record<Labrinth.Moderation.Internal.QueueKind, string> = {
	in_review: 'In review',
	scheduled_for_approval: 'Scheduled approval',
	scheduled_for_withholding: 'Scheduled withhold',
	scheduled_for_rejection: 'Scheduled rejection',
}

export const scheduledQueueKinds = [
	{ value: 'scheduled_for_approval', label: 'Approval' },
	{ value: 'scheduled_for_withholding', label: 'Withhold' },
	{ value: 'scheduled_for_rejection', label: 'Rejection' },
] as const

export type ScheduledQueueKind = (typeof scheduledQueueKinds)[number]['value']

export function isScheduledQueueKind(kind: string): kind is ScheduledQueueKind {
	return scheduledQueueKinds.some((option) => option.value === kind)
}

export type ModerationView = Labrinth.Moderation.Internal.QueueKind | 'recently_changed'

export const moderationViewLabels: Record<ModerationView, string> = {
	...moderationQueueLabels,
	recently_changed: 'Recently reviewed',
}

export const moderationProjectTypes = [
	{ value: 'mod', label: 'Mods' },
	{ value: 'modpack', label: 'Modpacks' },
	{ value: 'resourcepack', label: 'Resource packs' },
	{ value: 'datapack', label: 'Data packs' },
	{ value: 'shader', label: 'Shaders' },
	{ value: 'plugin', label: 'Plugins' },
	{ value: 'minecraft_java_server', label: 'Servers' },
]

export const moderationReviewOutcomes = [
	{ value: 'approved', label: 'Approved' },
	{ value: 'rejected', label: 'Rejected' },
	{ value: 'withheld', label: 'Withheld' },
] as const

export const moderationChangeSources = [
	{ value: 'auto', label: 'Automatic' },
	{ value: 'manual', label: 'Manual' },
] as const

export const moderationSubmissionKinds = [
	{ value: 'new', label: 'New' },
	{ value: 'resubmission', label: 'Resubmission' },
] as const

export const moderationTechReviewOptions = [
	{ value: 'including', label: 'Include tech review', shortLabel: 'Include TR' },
	{ value: 'exclude', label: 'Exclude tech review', shortLabel: 'Exclude TR' },
	{ value: 'only', label: 'Only tech review', shortLabel: 'Only TR' },
] as const satisfies readonly {
	value: Labrinth.Moderation.Internal.TechReviewFilter
	label: string
	shortLabel: string
}[]

export function techReviewShortLabel(value: Labrinth.Moderation.Internal.TechReviewFilter) {
	return moderationTechReviewOptions.find((option) => option.value === value)?.shortLabel
}

/** The option values found in `values`, deduplicated and in option order. */
export function tickedValues<T extends string>(
	options: readonly { value: T }[],
	values: unknown,
): T[] {
	if (!Array.isArray(values)) return []
	return options.map((option) => option.value).filter((value) => values.includes(value))
}

/** The value to send for a single-value API filter: only set when exactly one option is ticked. */
export function singleTicked<T>(values: readonly T[]): T | undefined {
	return values.length === 1 ? values[0] : undefined
}

function stringList(values: unknown): string[] {
	return Array.isArray(values)
		? values.filter((value): value is string => typeof value === 'string')
		: []
}

export type ModerationQueueFilters = {
	project_types: string[]
	/** Ticked submission kinds; none or both select every submission. */
	submission_kinds: Labrinth.Moderation.Internal.QueueSubmissionKind[]
	project_flags: string[]
	tech_review: Labrinth.Moderation.Internal.TechReviewFilter
}

export const defaultTechReview: ModerationQueueFilters['tech_review'] = 'including'

export function defaultModerationQueueFilters(): ModerationQueueFilters {
	return {
		project_types: [],
		submission_kinds: [],
		project_flags: [],
		tech_review: defaultTechReview,
	}
}

/** The filter fields the queue and recently changed queries share. */
export function moderationFilterRequest({
	project_types,
	submission_kinds,
	project_flags,
	tech_review,
}: ModerationQueueFilters): Labrinth.Moderation.Internal.ModerationProjectFilters {
	return {
		project_types,
		project_flags,
		submission_kind: singleTicked(submission_kinds),
		tech_review,
	}
}

/** Reads queue filters from saved or linked data, dropping anything invalid. */
export function parseModerationQueueFilters(value: unknown): ModerationQueueFilters {
	const saved = value && typeof value === 'object' ? (value as Record<string, unknown>) : {}
	return {
		project_types: tickedValues(moderationProjectTypes, saved.project_types),
		submission_kinds: tickedValues(moderationSubmissionKinds, saved.submission_kinds),
		project_flags: [...new Set(stringList(saved.project_flags))],
		tech_review:
			moderationTechReviewOptions.find((option) => option.value === saved.tech_review)?.value ??
			defaultTechReview,
	}
}

export function formatModerationFlag(key: string) {
	return key.replace(/[_-]+/g, ' ').replace(/^./, (letter) => letter.toUpperCase())
}

/** Picker options for the known flag keys, keeping selected keys the list no longer has. */
export function moderationFlagOptions(keys: readonly string[], selected: readonly string[]) {
	return [...new Set([...keys, ...selected])].sort().map((value) => ({
		value,
		label: formatModerationFlag(value),
		searchTerms: [value],
	}))
}

export type ModerationQueueSelection = ModerationQueueFilters & {
	queue_kind: Labrinth.Moderation.Internal.QueueKind
	order: Labrinth.Moderation.Internal.QueueOrder
}

export function moderationQueueRequest(
	selection: ModerationQueueSelection,
): Labrinth.Moderation.Internal.QueueRequest {
	return {
		...moderationFilterRequest(selection),
		queue_kind: selection.queue_kind,
		order: selection.order,
	}
}

export function queueOrderOptions(kind: ModerationQueueSelection['queue_kind']) {
	const scheduled = isScheduledQueueKind(kind)
	return [
		{ value: 'oldest_first', label: scheduled ? 'Applies first' : 'Oldest first' },
		{ value: 'oldest_initial', label: 'Oldest by first submission' },
		{ value: 'newest_first', label: scheduled ? 'Applies last' : 'Newest first' },
	] as const
}

export const recentlyChangedWithinDays = [1, 3, 7, 30, 90, 365] as const

export type RecentlyChangedFilters = ModerationQueueFilters & {
	/** At most one ticked outcome; none selects every outcome. */
	outcomes: Labrinth.Moderation.Internal.ReviewOutcome[]
	/** Ticked review types; none or both select every change. */
	sources: Labrinth.Moderation.Internal.ChangeSource[]
	changed_within: (typeof recentlyChangedWithinDays)[number]
	order: Labrinth.Moderation.Internal.QueueOrder
}

export function defaultRecentlyChangedFilters(): RecentlyChangedFilters {
	return {
		...defaultModerationQueueFilters(),
		outcomes: [],
		sources: ['auto'],
		changed_within: 3,
		order: 'newest_first',
	}
}

/** Reads saved recently reviewed filters. */
export function parseRecentlyChangedFilters(raw: string): RecentlyChangedFilters {
	const defaults = defaultRecentlyChangedFilters()
	let saved: Record<string, unknown>
	try {
		const parsed: unknown = JSON.parse(raw)
		if (!parsed || typeof parsed !== 'object') return defaults
		saved = parsed as Record<string, unknown>
	} catch {
		return defaults
	}
	const { outcomes, sources, changed_within, order } = saved
	return {
		...parseModerationQueueFilters(saved),
		outcomes: Array.isArray(outcomes)
			? tickedValues(moderationReviewOutcomes, outcomes).slice(0, 1)
			: defaults.outcomes,
		sources: Array.isArray(sources)
			? tickedValues(moderationChangeSources, sources)
			: defaults.sources,
		changed_within:
			recentlyChangedWithinDays.find((days) => days === changed_within) ?? defaults.changed_within,
		order: order === 'oldest_first' || order === 'newest_first' ? order : defaults.order,
	}
}
