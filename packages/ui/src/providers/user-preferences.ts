import type { Labrinth } from '@modrinth/api-client'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, type ComputedRef } from 'vue'

import { defineMessages, useVIntl } from '../composables/i18n'
import type { AuthProvider } from './auth'
import { createContext } from './create-context'
import type { AbstractWebNotificationManager } from './web-notifications'

export const userPreferencesQueryKey = (userId: string | null | undefined) =>
	['user', userId ?? null, 'preferences', 'v3'] as const

export interface UserPreferencesContext {
	preferences: ComputedRef<Labrinth.Users.v3.UserPreferences | undefined>
	isLoading: ComputedRef<boolean>
	isUpdating: ComputedRef<boolean>
	updatePreferences: (
		preferences: Labrinth.Users.v3.PartialUserPreferences,
	) => Promise<Labrinth.Users.v3.UserPreferences | undefined>
}

const [injectUserPreferencesContext, provideUserPreferencesContext] =
	createContext<UserPreferencesContext>('root', 'userPreferences')

export const injectUserPreferences = injectUserPreferencesContext

function mergePreferences(
	preferences: Labrinth.Users.v3.UserPreferences,
	changes: Labrinth.Users.v3.PartialUserPreferences,
): Labrinth.Users.v3.UserPreferences {
	const merged: Record<string, object> = { ...preferences }
	for (const [section, values] of Object.entries(changes)) {
		merged[section] = { ...merged[section], ...values }
	}
	return merged as Labrinth.Users.v3.UserPreferences
}

const messages = defineMessages({
	updateFailedTitle: {
		id: 'settings.preferences.update-failed.title',
		defaultMessage: 'Failed to sync settings',
	},
	updateFailedDescription: {
		id: 'settings.preferences.update-failed.description',
		defaultMessage: 'Your settings could not be saved to your Modrinth account. Please try again.',
	},
})

export function setupUserPreferencesProvider({
	auth,
	getPreferences,
	patchPreferences,
	notificationManager,
}: {
	auth: AuthProvider
	getPreferences: (userId: string) => Promise<Labrinth.Users.v3.UserPreferences>
	patchPreferences: (
		userId: string,
		preferences: Labrinth.Users.v3.PartialUserPreferences,
	) => Promise<Labrinth.Users.v3.UserPreferences>
	notificationManager: AbstractWebNotificationManager
}): UserPreferencesContext {
	const queryClient = useQueryClient()
	const { formatMessage } = useVIntl()
	const userId = computed(() => auth.user.value?.id ?? null)
	const confirmedPreferences = new Map<string, Labrinth.Users.v3.UserPreferences>()
	const pendingChanges = new Map<
		number,
		{ userId: string; changes: Labrinth.Users.v3.PartialUserPreferences }
	>()
	let nextPendingChangeId = 0

	function withPendingChanges(
		targetUserId: string,
		preferences: Labrinth.Users.v3.UserPreferences,
	): Labrinth.Users.v3.UserPreferences {
		let merged = preferences
		for (const pending of pendingChanges.values()) {
			if (pending.userId === targetUserId) {
				merged = mergePreferences(merged, pending.changes)
			}
		}
		return merged
	}

	function syncCachedPreferences(targetUserId: string) {
		const confirmed = confirmedPreferences.get(targetUserId)
		if (!confirmed) return

		queryClient.setQueryData(
			userPreferencesQueryKey(targetUserId),
			withPendingChanges(targetUserId, confirmed),
		)
	}

	const preferencesQuery = useQuery({
		queryKey: computed(() => userPreferencesQueryKey(userId.value)),
		queryFn: async () => {
			const targetUserId = userId.value
			if (!targetUserId) {
				throw new Error('A signed-in user is required to fetch preferences')
			}

			const preferences = await getPreferences(targetUserId)
			confirmedPreferences.set(targetUserId, preferences)
			return withPendingChanges(targetUserId, preferences)
		},
		enabled: computed(() => Boolean(userId.value)),
		staleTime: 30_000,
	})

	let updateQueue = Promise.resolve()
	const preferencesMutation = useMutation({
		mutationFn: ({
			userId,
			preferences,
		}: {
			userId: string
			preferences: Labrinth.Users.v3.PartialUserPreferences
		}) => {
			const request = updateQueue.then(() => patchPreferences(userId, preferences))
			updateQueue = request.then(
				() => undefined,
				() => undefined,
			)
			return request
		},
		onMutate: async ({ userId, preferences }) => {
			const queryKey = userPreferencesQueryKey(userId)
			await queryClient.cancelQueries({ queryKey })

			if (!confirmedPreferences.has(userId)) {
				const cached = queryClient.getQueryData<Labrinth.Users.v3.UserPreferences>(queryKey)
				if (cached) {
					confirmedPreferences.set(userId, cached)
				}
			}

			const pendingChangeId = nextPendingChangeId++
			pendingChanges.set(pendingChangeId, { userId, changes: preferences })
			syncCachedPreferences(userId)

			return { pendingChangeId }
		},
		onSuccess: (preferences, variables, context) => {
			pendingChanges.delete(context.pendingChangeId)
			confirmedPreferences.set(variables.userId, preferences)
			syncCachedPreferences(variables.userId)
		},
		onError: (_error, variables, context) => {
			if (context) {
				pendingChanges.delete(context.pendingChangeId)
			}
			syncCachedPreferences(variables.userId)
			void queryClient.invalidateQueries({
				queryKey: userPreferencesQueryKey(variables.userId),
			})
			notificationManager.addNotification({
				type: 'warning',
				title: formatMessage(messages.updateFailedTitle),
				text: formatMessage(messages.updateFailedDescription),
			})
		},
	})

	const context: UserPreferencesContext = {
		preferences: computed(() => preferencesQuery.data.value),
		isLoading: computed(() => preferencesQuery.isLoading.value),
		isUpdating: computed(() => preferencesMutation.isPending.value),
		updatePreferences: async (preferences) => {
			if (!userId.value) return undefined

			return preferencesMutation.mutateAsync({
				userId: userId.value,
				preferences,
			})
		},
	}

	provideUserPreferencesContext(context)
	return context
}
