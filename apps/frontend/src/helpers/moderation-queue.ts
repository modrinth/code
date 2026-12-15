import type { Labrinth } from '@modrinth/api-client'

export const moderationQueueLabels: Record<Labrinth.Moderation.Internal.QueueKind, string> = {
	in_review: 'In review',
	scheduled_for_approval: 'Scheduled',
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

export const moderationScheduledOutcomes = [
	{ value: 'approved', label: 'Approved' },
	{ value: 'withheld', label: 'Withheld' },
	{ value: 'rejected', label: 'Rejected' },
]

export const moderationSubmissionKinds = [
	{ value: 'new', label: 'New' },
	{ value: 'resubmission', label: 'Resubmission' },
] as const

export type ModerationQueueFilters = {
	project_types: string[]
	submission_kind?: Labrinth.Moderation.Internal.QueueSubmissionKind
	project_flags: string[]
}

export function defaultModerationQueueFilters(): ModerationQueueFilters {
	return { project_types: [], project_flags: [] }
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

export function queueOrderOptions(kind: ModerationQueueSelection['queue_kind']) {
	const scheduled = kind === 'scheduled_for_approval'
	return [
		{ value: 'oldest_first', label: scheduled ? 'Earliest approval first' : 'Oldest first' },
		{ value: 'newest_first', label: scheduled ? 'Latest approval first' : 'Newest first' },
	] as const
}

export const recentlyChangedWithinDays = [1, 3, 7, 30] as const

export type RecentlyChangedFilters = {
	outcome?: Labrinth.Moderation.Internal.ReviewOutcome
	source?: Labrinth.Moderation.Internal.ChangeSource
	changed_within: (typeof recentlyChangedWithinDays)[number]
	order: Labrinth.Moderation.Internal.QueueOrder
}

export function defaultRecentlyChangedFilters(): RecentlyChangedFilters {
	return { outcome: 'approved', source: 'auto', changed_within: 3, order: 'newest_first' }
}
