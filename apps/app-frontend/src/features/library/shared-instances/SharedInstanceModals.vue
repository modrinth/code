<script setup lang="ts">
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import SharedInstanceInstallModal, {
	type SharedInstanceInstallQueueEntry,
} from '@/components/ui/shared-instances/shared-instance-install-modal/index.vue'
import { instanceKeys } from '@/features/instances/queries'
import {
	enableInstallJobSandbox,
	type InstallSandboxChoice,
} from '@/features/sandbox/enable-instance-sandbox'
import { install_shared_instance, wait_for_install_job } from '@/helpers/install'
import { useSharedInstanceErrors } from '@/helpers/shared-instance-errors'
import {
	leaveRemoteSharedInstance,
	unpublishRemoteSharedInstance,
} from '@/platform/app-lib/shared-instances/commands'
import { injectAppEvents } from '@/providers/app-events'

import { sharedInstanceInstallPreviewQueryOptions, sharedInstanceLibraryKeys } from './queries'
import RemoveSharedInstancesModal from './RemoveSharedInstancesModal.vue'
import type {
	SharedInstanceInstallOptions,
	SharedInstanceModalsExposed,
	UninstalledSharedInstance,
} from './types'

const queryClient = useQueryClient()
const appEvents = injectAppEvents()
const { notifySharedInstanceError } = useSharedInstanceErrors()

const installModal = ref<InstanceType<typeof SharedInstanceInstallModal>>()
const removeModal = ref<InstanceType<typeof RemoveSharedInstancesModal>>()
const loadingIds = ref(new Set<string>())
const pendingInstallIds = ref(new Set<string>())

function toggleId(ids: Set<string>, id: string, included: boolean) {
	const nextIds = new Set(ids)
	if (included) {
		nextIds.add(id)
	} else {
		nextIds.delete(id)
	}
	return nextIds
}

function setLoading(sharedInstanceId: string, loading: boolean) {
	loadingIds.value = toggleId(loadingIds.value, sharedInstanceId, loading)
}

function setPendingInstall(sharedInstanceId: string, pending: boolean) {
	pendingInstallIds.value = toggleId(pendingInstallIds.value, sharedInstanceId, pending)
}

function prefetchInstall(instance: UninstalledSharedInstance) {
	void queryClient.prefetchQuery(sharedInstanceInstallPreviewQueryOptions(instance))
}

async function startInstall(
	instance: UninstalledSharedInstance,
	{ sandbox }: InstallSandboxChoice,
	options: SharedInstanceInstallOptions = {},
) {
	const sharedInstanceId = instance.shared_instance_id
	if (loadingIds.value.has(sharedInstanceId)) return
	setLoading(sharedInstanceId, true)
	setPendingInstall(sharedInstanceId, true)
	let jobId: string
	try {
		const job = await install_shared_instance(
			sharedInstanceId,
			instance.name,
			instance.manager_id,
			null,
			null,
			instance.icon_path ?? null,
			instance.icon_path ? (instance.icon_config ?? null) : null,
		)
		jobId = job.job_id
		if (sandbox) await enableInstallJobSandbox(job)
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		options.onInstalled?.()
	} catch (error) {
		setLoading(sharedInstanceId, false)
		notifySharedInstanceError(error)
		return
	} finally {
		setPendingInstall(sharedInstanceId, false)
	}
	void wait_for_install_job(appEvents, jobId)
		.catch(() => {})
		.finally(() => setLoading(sharedInstanceId, false))
}

async function loadInstallEntry(
	instance: UninstalledSharedInstance,
	options: SharedInstanceInstallOptions = {},
): Promise<SharedInstanceInstallQueueEntry | null> {
	const sharedInstanceId = instance.shared_instance_id
	if (loadingIds.value.has(sharedInstanceId)) return null

	setLoading(sharedInstanceId, true)
	try {
		const { preview, manager } = await queryClient.fetchQuery(
			sharedInstanceInstallPreviewQueryOptions(instance),
		)
		return {
			preview: instance.icon_path ? { ...preview, iconUrl: instance.icon_path } : preview,
			install: (choice) => startInstall(instance, choice, options),
			creator: manager
				? { id: manager.id, username: manager.username, avatarUrl: manager.avatar_url ?? null }
				: undefined,
			isOwner: instance.role === 'owner',
		}
	} catch (error) {
		notifySharedInstanceError(error)
		return null
	} finally {
		setLoading(sharedInstanceId, false)
	}
}

