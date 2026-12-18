const MODRINTH_ORIGIN = 'https://modrinth.com'

/**
 * @typedef {'custom' | 'fallback' | 'hidden'} AdsConsentPopupMode
 *
 * @typedef {(command: string, args?: Record<string, unknown>) => Promise<unknown>} TauriInvoke
 */

/** @returns {TauriInvoke | undefined} */
function getTauriInvoke() {
	const invoke = window.__TAURI__?.core?.invoke ?? window.__TAURI_INTERNALS__?.invoke
	return typeof invoke === 'function' ? invoke : undefined
}

/** @returns {void} */
function notifyAdClick() {
	window.top?.postMessage({ modrinthAdClick: true }, MODRINTH_ORIGIN)
}

/**
 * @param {string | URL} url
 * @returns {void}
 */
function openExternalUrl(url) {
	window.top?.postMessage({ modrinthOpenUrl: String(url) }, MODRINTH_ORIGIN)
}

/**
 * @param {AdsConsentPopupMode} mode
 * @returns {Promise<void>}
 */
async function invokeAdsConsentPopupMode(mode) {
	const invoke = getTauriInvoke()
	if (!invoke) return

	try {
		if (mode === 'hidden') {
			await invoke('plugin:ads|finish_ads_consent_flow', { dpr: window.devicePixelRatio })
			return
		}

		await invoke('plugin:ads|show_ads_consent_ui', {
			notificationEnabled: mode === 'custom',
		})
	} catch {}
}

/**
 * Tells the app whether an ad is currently filling the slot entirely, so the sidebar can hide the Modrinth Hosting
 * placeholder ad that sits behind this transparent webview.
 *
 * @param {boolean} filled
 * @returns {Promise<void>}
 */
async function reportAdsFilled(filled) {
	const invoke = getTauriInvoke()
	if (!invoke) return

	try {
		await invoke('plugin:ads|set_ads_filled', { filled })
	} catch {}
}

/**
 * Asks the app to open its in-app Hosting page, standing in for a click on the placeholder ad that
 * this webview covers.
 *
 * @returns {Promise<void>}
 */
async function openAdsPlaceholder() {
	const invoke = getTauriInvoke()
	if (!invoke) return

	try {
		await invoke('plugin:ads|open_ads_placeholder')
	} catch {}
}

/** @returns {Promise<void>} */
async function expandAdsConsentWebview() {
	const invoke = getTauriInvoke()
	if (!invoke) throw new Error('Tauri invoke is unavailable in the ads webview')

	await invoke('plugin:ads|expand_ads_consent_webview')
}
