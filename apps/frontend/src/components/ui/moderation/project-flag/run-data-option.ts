import { CopyIcon, DownloadIcon } from '@modrinth/assets'
import { type ButtonMenuOption, injectNotificationManager } from '@modrinth/ui'

export function useRunDataOption() {
	const { addNotification } = injectNotificationManager()

	return function runDataOption(
		filename: string,
		getJson: () => string | Promise<string>,
	): ButtonMenuOption {
		return {
			id: 'copy-run-json',
			label: 'Copy run data',
			icon: CopyIcon,
			action: async (event) => {
				const view = (event.currentTarget as HTMLElement).ownerDocument.defaultView
				const clipboard = view?.navigator.clipboard
				try {
					if (!view || !clipboard) throw new Error('Clipboard unavailable')
					const json = getJson()
					if (typeof json !== 'string' && view.ClipboardItem && clipboard.write) {
						const text = json.then((data) => new Blob([data], { type: 'text/plain' }))
						await Promise.all([
							text,
							clipboard.write([new view.ClipboardItem({ 'text/plain': text })]),
						])
					} else {
						await clipboard.writeText(typeof json === 'string' ? json : await json)
					}
					addNotification({ title: 'Run data copied', type: 'success' })
				} catch {
					addNotification({ title: 'Could not copy run data', type: 'error' })
				}
			},
			trailingAction: {
				label: 'Download run data as JSON',
				icon: DownloadIcon,
				action: async (event) => {
					const document = (event.currentTarget as HTMLElement).ownerDocument
					const view = document.defaultView
					if (!view) return

					try {
						const blob = new Blob([await getJson()], { type: 'application/json' })
						const url = view.URL.createObjectURL(blob)
						const link = document.createElement('a')
						link.href = url
						link.download = filename
						link.click()
						view.setTimeout(() => view.URL.revokeObjectURL(url), 1000)
					} catch {
						addNotification({ title: 'Could not download run data', type: 'error' })
					}
				},
			},
		}
	}
}
