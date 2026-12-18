import type { Labrinth } from '@modrinth/api-client'

type QueueSort = Labrinth.Moderation.Internal.QueueSort
type ScheduledOutcome = Labrinth.Moderation.Internal.ScheduledOutcome

/** Every project in review, or only those whose review has a scheduled outcome. */
export type ModerationQueueKind = Labrinth.Moderation.Internal.QueueKind['kind']

export const moderationQueueLabels: Record<ModerationQueueKind, string> = {
	in_review: 'In review',
	scheduled: 'Scheduled',
}

export const scheduledOutcomeOptions = [
	{ value: 'approved', label: 'Approval' },
	{ value: 'withheld', label: 'Withhold' },
	{ value: 'rejected', label: 'Rejection' },
] as const satisfies readonly { value: ScheduledOutcome; label: string }[]

export type ModerationView = ModerationQueueKind | 'recently_changed'

export const moderationViewLabels: Record<ModerationView, string> = {
	...moderationQueueLabels,
	recently_changed: 'Recently reviewed',
}

/** Views from before every scheduled outcome shared one queue. */
const legacyScheduledViews: Record<string, ScheduledOutcome> = {
	scheduled_for_approval: 'approved',
	scheduled_for_withholding: 'withheld',
	scheduled_for_rejection: 'rejected',
}

/** Reads a saved or linked view; the old per-outcome views open the scheduled view filtered to that outcome. */
export function parseModerationView(
	value: unknown,
): { view: ModerationView; outcomes?: ScheduledOutcome[] } | undefined {
	if (value === 'in_review' || value === 'scheduled' || value === 'recently_changed') {
		return { view: value }
	}
	const outcome = typeof value === 'string' ? legacyScheduledViews[value] : undefined
	return outcome ? { view: 'scheduled', outcomes: [outcome] } : undefined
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
	queue_kind: ModerationQueueKind
	/** Scheduled outcomes to include; empty includes every outcome. Only used by the scheduled queue. */
	scheduled_outcomes: ScheduledOutcome[]
	sort: QueueSort
	query?: string
	/** Project IDs or slugs to limit the queue to; none includes every project. */
	project_ids?: string[]
}

export function moderationQueueRequest(
	selection: ModerationQueueSelection,
): Labrinth.Moderation.Internal.QueueRequest {
	return {
		...moderationFilterRequest(selection),
		query: selection.query || undefined,
		project_ids: selection.project_ids?.length ? selection.project_ids : undefined,
		queue:
			selection.queue_kind === 'scheduled'
				? { kind: 'scheduled', outcomes: selection.scheduled_outcomes }
				: { kind: 'in_review' },
		sort: selection.sort,
	}
}

export function queueSortOptions(kind: ModerationQueueKind) {
	const scheduled = kind === 'scheduled'
	const options: { value: QueueSort; label: string }[] = [
		...(scheduled
			? ([
					{ value: 'scheduled_for_asc', label: 'Soonest scheduled' },
					{ value: 'scheduled_for_desc', label: 'Latest scheduled' },
				] as const)
			: []),
		{ value: 'queued_asc', label: scheduled ? 'Oldest submitted' : 'Oldest first' },
		{ value: 'queued_desc', label: scheduled ? 'Newest submitted' : 'Newest first' },
		{ value: 'first_submitted_asc', label: 'Oldest by first submission' },
		{ value: 'first_submitted_desc', label: 'Newest by first submission' },
		{ value: 'flags_desc', label: 'Most flags' },
		{ value: 'flags_asc', label: 'Fewest flags' },
	]
	return options
}

export type QueueSortField = 'scheduled_for' | 'queued' | 'first_submitted' | 'flags'
export type QueueSortDirection = 'asc' | 'desc'

/** The fields a queue can be sorted by; the direction is picked separately. */
export function queueSortFieldOptions(kind: ModerationQueueKind) {
	const options: { value: QueueSortField; label: string }[] = [
		...(kind === 'scheduled' ? ([{ value: 'scheduled_for', label: 'Scheduled' }] as const) : []),
		{ value: 'queued', label: 'Submitted' },
		{ value: 'first_submitted', label: 'First submitted' },
		{ value: 'flags', label: 'Flags' },
	]
	return options
}

const queueSortDirectionLabels: Record<QueueSortField, Record<QueueSortDirection, string>> = {
	scheduled_for: { asc: 'Soonest first', desc: 'Latest first' },
	queued: { asc: 'Oldest first', desc: 'Newest first' },
	first_submitted: { asc: 'Oldest first', desc: 'Newest first' },
	flags: { asc: 'Fewest first', desc: 'Most first' },
}

