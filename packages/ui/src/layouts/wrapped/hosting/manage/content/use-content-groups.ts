import type { Archon } from '@modrinth/api-client'
import { useQuery } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'

import { serverKeys } from '#ui/composables/server-queries'
import { useContentGroupMutations } from '#ui/layouts/shared/content-tab/composables/use-content-group-mutations'
import type {
	ContentGroup,
	ContentGroupsManager,
} from '#ui/layouts/shared/content-tab/providers/content-manager'
import type { ContentItem, ContentType } from '#ui/layouts/shared/content-tab/types'
import { getContentGroupItemKey } from '#ui/layouts/shared/content-tab/utils/content-groups'
import {
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
} from '#ui/providers'

import type { ContentQueries } from './use-content-queries'

const MAX_CONTENT_GROUP_NAME_LENGTH = 256
const STALE_TIME = 30_000
const UNGROUPABLE_TYPES = new Set<ContentType>(['resourcepack'])

type Group = Archon.Content.v1.WorldContentGroup

export interface ContentGroupsOptions {
	serverId: string
	queries: ContentQueries
	items: Readonly<Ref<ContentItem[]>>
}

export function useContentGroups({
	serverId,
	queries,
	items,
}: ContentGroupsOptions): ContentGroupsManager {
	const client = injectModrinthClient()
	const { worldId } = injectModrinthServerContext()
	const { handleError } = injectNotificationManager()

	const queryKey = computed(() => serverKeys.contentGroups(serverId, worldId.value ?? ''))
	const mutationKey = ['content', 'groups', 'v1', serverId, 'mutation'] as const

	const groupsQuery = useQuery({
		queryKey,
		queryFn: () => client.archon.content_v1.getContentGroups(serverId, worldId.value!),
		enabled: computed(() => worldId.value !== null),
		staleTime: STALE_TIME,
	})

	const addonsByItemKey = computed(() => {
		const map = new Map<string, Archon.Content.v1.Addon>()
		for (const item of items.value) {
			const addon = queries.getAddonForItem(item)
			if (addon) map.set(getContentGroupItemKey(item), addon)
		}
		return map
	})

	const groups = computed<ContentGroup[]>(() => {
		const itemKeysByGroup = new Map<string, string[]>()
		for (const [itemKey, addon] of addonsByItemKey.value) {
			if (!addon.group_id) continue
			const keys = itemKeysByGroup.get(addon.group_id) ?? []
			keys.push(itemKey)
			itemKeysByGroup.set(addon.group_id, keys)
		}
		return (groupsQuery.data.value ?? []).map((group) => ({
			id: group.id,
			type: group.content_type,
			name: group.name,
			itemKeys: itemKeysByGroup.get(group.id) ?? [],
		}))
	})

	function filenamesFor(itemKeys: string[]) {
		return itemKeys
			.map((key) => addonsByItemKey.value.get(key)?.filename)
			.filter((filename): filename is string => !!filename)
	}

	function setAddonGroups(type: ContentType, filenames: string[], groupId: string | null) {
		const targets = new Set(filenames)
		return queries.optimisticallyUpdateAddons((addons) =>
			addons.map((addon) =>
				addon.kind === type && targets.has(addon.filename)
					? { ...addon, group_id: groupId }
					: addon,
			),
		)
	}

	const mutations = useContentGroupMutations<Group>({
		queryKey: () => queryKey.value,
		relatedQueryKeys: () => [queries.queryKey.value],
		mutationKey,
		onError: (error) => handleError(error instanceof Error ? error : new Error(String(error))),
		toContentGroup: (group, itemKeys) => ({
			id: group.id,
			type: group.content_type,
			name: group.name,
			itemKeys: itemKeys.filter((key) => addonsByItemKey.value.has(key)),
		}),
		api: {
			create: (type, name, itemKeys) =>
				client.archon.content_v1.createContentGroup(serverId, worldId.value!, {
					content_type: type,
					name,
					filenames: filenamesFor(itemKeys),
				}),
			rename: (groupId, name) =>
				client.archon.content_v1.renameContentGroup(serverId, worldId.value!, groupId, { name }),
			remove: (groupId) =>
				client.archon.content_v1.deleteContentGroup(serverId, worldId.value!, groupId),
			reorder: (type, groupIds) =>
				client.archon.content_v1.setContentGroupOrder(serverId, worldId.value!, {
					content_type: type,
					group_ids: groupIds,
				}),
			move: (type, itemKeys, groupId) =>
				client.archon.content_v1.setContentGroupMemberships(serverId, worldId.value!, {
					content_type: type,
					filenames: filenamesFor(itemKeys),
					group_id: groupId,
				}),
		},
		onCreated: async (cache, group, itemKeys) => {
			cache.update((current) => [group, ...current.filter((existing) => existing.id !== group.id)])
			await setAddonGroups(group.content_type, filenamesFor(itemKeys), group.id)
		},
		optimisticMove: (_, type, itemKeys, groupId) =>
			setAddonGroups(type, filenamesFor(itemKeys), groupId),
		optimisticRemove: (groupId) =>
			queries.optimisticallyUpdateAddons((addons) =>
				addons.map((addon) => (addon.group_id === groupId ? { ...addon, group_id: null } : addon)),
			),
	})

	return {
		groups,
		supportsType: (type) => !UNGROUPABLE_TYPES.has(type),
		maxNameLength: MAX_CONTENT_GROUP_NAME_LENGTH,
		...mutations,
	}
}
