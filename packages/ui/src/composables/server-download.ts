import type { Archon } from '@modrinth/api-client'

import { injectModrinthClient } from '../providers/api-client'
import { injectFileDownload } from '../providers/file-download'
import { injectModrinthServerContext } from '../providers/server-context'
import { injectNotificationManager } from '../providers/web-notifications'
import { defineMessages, useVIntl } from './i18n'

const messages = defineMessages({
	downloadUnavailableTitle: {
		id: 'servers.download.unavailable.title',
		defaultMessage: 'Download unavailable',
	},
	downloadUnavailableDescription: {
		id: 'servers.download.unavailable.description',
		defaultMessage: "This world's files cannot currently be downloaded.",
	},
	downloadFailedTitle: {
		id: 'servers.download.failed.title',
		defaultMessage: 'Download failed',
	},
	downloadFailedDescription: {
		id: 'servers.download.failed.description',
		defaultMessage: "An error occurred while trying to download the world's files.",
	},
})

export function hasAvailableWorldDownload(
	serverId: string,
	serverFullList: Archon.Servers.v1.ServerFull[] | null | undefined,
): boolean {
	const world = serverFullList?.find((server) => server.id === serverId)?.worlds[0]
	return !!world && world.download_method.method_type !== 'unavailable'
}

export function useServerWorldDownload() {
	const client = injectModrinthClient()
	const fileDownload = injectFileDownload(null)
	const serverContext = injectModrinthServerContext(null)
	const { addNotification } = injectNotificationManager()
	const { formatMessage } = useVIntl()

	function showUnavailableNotification() {
		addNotification({
			title: formatMessage(messages.downloadUnavailableTitle),
			text: formatMessage(messages.downloadUnavailableDescription),
			type: 'error',
		})
	}

	function showDownloadFailedNotification() {
		addNotification({
			title: formatMessage(messages.downloadFailedTitle),
			text: formatMessage(messages.downloadFailedDescription),
			type: 'error',
		})
	}

	async function downloadWorldFiles(nodeUrlHost: string, worldId: string) {
		try {
			if (fileDownload) {
				await fileDownload.download({
					type: 'server-world',
					serverId: serverContext?.serverId,
					serverName: serverContext?.server.value.name,
					nodeUrlHost,
					worldId,
					filename: `${worldId}.zip`,
				})
			} else {
				const { token } = await client.kyros.files_v1.authorizeFullWorldDownload(
					nodeUrlHost,
					worldId,
				)
				const downloadUrl = client.kyros.files_v1.getFullWorldDownloadUrl(
					nodeUrlHost,
					worldId,
					token,
				)
				window.location.assign(downloadUrl)
			}
		} catch {
			showDownloadFailedNotification()
		}
	}

	async function downloadWorldBackup(
		nodeUrlHost: string,
		serverId: string,
		worldId: string,
		backupId: string,
	) {
		try {
			if (fileDownload) {
				await fileDownload.download({
					type: 'server-backup',
					serverId,
					serverName: serverContext?.server.value.name,
					nodeUrlHost,
					worldId,
					backupId,
					filename: `${worldId}.zip`,
				})
			} else {
				const { token } = await client.kyros.backups_v1.authorizeDownload(
					nodeUrlHost,
					worldId,
					backupId,
				)
				window.location.assign(
					client.kyros.backups_v1.getDownloadUrl(nodeUrlHost, worldId, backupId, token),
				)
			}
		} catch {
			showDownloadFailedNotification()
		}
	}

	function getWorldDownload(
		serverId: string,
		serverFullList: Archon.Servers.v1.ServerFull[] | null | undefined,
	): (() => Promise<void>) | null {
		const serverFull = serverFullList?.find((candidate) => candidate.id === serverId)
		const world = serverFull?.worlds[0]
		if (!serverFull || !world || world.download_method.method_type === 'unavailable') return null

		return async () => {
			try {
				const downloadMethod = await client.archon.servers_v1.selectWorldDownload(
					serverId,
					world.id,
				)

				if (
					downloadMethod.method_type === 'unavailable' ||
					serverFull.location.status !== 'assigned'
				) {
					showUnavailableNotification()
					return
				}

				const nodeUrlHost = serverFull.location.location_metadata.url_host
				if (downloadMethod.method_type === 'backup') {
					await downloadWorldBackup(nodeUrlHost, serverId, world.id, downloadMethod.backup_id)
				} else {
					await downloadWorldFiles(nodeUrlHost, world.id)
				}
			} catch {
				showDownloadFailedNotification()
			}
		}
	}

	return { getWorldDownload, downloadWorldFiles }
}
