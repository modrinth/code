import {
	type ContentGroup,
	type ContentGroupsManager,
	type ContentType,
	injectNotificationManager,
	useContentGroupMutations,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, type MaybeRefOrGetter, toValue } from 'vue'

import { toError } from '@/helpers/errors'
import {
	createContentGroup,
	deleteContentGroup,
	renameContentGroup,
	setContentGroupMemberships,
	setContentGroupOrder,
} from '@/platform/app-lib/content-groups/commands'
import {
	type InstanceContentGroup,
	MAX_CONTENT_GROUP_NAME_LENGTH,
} from '@/platform/app-lib/content-groups/types'

import { contentGroupKeys, contentGroupListQueryOptions, contentGroupMutationKey } from './queries'

const UNGROUPABLE_TYPES = new Set<ContentType>(['resourcepack'])

function toContentGroup(group: InstanceContentGroup): ContentGroup {
	return {
		id: group.id,
		type: group.content_type as ContentType,
		name: group.name,
		itemKeys: group.item_keys,
	}
}

function withoutItemKeys(
	groups: InstanceContentGroup[],
	contentType: string,
	itemKeys: Set<string>,
) {
	return groups.map((group) =>
		group.content_type === contentType
			? { ...group, item_keys: group.item_keys.filter((key) => !itemKeys.has(key)) }
			: group,
	)
}

export function useInstanceContentGroups(
	instanceId: MaybeRefOrGetter<string>,
): ContentGroupsManager {
	const { handleError } = injectNotificationManager()
	const query = useQuery(computed(() => contentGroupListQueryOptions(toValue(instanceId))))

	const mutations = useContentGroupMutations<InstanceContentGroup>({
		queryKey: () => contentGroupKeys.list(toValue(instanceId)),
		mutationKey: contentGroupMutationKey,
		networkMode: 'always',
		onError: (error) => handleError(toError(error)),
		toContentGroup,
		api: {
			create: (type, name, itemKeys) =>
				createContentGroup(toValue(instanceId), type, name, itemKeys),
			rename: renameContentGroup,
			remove: deleteContentGroup,
			reorder: (type, groupIds) => setContentGroupOrder(toValue(instanceId), type, groupIds),
			move: (type, itemKeys, groupId) =>
				setContentGroupMemberships(toValue(instanceId), type, itemKeys, groupId),
		},
		onCreated: (cache, group) => {
			const keys = new Set(group.item_keys)
			cache.update((groups) => [
				group,
				...withoutItemKeys(
					groups.filter((existing) => existing.id !== group.id),
					group.content_type,
					keys,
				),
			])
		},
		optimisticMove: async (cache, type, itemKeys, groupId) => {
			const rollback = await cache.snapshot()
			const keys = new Set(itemKeys)
			cache.update((groups) =>
				withoutItemKeys(groups, type, keys).map((group) =>
					group.id === groupId ? { ...group, item_keys: [...group.item_keys, ...keys] } : group,
				),
			)
			return rollback
		},
	})

	return {
		groups: computed(() => (query.data.value ?? []).map(toContentGroup)),
		supportsType: (type) => !UNGROUPABLE_TYPES.has(type),
		maxNameLength: MAX_CONTENT_GROUP_NAME_LENGTH,
		...mutations,
	}
}
