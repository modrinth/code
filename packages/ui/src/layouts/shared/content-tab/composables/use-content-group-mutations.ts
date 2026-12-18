import { type NetworkMode, type QueryKey, useMutation, useQueryClient } from '@tanstack/vue-query'

import type { ContentGroup, ContentGroupsManager } from '../providers/content-manager'
import type { ContentType } from '../types'
import { reorderContentGroups } from '../utils/content-groups'

export interface ContentGroupRecord {
	id: string
	name: string
	content_type: string
}

export type ContentGroupRollback = () => void

export interface ContentGroupCache<G extends ContentGroupRecord> {
	snapshot: () => Promise<ContentGroupRollback>
	update: (update: (groups: G[]) => G[]) => void
}

export interface ContentGroupMutationsOptions<G extends ContentGroupRecord> {
	queryKey: () => QueryKey
	relatedQueryKeys?: () => QueryKey[]
	mutationKey: QueryKey
	networkMode?: NetworkMode
	onError: (error: unknown) => void
	toContentGroup: (group: G, itemKeys: string[]) => ContentGroup
	api: {
		create: (type: ContentType, name: string, itemKeys: string[]) => Promise<G>
		rename: (groupId: string, name: string) => Promise<unknown>
		remove: (groupId: string) => Promise<unknown>
		reorder: (type: ContentType, groupIds: string[]) => Promise<unknown>
		move: (type: ContentType, itemKeys: string[], groupId: string | null) => Promise<unknown>
	}
	onCreated: (cache: ContentGroupCache<G>, group: G, itemKeys: string[]) => void | Promise<void>
	optimisticMove: (
		cache: ContentGroupCache<G>,
		type: ContentType,
		itemKeys: string[],
		groupId: string | null,
	) => Promise<ContentGroupRollback>
	optimisticRemove?: (groupId: string) => Promise<ContentGroupRollback>
}

type ContentGroupMutations = Pick<
	ContentGroupsManager,
	'create' | 'rename' | 'remove' | 'reorder' | 'move'
>

export function useContentGroupMutations<G extends ContentGroupRecord>(
	options: ContentGroupMutationsOptions<G>,
): ContentGroupMutations {
	const queryClient = useQueryClient()
	const { mutationKey, networkMode, api } = options

	const cache: ContentGroupCache<G> = {
		async snapshot() {
			const key = options.queryKey()
			await queryClient.cancelQueries({ queryKey: key })
			const previous = queryClient.getQueryData<G[]>(key)
			return () => queryClient.setQueryData(key, previous)
		},
		update(update) {
			queryClient.setQueryData<G[]>(options.queryKey(), (groups) => update(groups ?? []))
		},
	}

	function fail(error: unknown, rollbacks: ContentGroupRollback[] = []) {
		for (const rollback of rollbacks) rollback()
		options.onError(error)
	}

	async function settle() {
		if (queryClient.isMutating({ mutationKey }) > 1) return
		await Promise.all(
			[options.queryKey(), ...(options.relatedQueryKeys?.() ?? [])].map((queryKey) =>
				queryClient.invalidateQueries({ queryKey }),
			),
		)
	}

	const create = useMutation({
		mutationKey,
		networkMode,
		mutationFn: ({
			type,
			name,
			itemKeys,
		}: {
			type: ContentType
			name: string
			itemKeys: string[]
		}) => api.create(type, name, itemKeys),
		onSuccess: (group, { itemKeys }) => options.onCreated(cache, group, itemKeys),
		onError: (error) => fail(error),
		onSettled: settle,
	})

	const rename = useMutation({
		mutationKey,
		networkMode,
		mutationFn: ({ groupId, name }: { groupId: string; name: string }) => api.rename(groupId, name),
		onMutate: async ({ groupId, name }) => {
			const rollback = await cache.snapshot()
			cache.update((groups) =>
				groups.map((group) => (group.id === groupId ? { ...group, name } : group)),
			)
			return [rollback]
		},
		onError: (error, _, rollbacks) => fail(error, rollbacks),
		onSettled: settle,
	})

	const remove = useMutation({
		mutationKey,
		networkMode,
		mutationFn: (groupId: string) => api.remove(groupId),
		onMutate: async (groupId) => {
			const rollbacks = [await cache.snapshot()]
			cache.update((groups) => groups.filter((group) => group.id !== groupId))
			if (options.optimisticRemove) rollbacks.push(await options.optimisticRemove(groupId))
			return rollbacks
		},
		onError: (error, _, rollbacks) => fail(error, rollbacks),
		onSettled: settle,
	})

	const reorder = useMutation({
		mutationKey,
		networkMode,
		mutationFn: ({ type, groupIds }: { type: ContentType; groupIds: string[] }) =>
			api.reorder(type, groupIds),
		onMutate: async ({ type, groupIds }) => {
			const rollback = await cache.snapshot()
			cache.update((groups) => reorderContentGroups(groups, type, groupIds))
			return [rollback]
		},
		onError: (error, _, rollbacks) => fail(error, rollbacks),
		onSettled: settle,
	})

	const move = useMutation({
		mutationKey,
		networkMode,
		mutationFn: ({
			type,
			itemKeys,
			groupId,
		}: {
			type: ContentType
			itemKeys: string[]
			groupId: string | null
		}) => api.move(type, itemKeys, groupId),
		onMutate: async ({ type, itemKeys, groupId }) => [
			await options.optimisticMove(cache, type, itemKeys, groupId),
		],
		onError: (error, _, rollbacks) => fail(error, rollbacks),
		onSettled: settle,
	})

	const succeeded = (promise: Promise<unknown>) =>
		promise.then(
			() => true,
			() => false,
		)

	return {
		create: (type, name, itemKeys) =>
			create.mutateAsync({ type, name, itemKeys }).then(
				(group) => options.toContentGroup(group, itemKeys),
				() => null,
			),
		rename: (groupId, name) => succeeded(rename.mutateAsync({ groupId, name })),
		remove: (groupId) => succeeded(remove.mutateAsync(groupId)),
		reorder: (type, groupIds) => succeeded(reorder.mutateAsync({ type, groupIds })),
		move: (type, itemKeys, groupId) => succeeded(move.mutateAsync({ type, itemKeys, groupId })),
	}
}
