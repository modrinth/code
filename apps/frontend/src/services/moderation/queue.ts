import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import { injectModrinthClient } from '@modrinth/ui'
import { computed, proxyRefs, ref } from 'vue'

import type { ModerationQueueSelection } from '../../helpers/moderation-queue'

import {
	loadQueueState,
	type PersistedModerationQueueState,
	saveQueueState,
} from './queue-storage.ts'

export interface ModerationQueue {
	selection?: ModerationQueueSelection
	projectOrder: string[]
	items: string[]
	skipped: string[]
	total: number
	completed: string[]
	history: string[]
	activeProjectId: string | null
	lastUpdated: Date
	skipProcessedIds?: boolean
}

export type LockStatusResponse = Labrinth.Moderation.Internal.LockStatusResponse
export type LocksStatusResponse = Labrinth.Moderation.Internal.LocksStatusResponse

export interface ModerationQueueService {
	currentQueue: ModerationQueue
	isQueueMode: boolean
	hydrated: boolean
	ready: Promise<void>

	queueLength: number
	hasItems: boolean
	hasSkipped: boolean
	progress: number

	setQueue(
		projectIds: string[],
		skipProcessedIds?: boolean,
		selection?: ModerationQueueSelection,
	): Promise<void>
	completeProject(projectId: string): Promise<boolean>
	deferProject(projectId: string): Promise<boolean>
	excludeProject(projectId: string): Promise<boolean>
	startSkippedReview(): Promise<void>
	excludeProjects(ids: string[]): Promise<void>
	getCurrentProjectId(): string | null
	resetQueue(): Promise<void>
	visitProject(projectId: string, back?: boolean): Promise<void>

	checkLock(projectId: string, throwOnError?: boolean): Promise<LockStatusResponse>
	checkLocks(throwOnError?: boolean): Promise<LocksStatusResponse>
}

const EMPTY_QUEUE: ModerationQueue = {
	projectOrder: [],
	items: [],
	skipped: [],
	total: 0,
	completed: [],
	history: [],
	activeProjectId: null,
	lastUpdated: new Date(),
	skipProcessedIds: false,
}

function createEmptyQueue(): ModerationQueue {
	return {
		...EMPTY_QUEUE,
		lastUpdated: new Date(),
		projectOrder: [],
		items: [],
		skipped: [],
		completed: [],
		history: [],
	}
}

function savedSelection(
	selection?: ModerationQueueSelection,
): ModerationQueueSelection | undefined {
	if (
		!selection ||
		!['in_review', 'scheduled_for_approval'].includes(selection.queue_kind) ||
		!['oldest_first', 'newest_first'].includes(selection.order) ||
		!Array.isArray(selection.project_types) ||
		!selection.project_types.every((type) => typeof type === 'string') ||
		!Array.isArray(selection.project_flags) ||
		!selection.project_flags.every((flag) => typeof flag === 'string') ||
		(selection.submission_kind !== undefined &&
			!['new', 'resubmission'].includes(selection.submission_kind))
	)
		return undefined
	return {
		...selection,
		project_types: [...selection.project_types],
		project_flags: [...selection.project_flags],
	}
}

function sanitizeQueue(raw: PersistedModerationQueueState['currentQueue']): ModerationQueue {
	const lastUpdated = new Date(raw.lastUpdated)
	const items = raw.items.filter((id): id is string => typeof id === 'string')
	const skipped = (raw.skipped ?? []).filter((id): id is string => typeof id === 'string')
	const completed = (raw.completed ?? []).filter((id): id is string => typeof id === 'string')
	const minimumTotal = items.length + completed.length
	const total = Number.isFinite(raw.total)
		? Math.max(Math.trunc(raw.total), minimumTotal)
		: minimumTotal

	return {
		selection: savedSelection(raw.selection),
		projectOrder: [
			...new Set([
				...(raw.projectOrder ?? raw.history ?? []),
				...(raw.activeProjectId ? [raw.activeProjectId] : []),
				...completed,
				...skipped,
				...items,
			]),
		],
		items,
		skipped,
		total,
		completed,
		history: (raw.history ?? []).filter((id): id is string => typeof id === 'string'),
		activeProjectId: typeof raw.activeProjectId === 'string' ? raw.activeProjectId : null,
		lastUpdated: Number.isNaN(lastUpdated.getTime()) ? new Date() : lastUpdated,
		skipProcessedIds: raw.skipProcessedIds,
	}
}

