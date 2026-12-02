import type { ModerationQueueSelection } from '../../helpers/moderation-queue'

import { dbDelete, dbGet, dbPut } from './db.ts'

export interface PersistedModerationQueueState {
	version: 1
	savedAt: string
	currentQueue: {
		projectOrder?: string[]
		items: string[]
		skipped?: string[]
		total: number
		completed: string[]
		history?: string[]
		selection?: ModerationQueueSelection
		activeProjectId?: string | null
		lastUpdated: string
		skipProcessedIds?: boolean
	}
	isQueueMode: boolean
}

const STORE = 'queue'
export const MODERATION_QUEUE_KEY = 'moderation-queue:v1'

function isStringArray(value: unknown): value is string[] {
	return Array.isArray(value) && value.every((entry) => typeof entry === 'string')
}

function isPersistedStateCandidate(value: unknown): value is PersistedModerationQueueState {
	if (!value || typeof value !== 'object') return false

	const candidate = value as PersistedModerationQueueState
	if (candidate.version !== 1) return false
	if (typeof candidate.savedAt !== 'string') return false
	if (typeof candidate.isQueueMode !== 'boolean') return false

	const queue = candidate.currentQueue
	if (!queue || typeof queue !== 'object') return false
	if (queue.projectOrder !== undefined && !isStringArray(queue.projectOrder)) return false
	if (!isStringArray(queue.items)) return false
	if (queue.skipped !== undefined && !isStringArray(queue.skipped)) return false
	if (typeof queue.total !== 'number' || Number.isNaN(queue.total)) return false
	if (!isStringArray(queue.completed)) return false
	if (queue.history !== undefined && !isStringArray(queue.history)) return false
	if (queue.activeProjectId != null && typeof queue.activeProjectId !== 'string') return false
	if (typeof queue.lastUpdated !== 'string') return false
	if (queue.skipProcessedIds !== undefined && typeof queue.skipProcessedIds !== 'boolean')
		return false

	return true
}

export async function loadQueueState(): Promise<PersistedModerationQueueState | null> {
	if (!import.meta.client) return null

	try {
		const raw = await dbGet<unknown>(STORE, MODERATION_QUEUE_KEY)
		if (!isPersistedStateCandidate(raw)) return null
		return raw
	} catch (error) {
		console.debug('Failed to load moderation queue from IndexedDB:', error)
		return null
	}
}

export async function saveQueueState(state: PersistedModerationQueueState): Promise<void> {
	if (!import.meta.client) return

	try {
		await dbPut(STORE, MODERATION_QUEUE_KEY, state)
	} catch (error) {
		console.debug('Failed to save moderation queue to IndexedDB:', error)
	}
}

export async function clearQueueState(): Promise<void> {
	if (!import.meta.client) return

	try {
		await dbDelete(STORE, MODERATION_QUEUE_KEY)
	} catch (error) {
		console.debug('Failed to clear moderation queue from IndexedDB:', error)
	}
}
