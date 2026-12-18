import { LinkIcon, XIcon } from '@modrinth/assets'
import {
	type ButtonMenuOption,
	type ContentItem,
	defineMessages,
	injectNotificationManager,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { type Ref, watch } from 'vue'

import type SyncedContentModal from '@/components/ui/instance/SyncedContentModal.vue'
import { instanceKeys } from '@/features/instances/queries'
import { set_synced_option } from '@/helpers/instance'
import { globalSyncedOptionsQueryOptions, syncedOptionsKeys } from '@/helpers/synced-options'
import {
	desync_pack,
	isSyncedPackTypeAvailable,
	remove_synced_pack,
	sync_pack,
	type SyncedPackAction,
	syncedPackKeys,
} from '@/helpers/synced-packs'
import type { GameInstance } from '@/helpers/types'

export function useSyncedPackActions(
	instance: Ref<GameInstance>,
	modal: Ref<InstanceType<typeof SyncedContentModal> | undefined>,
	canMutate: (item: ContentItem) => boolean,
	refresh: () => Promise<unknown>,
) {
	const { formatMessage } = useVIntl()
	const { handleError } = injectNotificationManager()
	const queryClient = useQueryClient()
	const globalOptions = useQuery(globalSyncedOptionsQueryOptions())
	const deleteEverywhere = new Set<string>()
	watch(
		[
			() => globalOptions.data.value?.resource_packs,
			() => globalOptions.data.value?.data_packs,
			() => instance.value.synced_options.resource_packs,
			() => instance.value.synced_options.data_packs,
		],
		() => refresh().catch(handleError),
	)
	const messages = defineMessages({
		sync: { id: 'app.content.sync-pack', defaultMessage: 'Sync' },
		desync: { id: 'app.content.desync-pack', defaultMessage: 'Desync' },
		resourceDisabled: {
			id: 'app.content.sync-resource-packs-disabled',
			defaultMessage: 'Turn on resource pack syncing in app settings first.',
		},
		dataDisabled: {
			id: 'app.content.sync-data-packs-disabled',
			defaultMessage: 'Turn on data pack syncing in app settings first.',
		},
		override: {
			id: 'app.content.sync-packs-override',
			defaultMessage: 'Turn off the pack syncing override in this instance’s settings first.',
		},
	})

	const mutation = useMutation({
		networkMode: 'always',
		mutationFn: (operation: () => Promise<void>) => operation(),
		onError: (error) => handleError(error),
		onSettled: async () => {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: syncedPackKeys.all }),
				queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
			])
			await refresh()
		},
	})

	function sync(item: ContentItem) {
		if (!item.file_path || mutation.isPending.value) return
		const instanceId = instance.value.id
		const projectPath = item.file_path
		mutation.mutate(() => sync_pack(instanceId, projectPath))
	}

	async function desync(item: ContentItem) {
		const packId = item.synced_pack?.id
		if (!packId || mutation.isPending.value) return
		const instanceId = instance.value.id
		const mode = await modal.value?.confirmDesync(item)
		if (!mode) return
		mutation.mutate(() => desync_pack(instanceId, packId, mode))
	}

	function overflowOptions(item: ContentItem): ButtonMenuOption[] {
		if (
			!isSyncedPackTypeAvailable(item.project_type) ||
			!canMutate(item) ||
			(item.source_kind && item.source_kind !== 'local')
		)
			return []
		const option = item.project_type === 'resourcepack' ? 'resource_packs' : 'data_packs'
		const disabledReason = !globalOptions.data.value?.[option]
			? formatMessage(
					option === 'resource_packs' ? messages.resourceDisabled : messages.dataDisabled,
				)
			: !instance.value.synced_options[option]
				? formatMessage(messages.override)
				: undefined
		return [
			{
				id: item.synced_pack ? 'desync-pack' : 'sync-pack',
				label: formatMessage(item.synced_pack ? messages.desync : messages.sync),
				icon: item.synced_pack ? XIcon : LinkIcon,
				disabled: mutation.isPending.value || !!disabledReason,
				tooltip: disabledReason,
				action: () => (item.synced_pack ? desync(item) : sync(item)),
			},
		]
	}

	async function confirmAction(action: SyncedPackAction, items: ContentItem[]) {
		if (!items.some((item) => item.synced_pack)) return true
		const choice = await modal.value?.confirmChange(action, items, true)
		if (!choice) return false
		return choice === 'here' ? enableOverrides(items) : true
	}

	async function enableOverrides(items: ContentItem[]) {
		const instanceId = instance.value.id
		const options = new Set<'resource_packs' | 'data_packs'>(
			items
				.filter((item) => item.synced_pack)
				.map((item) => (item.project_type === 'resourcepack' ? 'resource_packs' : 'data_packs')),
		)
		try {
			for (const option of options) {
				const updated = await set_synced_option(instanceId, option, false)
				queryClient.setQueryData(instanceKeys.detail(instanceId), updated)
			}
		} catch (error) {
			handleError(error)
			return false
		} finally {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
				queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.instanceAll }),
			])
			await refresh()
		}
		return true
	}

	async function confirmDeleteItems(items: ContentItem[]) {
		deleteEverywhere.clear()
		if (!items.some((item) => item.synced_pack)) return undefined
		const choice = await modal.value?.confirmDelete(items, true)
		if (!choice) return false
		if (choice === 'here') return enableOverrides(items)
		if (choice === 'all') {
			for (const item of items) if (item.synced_pack) deleteEverywhere.add(item.synced_pack.id)
		}
		return true
	}

	async function deleteSyncedItem(item: ContentItem) {
		if (!item.synced_pack) return false
		if (deleteEverywhere.has(item.synced_pack.id)) {
			await remove_synced_pack(item.synced_pack.id)
			return true
		}
		return false
	}

	return {
		overflowOptions,
		confirmAction,
		confirmDeleteItems,
		deleteSyncedItem,
		isPending: mutation.isPending,
	}
}
