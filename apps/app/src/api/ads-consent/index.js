const controller = new AdsConsentController()
const CONSENT_LISTENER_RETRY_INTERVAL = 250
const CONSENT_LISTENER_MAX_ATTEMPTS = 60

let tcfListenerInstalled = false
let gppListenerInstalled = false
let consentListenerInstallAttempts = 0
/** @type {ReturnType<typeof setTimeout> | null} */
let consentListenerRetry = null
/** Last ad fill state (if an ad is filling the whole ad slot) reported to the app; null until the first report so the initial state is always sent. */
let adsFilled = null

const VIDEO_AD_SELECTOR = 'aditude-video-ad'
const DISPLAY_AD_SELECTOR = ".tudeserve-wrap, iframe[id*='google_ads_iframe_']"
/**
 * Aditude renders its video player inside a shadow root, which the page-wide observer in the
 * DOMContentLoaded handler can't see into, so each player's shadow root is observed separately.
 */
const videoAdObserver = new MutationObserver(() => syncAdsFilled())
/** @type {WeakSet<ShadowRoot>} */
const observedVideoAdRoots = new WeakSet()

function isTopFrame() {
	return window.top === window
}

function installConsentListeners() {
	if (!tcfListenerInstalled && typeof window.__tcfapi === 'function') {
		try {
			window.__tcfapi('addEventListener', 2, (tcData, success) =>
				controller.handleTcfConsentEvent(tcData, success),
			)
			tcfListenerInstalled = true
		} catch {}
	}

	if (!gppListenerInstalled && typeof window.__gpp === 'function') {
		try {
			window.__gpp('addEventListener', (gppData, success) =>
				controller.handleGppConsentEvent(gppData, success),
			)
			gppListenerInstalled = true
		} catch {}
	}

	if (
		(tcfListenerInstalled && gppListenerInstalled) ||
		consentListenerInstallAttempts >= CONSENT_LISTENER_MAX_ATTEMPTS ||
		consentListenerRetry
	) {
		return
	}

	consentListenerInstallAttempts += 1
	consentListenerRetry = setTimeout(() => {
		consentListenerRetry = null
		installConsentListeners()
	}, CONSENT_LISTENER_RETRY_INTERVAL)
}

/**
 * Aditude inserts its video player before it has a video to play, and leaves it in the rail after
 * the video ends or fails, with the player's container hidden. Only a visible container means an
 * ad is actually on screen.
 *
 * @param {Element} videoAd
 * @returns {boolean}
 */
function isVideoAdShowing(videoAd) {
	const container = videoAd.shadowRoot?.querySelector('.tude-video-container')
	return !!container && getComputedStyle(container).visibility === 'visible'
}

/**
 * Re-checks the fill state whenever the player's shadow DOM changes. `transitionend` is also
 * listened for because a fade-out can flip the container's visibility without any DOM mutation.
 *
 * @param {Element} videoAd
 * @returns {void}
 */
function watchVideoAd(videoAd) {
	const shadowRoot = videoAd.shadowRoot
	if (!shadowRoot || observedVideoAdRoots.has(shadowRoot)) return

	observedVideoAdRoots.add(shadowRoot)
	videoAdObserver.observe(shadowRoot, { attributes: true, childList: true, subtree: true })
	shadowRoot.addEventListener('transitionend', () => syncAdsFilled())
}

/**
 * Checks whether an ad is visibly filling `#modrinth-rail-1` and reports changes to the app. A video
 * ad only counts while its player is visible, since Aditude leaves an empty, hidden player in the
 * rail when the video hasn't started or has stopped. Only invokes the app when the state flips.
 */
function syncAdsFilled() {
	const rail = document.getElementById('modrinth-rail-1')
	const videoAds = rail ? [...rail.querySelectorAll(VIDEO_AD_SELECTOR)] : []
	videoAds.forEach(watchVideoAd)

	const filled = !!rail?.querySelector(DISPLAY_AD_SELECTOR) || videoAds.some(isVideoAdShowing)
	rail?.classList.toggle('modrinth-ad-filled', filled)
	if (filled === adsFilled) return

	adsFilled = filled
	void reportAdsFilled(filled)
}

/**
 * The webview sits on top of the app's Modrinth Hosting placeholder, so clicks meant for the
 * placeholder land here instead. A click counts as one when no ad is filling the slot and the
 * consent UI, which shares this webview, isn't what was clicked.
 *
 * @param {Element | null} target
 * @returns {boolean}
 */
function isPlaceholderClick(target) {
	if (!isTopFrame() || adsFilled === true) return false

	const rootClasses = document.documentElement.classList
	if (
		rootClasses.contains('modrinth-ads-consent-overlay') ||
		rootClasses.contains('modrinth-ads-consent-preferences')
	) {
		return false
	}

	return !target?.closest('[id^="qc-cmp2"]')
}

function initializeTopFrame() {
	if (!isTopFrame()) return

	installConsentStyles()
	installConsentListeners()
	controller.syncConsentPopup()
}

document.addEventListener(
	'click',
	(event) => {
		notifyAdClick()

		const target = event.target instanceof Element ? event.target : null
		if (target?.closest('.qc-cmp2-close-icon')) {
			setTimeout(() => controller.handleTcfClose())
		}

		if (target?.closest('#qc-cmp2-usp .qc-usp-ui-form-content button[mode="primary"]')) {
			controller.beginConsentSubmission()
		}

		const link = target?.closest('a')
		if (link?.href) {
			event.preventDefault()
			openExternalUrl(link.href)
			return
		}

		if (isPlaceholderClick(target)) void openAdsPlaceholder()
	},
	true,
)

window.addEventListener('message', handleAdsDebugFrameRequest)

window.open = (url) => {
	if (url) openExternalUrl(url)
	return null
}

window.modrinthPrivacy ??= {}
window.modrinthPrivacy.adsConsentAction = (action) => void controller.performAction(action)
window.modrinthPrivacy.adsReopenConsentPreferences = () => controller.reopenPreferences()
window.modrinthPrivacy.adsReportDebugState = () => void reportAdsDebugState()

document.addEventListener('DOMContentLoaded', () => {
	muteMediaElements()
	muteAudioContext()
	initializeTopFrame()

	const observer = new MutationObserver(() => {
		muteMediaElements()
		if (!isTopFrame()) return

		controller.syncConsentPopup()
		syncAdsFilled()
	})
	observer.observe(document.body, { childList: true, subtree: true })
})

initializeTopFrame()