export function splitQueueSort(sort: QueueSort): {
	field: QueueSortField
	direction: QueueSortDirection
} {
	const separator = sort.lastIndexOf('_')
	return {
		field: sort.slice(0, separator) as QueueSortField,
		direction: sort.slice(separator + 1) as QueueSortDirection,
	}
}

export function joinQueueSort(field: QueueSortField, direction: QueueSortDirection): QueueSort {
	return `${field}_${direction}`
}

export function queueSortDirectionLabel(sort: QueueSort) {
	const { field, direction } = splitQueueSort(sort)
	return queueSortDirectionLabels[field][direction]
}

/** The direction a field starts in when picked: flags sort most first, times oldest or soonest first. */
export function defaultQueueSortDirection(field: QueueSortField): QueueSortDirection {
	return field === 'flags' ? 'desc' : 'asc'
}

export function defaultQueueSort(kind: ModerationQueueKind): QueueSort {
	return kind === 'scheduled' ? 'scheduled_for_asc' : 'first_submitted_asc'
}

/**
 * Reads a sort for a queue, falling back to the queue's default. Selections saved before
 * the sort options were split by time read their old `order` instead.
 */
export function parseQueueSort(
	kind: ModerationQueueKind,
	sort: unknown,
	legacyOrder?: unknown,
): QueueSort {
	const option = queueSortOptions(kind).find((candidate) => candidate.value === sort)
	if (option) return option.value
	const scheduled = kind === 'scheduled'
	switch (legacyOrder) {
		case 'oldest_first':
			return scheduled ? 'scheduled_for_asc' : 'queued_asc'
		case 'newest_first':
			return scheduled ? 'scheduled_for_desc' : 'queued_desc'
		case 'oldest_initial':
			return 'first_submitted_asc'
		default:
			return defaultQueueSort(kind)
	}
}

/** Reads a saved queue selection, including ones saved before the scheduled queues were merged. */
export function parseModerationQueueSelection(
	value: unknown,
): ModerationQueueSelection | undefined {
	if (!value || typeof value !== 'object') return undefined
	const saved = value as Record<string, unknown>
	const parsed = parseModerationView(saved.queue_kind)
	if (!parsed || parsed.view === 'recently_changed') return undefined
	const query = typeof saved.query === 'string' ? saved.query.trim() : ''
	const projectIds = [...new Set(stringList(saved.project_ids))]
	return {
		...parseModerationQueueFilters(saved),
		queue_kind: parsed.view,
		scheduled_outcomes:
			parsed.view === 'scheduled'
				? (parsed.outcomes ?? tickedValues(scheduledOutcomeOptions, saved.scheduled_outcomes))
				: [],
		sort: parseQueueSort(parsed.view, saved.sort, saved.order),
		query: query || undefined,
		project_ids: projectIds.length ? projectIds : undefined,
	}
}

export const recentlyChangedWithinDays = [1, 3, 7, 30, 90, 365] as const

export type RecentlyChangedFilters = ModerationQueueFilters & {
	/** At most one ticked outcome; none selects every outcome. */
	outcomes: Labrinth.Moderation.Internal.ReviewOutcome[]
	/** Ticked review types; none or both select every change. */
	sources: Labrinth.Moderation.Internal.ChangeSource[]
	/** IDs of the moderators whose changes to include; none selects every change. */
	reviewers: string[]
	changed_within: (typeof recentlyChangedWithinDays)[number]
	order: Labrinth.Moderation.Internal.QueueOrder
}

export function defaultRecentlyChangedFilters(): RecentlyChangedFilters {
	return {
		...defaultModerationQueueFilters(),
		outcomes: [],
		sources: ['auto'],
		reviewers: [],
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
	const { outcomes, sources, reviewers, changed_within, order } = saved
	return {
		...parseModerationQueueFilters(saved),
		outcomes: Array.isArray(outcomes)
			? tickedValues(moderationReviewOutcomes, outcomes).slice(0, 1)
			: defaults.outcomes,
		sources: Array.isArray(sources)
			? tickedValues(moderationChangeSources, sources)
			: defaults.sources,
		reviewers: [...new Set(stringList(reviewers))],
		changed_within:
			recentlyChangedWithinDays.find((days) => days === changed_within) ?? defaults.changed_within,
		order: order === 'oldest_first' || order === 'newest_first' ? order : defaults.order,
	}
}
