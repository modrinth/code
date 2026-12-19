import { useQueryClient } from '@tanstack/vue-query'

import { instanceKeys, instanceListQueryOptions } from '@/features/instances/queries'
import type { InstancePayload } from '@/generated/app-events/InstancePayload'
import { installJobInstanceId, isInstallJobFinished } from '@/helpers/install'
import { invalidateInstanceContent } from '@/features/instances/queries'
import { syncedPackKeys } from '@/helpers/synced-packs'
import type { AppEvents } from '@/providers/app-events'

import { useAppEvent } from './use-app-event'

const INSTANCE_METADATA_EVENTS = new Set<InstancePayload['event']>(['created', 'edited', 'removed'])

export function useInstanceMetadataRefresh(events: AppEvents) {
	const queryClient = useQueryClient()
	let refreshQueued = false
	let refreshPromise: Promise<void> | undefined

	function queueRefresh() {
		refreshQueued = true
		if (!refreshPromise) {
			refreshPromise = Promise.resolve().then(async () => {
				try {
					do {
						refreshQueued = false
						const joinedExistingRequest =
							queryClient.isFetching({ queryKey: instanceKeys.list(), exact: true }) > 0
						const instances = await queryClient.fetchQuery({
							...instanceListQueryOptions(),
							staleTime: 0,
						})

						for (const instance of instances) {
							queryClient.setQueryData(instanceKeys.detail(instance.id), instance)
						}

						if (joinedExistingRequest) {
							refreshQueued = true
						}
					} while (refreshQueued)
				} finally {
					refreshPromise = undefined
				}
			})
		}

		return refreshPromise
	}

	useAppEvent(
		'instance',
		(event) => {
			if (event.event === 'synced' || event.event === 'content_install_finished') {
				return Promise.all([
					invalidateInstanceContent(queryClient, event.instance_id),
					queryClient.invalidateQueries({ queryKey: syncedPackKeys.all }),
				]).then(() => undefined)
			}
			if (INSTANCE_METADATA_EVENTS.has(event.event)) return queueRefresh()
		},
		events,
	)
	useAppEvent(
		'install_job',
		async (job) => {
			if (job.kind !== 'bulk_update_content' || !isInstallJobFinished(job.status)) return
			const instanceId = installJobInstanceId(job)
			if (!instanceId) return
			await queueRefresh()
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: instanceKeys.content(instanceId) }),
				queryClient.invalidateQueries({ queryKey: instanceKeys.contentUpdateCheck(instanceId) }),
				queryClient.invalidateQueries({ queryKey: instanceKeys.linkedContent(instanceId) }),
				queryClient.invalidateQueries({ queryKey: syncedPackKeys.all }),
			])
		},
		events,
	)
	useAppEvent('instance_groups_changed', queueRefresh, events)
}
