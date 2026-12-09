import { CopyIcon, DownloadIcon } from '@modrinth/assets'
import { type ButtonMenuOption, injectNotificationManager } from '@modrinth/ui'

export function useRunDataOptions() {
	const { addNotification } = injectNotificationManager()

	function runDataOption(
		filename: string,
		getJson: () => string | Promise<string | Blob>,
	): ButtonMenuOption {
		return {
			id: 'copy-run-json',
			label: 'Copy run data',
			icon: CopyIcon,
			action: copyAction(getJson, 'Run data copied', 'Could not copy run data'),
			trailingAction: {
				label: 'Download run data as JSON',
				icon: DownloadIcon,
				action: async (event) => {
					const document = (event.currentTarget as HTMLElement).ownerDocument
					const view = document.defaultView
					if (!view) return

					try {
						const json = await getJson()
						const blob =
							typeof json === 'string' ? new Blob([json], { type: 'application/json' }) : json
						const url = view.URL.createObjectURL(blob)
						const link = document.createElement('a')
						link.href = url
						link.download = filename
						link.click()
						view.setTimeout(() => view.URL.revokeObjectURL(url), 1000)
					} catch (error) {
						console.error('Could not download run data', error)
						addNotification({ title: 'Could not download run data', type: 'error' })
					}
				},
			},
		}
	}

	function runProjectIdsOption(
		getProjectIds: () => string | Promise<string>,
		disabled = false,
	): ButtonMenuOption {
		return {
			id: 'copy-run-project-ids',
			label: 'Copy run project IDs',
			icon: CopyIcon,
			disabled,
			action: copyAction(getProjectIds, 'Run project IDs copied', 'Could not copy run project IDs'),
		}
	}

	function copyAction(
		getText: () => string | Promise<string | Blob>,
		success: string,
		failure: string,
	) {
		return async (event: MouseEvent) => {
			const view = (event.currentTarget as HTMLElement).ownerDocument.defaultView
			const clipboard = view?.navigator.clipboard
			try {
				if (!view || !clipboard) throw new Error('Clipboard unavailable')
				const value = getText()
				if (typeof value !== 'string' && view.ClipboardItem && clipboard.write) {
					const text = value.then((data) =>
						typeof data === 'string'
							? new Blob([data], { type: 'text/plain' })
							: data.slice(0, data.size, 'text/plain'),
					)
					await Promise.all([
						text,
						clipboard.write([new view.ClipboardItem({ 'text/plain': text })]),
					])
				} else {
					const text = await value
					await clipboard.writeText(typeof text === 'string' ? text : await text.text())
				}
				addNotification({ title: success, type: 'success' })
			} catch {
				addNotification({ title: failure, type: 'error' })
			}
		}
	}

	return { runDataOption, runProjectIdsOption }
}
