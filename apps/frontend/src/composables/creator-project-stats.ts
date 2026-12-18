import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import { moderationSettings } from '@modrinth/moderation'
import { getRemovedScopes, injectModrinthClient, useVIntl } from '@modrinth/ui'
import { isStaff } from '@modrinth/utils'
import { useQueries, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, type Ref, watch } from 'vue'

import { useAuthState } from './auth'
import { useModerationSettings } from './moderation'

export function useShowCreatorStatsOnPublicPages() {
	const auth = useAuthState()
	const settings = useModerationSettings()
	return computed(
		() =>
			isStaff(auth.value.user) &&
			settings.value.get(moderationSettings.General.ShowCreatorStatsOnPublicPages),
	)
}

/**
 * Merges every id requested in the same tick into one bulk request, so per-user
 * queries started together (such as one per table row) share a single fetch.
 */
function createBatchLoader<T>(
	loadMany: (ids: string[]) => Promise<Map<string, T>>,
	missing: (id: string) => T,
) {
	type Waiter = { resolve: (value: T) => void; reject: (error: unknown) => void }
	let pending: Map<string, Waiter[]> | null = null
	async function flush(batch: Map<string, Waiter[]>) {
		try {
			const results = await loadMany([...batch.keys()])
			for (const [id, waiters] of batch) {
				for (const waiter of waiters) {
					try {
						waiter.resolve(results.has(id) ? results.get(id)! : missing(id))
					} catch (error) {
						waiter.reject(error)
					}
				}
			}
		} catch (error) {
			for (const waiter of [...batch.values()].flat()) waiter.reject(error)
		}
	}
	return (id: string) => {
		if (!pending) {
			const batch = new Map<string, Waiter[]>()
			pending = batch
			setTimeout(() => {
				pending = null
				void flush(batch)
			})
		}
		const batch = pending
		return new Promise<T>((resolve, reject) => {
			batch.set(id, [...(batch.get(id) ?? []), { resolve, reject }])
		})
	}
}

const batchLoaders = new WeakMap<
	AbstractModrinthClient,
	{
		accountStatus: (id: string) => Promise<Labrinth.Users.v3.User>
		flaggedProjects: (id: string) => Promise<Labrinth.TechReview.Internal.FlaggedProject[]>
	}
>()

function getBatchLoaders(client: AbstractModrinthClient) {
	let loaders = batchLoaders.get(client)
	if (!loaders) {
		loaders = {
			accountStatus: createBatchLoader(
				async (ids) => {
					const users = await client.labrinth.users_v3.getMultiple(ids)
					const lookup = new Map(
						users.flatMap((user) => [
							[user.id, user],
							[user.username.toLowerCase(), user],
						]),
					)
					return new Map(
						ids.flatMap((id) => {
							const user = lookup.get(id) ?? lookup.get(id.toLowerCase())
							return user ? [[id, user] as const] : []
						}),
					)
				},
				(id) => {
					throw new Error(`User ${id} not found`)
				},
			),
			flaggedProjects: createBatchLoader(
				async (ids) =>
					new Map(
						Object.entries(await client.labrinth.tech_review_internal.getUsersFlaggedProjects(ids)),
					),
				() => [],
			),
		}
		batchLoaders.set(client, loaders)
	}
	return loaders
}

export const creatorProjectStatsQueryOptions = {
	/** Full account, including admin-only fields such as email. */
	memberAccount: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['user', id, 'moderation-account'] as const,
		queryFn: () => client.labrinth.users_v3.get(id),
		staleTime: 60_000,
	}),
	/** Account with moderation notes, lock and restriction, fetched in bulk with other users. */
	memberAccountStatus: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['user', id, 'moderation-account-status'] as const,
		queryFn: () => getBatchLoaders(client).accountStatus(id),
		staleTime: 60_000,
	}),
	memberBlacklist: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['shared-instance-blacklist', 'v1', id] as const,
		queryFn: () => client.sharedinstances.users_v1.getBlacklistStatus(id),
		staleTime: 60_000,
	}),
	organizationProjects: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['organization', id, 'projects'] as const,
		queryFn: () => client.labrinth.organizations_v3.getProjects(id),
		staleTime: 60_000,
	}),
	organizationFlaggedProjects: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['tech-reviews', 'flagged-projects', 'organization', id] as const,
		queryFn: () => client.labrinth.tech_review_internal.getOrganizationFlaggedProjects(id),
		staleTime: 60_000,
	}),
	memberFlaggedProjects: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['tech-reviews', 'flagged-projects', 'user', id] as const,
		queryFn: () => getBatchLoaders(client).flaggedProjects(id),
		staleTime: 60_000,
	}),
	memberProjects: (id: string, client: AbstractModrinthClient) => ({
		queryKey: ['user', id, 'projects', 'v3'] as const,
		queryFn: () => client.labrinth.users_v3.getProjects(id),
		staleTime: 60_000,
	}),
}