async function install(
	instance: UninstalledSharedInstance,
	options: SharedInstanceInstallOptions = {},
) {
	const entry = await loadInstallEntry(instance, options)
	if (!entry) return
	installModal.value?.show(entry.preview, entry.install, entry.creator, options.event, {
		isOwner: entry.isOwner,
	})
}

function installMany(instances: UninstalledSharedInstance[], event?: MouseEvent) {
	instances.forEach(prefetchInstall)
	void installModal.value?.showQueue(
		instances.map((instance) => () => loadInstallEntry(instance)),
		event,
	)
}

const sharedInstanceIdsKey = [...sharedInstanceLibraryKeys.all, 'ids'] as const

const removeMutation = useMutation({
	mutationFn: async (sharedInstances: UninstalledSharedInstance[]) => {
		const results = await Promise.allSettled(
			sharedInstances.map((instance) =>
				instance.role === 'owner'
					? unpublishRemoteSharedInstance(instance.shared_instance_id)
					: leaveRemoteSharedInstance(instance.shared_instance_id),
			),
		)
		const removedIds = new Set<string>()
		for (const [index, result] of results.entries()) {
			if (result.status === 'rejected') notifySharedInstanceError(result.reason)
			else removedIds.add(sharedInstances[index].shared_instance_id)
		}
		return removedIds
	},
	onMutate: async (sharedInstances) => {
		await queryClient.cancelQueries({ queryKey: sharedInstanceIdsKey })
		const previous = queryClient.getQueriesData<string[]>({ queryKey: sharedInstanceIdsKey })
		const removedIds = new Set(sharedInstances.map((instance) => instance.shared_instance_id))
		queryClient.setQueriesData<string[]>({ queryKey: sharedInstanceIdsKey }, (ids) =>
			ids?.filter((sharedInstanceId) => !removedIds.has(sharedInstanceId)),
		)
		return { previous }
	},
	onSuccess: (removedIds, _, context) => {
		for (const [queryKey, data] of context?.previous ?? []) {
			queryClient.setQueryData(
				queryKey,
				data?.filter((sharedInstanceId) => !removedIds.has(sharedInstanceId)),
			)
		}
	},
	onError: (error, _, context) => {
		for (const [queryKey, data] of context?.previous ?? []) {
			queryClient.setQueryData(queryKey, data)
		}
		notifySharedInstanceError(error)
	},
	onSettled: (_, __, sharedInstances) =>
		Promise.all([
			queryClient.invalidateQueries({ queryKey: sharedInstanceIdsKey }),
			sharedInstances.some((instance) => instance.role === 'owner')
				? queryClient.invalidateQueries({ queryKey: [...sharedInstanceLibraryKeys.all, 'limits'] })
				: undefined,
		]),
})
const removing = computed(() => removeMutation.isPending.value)

function requestRemove(sharedInstances: UninstalledSharedInstance[], event?: MouseEvent) {
	if (sharedInstances.length === 0) return
	removeModal.value?.show(
		sharedInstances,
		() => removeMutation.mutateAsync(sharedInstances).catch(() => undefined),
		event,
	)
}

defineExpose<SharedInstanceModalsExposed>({
	get loadingIds() {
		return loadingIds.value
	},
	get pendingInstallIds() {
		return pendingInstallIds.value
	},
	get removing() {
		return removing.value
	},
	install,
	installMany,
	prefetchInstall,
	requestRemove,
})
</script>

<template>
	<SharedInstanceInstallModal ref="installModal" />
	<RemoveSharedInstancesModal ref="removeModal" />
</template>
