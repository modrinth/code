import { type AbstractWebNotificationManager, defineMessages, useVIntl } from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { onMounted, onScopeDispose } from 'vue'

import type { InstancePayload } from '@/generated/app-events/InstancePayload'
import { installJobInstanceId, isInstallJobFinished } from '@/helpers/install'
import { syncedPackKeys } from '@/helpers/synced-packs'
import { instanceKeys, instanceListQueryOptions } from '@/pages/instance/query-options'
import { restoreTrashedInstances } from '@/platform/app-lib/instances/commands'
import type { AppEvents } from '@/providers/app-events'

import { useAppEvent } from './use-app-event'

const INSTANCE_METADATA_EVENTS = new Set<InstancePayload['event']>([
	'created',
	'synced',
	'edited',
	'removed',
])

const messages = defineMessages({
	restoreFailedTitle: {
		id: 'app.instance.trash.restore-failed.title',
		defaultMessage: 'Couldn’t restore {folder}',
	},
	restoreFailed: {
		id: 'app.instance.trash.restore-failed.description',
		defaultMessage:
			'Check that Modrinth can read the restored folder, then reopen the app to retry.',
	},
})

export function useInstanceMetadataRefresh(
	events: AppEvents,
	addNotification: AbstractWebNotificationManager['addNotification'],
) {
	const queryClient = useQueryClient()
	const { formatMessage } = useVIntl()
	let refreshQueued = false
	let packsRefreshQueued = false
	let restoreCheckQueued = false
	let refreshPromise: Promise<void> | undefined
	let reportedRestoreFailures = new Set<string>()

	async function checkRestoredInstances() {
		try {
			const failedFolders = new Set(await restoreTrashedInstances())
			for (const folder of failedFolders) {
				if (reportedRestoreFailures.has(folder)) continue
				addNotification({
					id: `restore-trashed-instance:${folder}`,
					title: formatMessage(messages.restoreFailedTitle, { folder }),
					text: formatMessage(messages.restoreFailed),
					type: 'warning',
				})
			}
			reportedRestoreFailures = failedFolders
		} catch (error) {
			console.error('Failed to check for restored instances:', error)
		}
	}

	function queueRefresh() {
		refreshQueued = true
		if (!refreshPromise) {
			refreshPromise = Promise.resolve().then(async () => {
				try {
					do {
						refreshQueued = false
						const refreshPacks = packsRefreshQueued
						packsRefreshQueued = false
						if (restoreCheckQueued) {
							restoreCheckQueued = false
							await checkRestoredInstances()
						}
						const joinedExistingRequest =
							queryClient.isFetching({ queryKey: instanceKeys.list(), exact: true }) > 0
						const instances = await queryClient.fetchQuery({
							...instanceListQueryOptions(),
							staleTime: 0,
						})

						for (const instance of instances) {
							queryClient.setQueryData(instanceKeys.detail(instance.id), instance)
						}
						if (refreshPacks) {
							await queryClient.invalidateQueries({ queryKey: syncedPackKeys.all })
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

	function refreshAfterRestoreCheck() {
		restoreCheckQueued = true
		void queueRefresh().catch((error) => console.error('Failed to refresh instances:', error))
	}

	onMounted(refreshAfterRestoreCheck)
	const unlisten = getCurrentWindow()
		.onFocusChanged(({ payload: focused }) => {
			if (focused) refreshAfterRestoreCheck()
		})
		.catch((error) => console.error('Failed to listen for window focus:', error))
	onScopeDispose(() => {
		void unlisten.then((stop) => stop?.())
	})

	useAppEvent(
		'instance',
		(event) => {
			if (event.event === 'synced') {
				packsRefreshQueued = true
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