function persistedPayload(
	queue: ModerationQueue,
	isQueueMode: boolean,
): PersistedModerationQueueState {
	return {
		version: 1,
		savedAt: new Date().toISOString(),
		currentQueue: {
			selection: savedSelection(queue.selection),
			projectOrder: [...queue.projectOrder],
			items: [...queue.items],
			skipped: [...queue.skipped],
			total: queue.total,
			completed: [...queue.completed],
			history: [...queue.history],
			activeProjectId: queue.activeProjectId,
			lastUpdated: queue.lastUpdated.toISOString(),
			skipProcessedIds: queue.skipProcessedIds,
		},
		isQueueMode,
	}
}

function createModerationQueueState(client: AbstractModrinthClient = injectModrinthClient()) {
	const currentQueue = ref(createEmptyQueue())
	const isQueueMode = ref(false)
	const hydrated = ref(false)

	const queueLength = computed(() => currentQueue.value.items.length)
	const hasItems = computed(() => currentQueue.value.items.length > 0)
	const hasSkipped = computed(() => currentQueue.value.skipped.length > 0)
	const progress = computed(() => {
		if (currentQueue.value.total === 0) return 0
		return (currentQueue.value.total - currentQueue.value.items.length) / currentQueue.value.total
	})
	let mutationChain = Promise.resolve()

	const ready = (async () => {
		if (import.meta.server) {
			hydrated.value = true
			return
		}

		try {
			const persisted = await loadQueueState()
			if (persisted?.currentQueue) {
				currentQueue.value = sanitizeQueue(persisted.currentQueue)
				isQueueMode.value = persisted.isQueueMode
			}
		} catch {
			currentQueue.value = createEmptyQueue()
			isQueueMode.value = false
		} finally {
			hydrated.value = true
		}
	})()

	async function persist(): Promise<void> {
		if (import.meta.server) return
		await saveQueueState(persistedPayload(currentQueue.value, isQueueMode.value))
	}

	async function withMutation<T>(callback: () => T): Promise<T> {
		const run = async () => {
			await ready
			const value = callback()
			await persist()
			return value
		}

		const result = mutationChain.then(run, run)
		mutationChain = result.then(
			() => undefined,
			() => undefined,
		)
		return result
	}

	function setQueueState(
		items: string[],
		skipProcessedIds?: boolean,
		selection?: ModerationQueueSelection,
	) {
		isQueueMode.value = true
		currentQueue.value = {
			selection: savedSelection(selection),
			projectOrder: [...items],
			items: [...items],
			skipped: [],
			total: items.length,
			completed: [],
			history: [],
			activeProjectId: null,
			lastUpdated: new Date(),
			skipProcessedIds: skipProcessedIds,
		}
	}

	async function setQueue(
		projectIds: string[],
		skipProcessedIds?: boolean,
		selection?: ModerationQueueSelection,
	): Promise<void> {
		await withMutation(() => {
			setQueueState(projectIds, skipProcessedIds, selection)
		})
	}

	async function completeProject(projectId: string): Promise<boolean> {
		return withMutation(() => {
			if (!currentQueue.value.items.includes(projectId)) {
				return currentQueue.value.items.length > 0
			}

			currentQueue.value.completed = [...currentQueue.value.completed, projectId]
			currentQueue.value.items = currentQueue.value.items.filter((id) => id !== projectId)
			currentQueue.value.lastUpdated = new Date()

			return currentQueue.value.items.length > 0
		})
	}

	async function visitProject(projectId: string, back = false): Promise<void> {
		await withMutation(() => {
			const queue = currentQueue.value
			if (queue.activeProjectId === projectId) return
			if (back) {
				const index = queue.history.lastIndexOf(projectId)
				if (index === -1) return
				queue.history = queue.history.slice(0, index)
			} else if (queue.activeProjectId) {
				queue.history = [...queue.history, queue.activeProjectId]
			}
			queue.activeProjectId = projectId
			if (queue.skipped.includes(projectId)) {
				queue.skipped = queue.skipped.filter((id) => id !== projectId)
				queue.items = [projectId, ...queue.items.filter((id) => id !== projectId)]
			}
			queue.lastUpdated = new Date()
		})
	}

	async function excludeProject(projectId: string): Promise<boolean> {
		return withMutation(() => {
			if (!currentQueue.value.items.includes(projectId)) {
				return currentQueue.value.items.length > 0
			}

			currentQueue.value.items = currentQueue.value.items.filter((id) => id !== projectId)
			currentQueue.value.lastUpdated = new Date()

			return currentQueue.value.items.length > 0
		})
	}

	async function deferProject(projectId: string): Promise<boolean> {
		return withMutation(() => {
			if (!currentQueue.value.items.includes(projectId)) {
				return currentQueue.value.items.length > 0
			}

			currentQueue.value.items = currentQueue.value.items.filter((id) => id !== projectId)
			currentQueue.value.skipped = [...currentQueue.value.skipped, projectId]
			currentQueue.value.lastUpdated = new Date()

			return currentQueue.value.items.length > 0
		})
	}

	async function excludeProjects(ids: string[]) {
		if (!ids.length) return
		const excluded = new Set(ids)
		await withMutation(() => {
			currentQueue.value.items = currentQueue.value.items.filter((id) => !excluded.has(id))
			currentQueue.value.lastUpdated = new Date()
		})
	}

	async function startSkippedReview(): Promise<void> {
		await withMutation(() => {
			const skipped = new Set(currentQueue.value.skipped)
			currentQueue.value.items = currentQueue.value.projectOrder.filter((id) => skipped.has(id))
			currentQueue.value.skipped = []
			currentQueue.value.activeProjectId = null
			currentQueue.value.lastUpdated = new Date()
		})
	}

	function getCurrentProjectId(): string | null {
		return currentQueue.value.items[0] || null
	}

	async function resetQueue(): Promise<void> {
		await withMutation(() => {
			isQueueMode.value = false
			currentQueue.value = createEmptyQueue()
		})
	}

	async function checkLock(projectId: string, throwOnError = false): Promise<LockStatusResponse> {
		await ready

		try {
			const response = await client.labrinth.moderation_internal.checkLock(projectId)
			return response
		} catch (error) {
			console.error('Failed to check moderation lock:', error)
			if (throwOnError) throw error
			return { locked: false, is_own_lock: false }
		}
	}

	async function checkLocks(throwOnError = false): Promise<LocksStatusResponse> {
		await ready

		try {
			return await client.labrinth.moderation_internal.checkLocks()
		} catch (error) {
			console.error('Failed to check moderation locks:', error)
			if (throwOnError) throw error
			return {}
		}
	}

	return proxyRefs({
		currentQueue,
		isQueueMode,
		hydrated,
		ready,

		queueLength,
		hasItems,
		hasSkipped,
		progress,

		setQueue,
		completeProject,
		deferProject,
		excludeProject,
		excludeProjects,
		startSkippedReview,
		getCurrentProjectId,
		resetQueue,
		visitProject,

		checkLock,
		checkLocks,
	}) as ModerationQueueService
}

export const createModerationQueueService = createModerationQueueState

const moderationQueueServices = new WeakMap<object, ModerationQueueService>()

export function useModerationQueue(): ModerationQueueService {
	const nuxtApp = useNuxtApp()
	const existingService = moderationQueueServices.get(nuxtApp)
	if (existingService) return existingService

	const service = createModerationQueueService()
	moderationQueueServices.set(nuxtApp, service)
	return service
}