export function useCreatorProjectStats(
	userIds: Ref<string[]>,
	organizationId: Ref<string>,
	enabled: Ref<boolean> = computed(() => true),
	active: Ref<boolean> = enabled,
) {
	const client = injectModrinthClient()
	const { formatMessage } = useVIntl()
	const memberIds = computed(() => (enabled.value ? [...new Set(userIds.value)].toSorted() : []))
	const fetchEnabled = computed(() => enabled.value && active.value)
	const organizationProjects = useQuery(
		computed(() => ({
			...creatorProjectStatsQueryOptions.organizationProjects(organizationId.value, client),
			enabled: fetchEnabled.value && !!organizationId.value,
		})),
	)
	const organizationFlaggedProjects = useQuery(
		computed(() => ({
			...creatorProjectStatsQueryOptions.organizationFlaggedProjects(organizationId.value, client),
			enabled: fetchEnabled.value && !!organizationId.value,
		})),
	)
	const organizationStats = computed(() => [
		...Object.entries(
			Object.groupBy(organizationProjects.data.value ?? [], (project) => project.status),
		).map(([status, projects]) => ({ status, count: projects?.length ?? 0 })),
		{
			status: 'tech_review_failed',
			count: organizationFlaggedProjects.data.value?.length ?? 0,
		},
	])
	const memberFlaggedProjects = useQueries({
		queries: computed(() =>
			memberIds.value.map((id) => ({
				...creatorProjectStatsQueryOptions.memberFlaggedProjects(id, client),
				enabled: fetchEnabled.value,
			})),
		),
	})
	const memberProjects = useQueries({
		queries: computed(() =>
			memberIds.value.map((userId) => ({
				...creatorProjectStatsQueryOptions.memberProjects(userId, client),
				enabled: fetchEnabled.value,
			})),
		),
	})
	const memberAccounts = useQueries({
		queries: computed(() =>
			memberIds.value.map((id) => ({
				...creatorProjectStatsQueryOptions.memberAccountStatus(id, client),
				enabled: fetchEnabled.value,
			})),
		),
	})
	const memberBlacklists = useQueries({
		queries: computed(() =>
			memberIds.value.map((id) => ({
				...creatorProjectStatsQueryOptions.memberBlacklist(id, client),
				enabled: fetchEnabled.value,
			})),
		),
	})
	const memberStats = computed(() =>
		Object.fromEntries(
			memberIds.value.map((userId, index) => {
				const projects = memberProjects.value[index]?.data
				const account = memberAccounts.value[index]?.data
				const restriction = account?.restriction
				return [
					userId,
					[
						...Object.entries(Object.groupBy(projects ?? [], (project) => project.status)).map(
							([status, projects]) => ({
								status,
								count: projects?.length ?? 0,
							}),
						),
						{
							status: 'tech_review_failed',
							count: memberFlaggedProjects.value[index]?.data?.length ?? 0,
						},
						{
							status: 'shared_instances_banned',
							count: memberBlacklists.value[index]?.data?.blacklisted ? 1 : 0,
						},
						{
							status: 'account_locked',
							count: account?.lock ? 1 : 0,
							details: account?.lock?.reason,
						},
						{
							status: 'account_restricted',
							count: restriction?.removed_perms ? 1 : 0,
							details: restriction
								? [
										...getRemovedScopes(restriction.removed_perms).map((scope) =>
											formatMessage(scope.label),
										),
										restriction.reason,
										restriction.private_reason,
									].filter((detail): detail is string => !!detail)
								: undefined,
						},
					],
				]
			}),
		),
	)
	return {
		memberStats,
		organizationStats,
		membersLoading: computed(
			() =>
				memberFlaggedProjects.value.some((query) => query.isLoading) ||
				memberProjects.value.some((query) => query.isLoading),
		),
		membersError: computed(
			() =>
				memberFlaggedProjects.value.some((query) => query.isError) ||
				memberProjects.value.some((query) => query.isError),
		),
		organizationLoading: computed(
			() => organizationProjects.isLoading.value || organizationFlaggedProjects.isLoading.value,
		),
		organizationError: computed(
			() => organizationProjects.isError.value || organizationFlaggedProjects.isError.value,
		),
	}
}

/**
 * Prefetches the bulk-loadable creator stats (account status and flagged projects)
 * for every user on a table page, so its rows share one request of each kind.
 */
export function usePrefetchCreatorStats(userIds: Ref<string[]>) {
	const auth = useAuthState()
	const client = injectModrinthClient()
	const queryClient = useQueryClient()
	watch(
		() => (isStaff(auth.value.user) ? [...new Set(userIds.value)] : []),
		(ids) => {
			for (const id of ids) {
				void queryClient.prefetchQuery(
					creatorProjectStatsQueryOptions.memberAccountStatus(id, client),
				)
				void queryClient.prefetchQuery(
					creatorProjectStatsQueryOptions.memberFlaggedProjects(id, client),
				)
			}
		},
		{ immediate: true },
	)
}
