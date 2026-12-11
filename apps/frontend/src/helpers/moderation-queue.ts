import type { Labrinth } from '@modrinth/api-client'

export const moderationQueueLabels: Record<Labrinth.Moderation.Internal.QueueKind, string> = {
	in_review: 'In review',
	scheduled_for_approval: 'Scheduled to publish',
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
