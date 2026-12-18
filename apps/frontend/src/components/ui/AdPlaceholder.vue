<template>
	<div class="wrapper relative mb-3 flex w-full justify-center rounded-2xl">
		<AutoLink
			ref="placeholder"
			:to="currentAd.link"
			:aria-label="currentAd.description"
			class="card-surface flex max-h-[var(--ad-slot-height,250px)] min-h-[var(--ad-slot-height,250px)] min-w-[var(--ad-slot-width,300px)] max-w-[var(--ad-slot-width,300px)] flex-col gap-4 overflow-hidden rounded-[inherit] transition-[min-width,max-width,min-height,max-height] duration-200 ease-in-out motion-reduce:transition-none"
		>
			<img
				:src="currentAd.light"
				aria-hidden="true"
				:alt="currentAd.description"
				class="light-image hidden h-full w-full object-cover"
			/>
			<img
				:src="currentAd.dark"
				aria-hidden="true"
				:alt="currentAd.description"
				class="dark-image h-full w-full object-cover"
			/>
		</AutoLink>
		<!-- Aditude renders the real ad into #modrinth-rail-1, layered over the house placeholder above. -->
		<div
			class="ad-slot card-surface absolute top-0 flex items-center justify-center overflow-hidden"
			:class="{
				'min-h-[var(--ad-slot-height,250px)] min-w-[var(--ad-slot-width,300px)]': adFilled,
				'pointer-events-none opacity-0': hasIdleVideoAd,
			}"
		>
			<div :id="AD_DIV_ID" ref="adContainer" />
		</div>
	</div>
</template>
<script setup>
import { AutoLink } from '@modrinth/ui'
import { useDebounceFn, useElementSize } from '@vueuse/core'

useHead({
	script: [
		// {
		//   // Clean.io
		//   src: "https://cadmus.script.ac/d14pdm1b7fi5kh/script.js",
		// },
		{
			// Aditude
			src: 'https://dn0qt3r0xannq.cloudfront.net/modrinth-7JfmkEIXEp/modrinth-longform/prebid-load.js',
			async: true,
		},
		{
			// Optima
			src: 'https://bservr.com/o.js?uid=8118d1fdb2e0d6f32180bd27',
			async: true,
		},
		{
			src: '/inmobi.js',
		},
	],
	link: [
		{
			rel: 'preload',
			as: 'script',
			href: 'https://www.googletagservices.com/tag/js/gpt.js',
		},
	],
})

const AD_PRESETS = {
	'modrinth-hosting': {
		light: 'https://cdn.modrinth.com/hosting-oct-26-light.webp',
		dark: 'https://cdn.modrinth.com/hosting-oct-26-dark.webp',
		description: 'Get your next server on Modrinth.',
		link: '/hosting',
	},
}

const currentAd = computed(() => AD_PRESETS['modrinth-hosting'])

const AD_DIV_ID = 'modrinth-rail-1'
const AD_SLOT = 'pb-slot-square-2'
const LARGE_AD_SLOT = 'pb-slot-square-large'
const LARGE_AD_WIDTH = 336

const placeholder = ref(null)
const { width: placeholderWidth } = useElementSize(placeholder, undefined, { box: 'border-box' })
const adSlot = computed(() => {
	if (placeholderWidth.value === 0) return null
	return placeholderWidth.value >= LARGE_AD_WIDTH ? LARGE_AD_SLOT : AD_SLOT
})

let loadedAdSlot = null

function loadAdSlot() {
	const slot = adSlot.value
	if (!slot || slot === loadedAdSlot) return

	const previousSlot = loadedAdSlot
	loadedAdSlot = slot

	window.tude.cmd.push(function () {
		if (previousSlot) {
			window.tude.destroyAds([AD_DIV_ID], false)
		}

		window.tude.refreshAdsViaDivMappings([
			{
				divId: AD_DIV_ID,
				baseDivId: slot,
				targeting: {
					location: 'web',
				},
			},
		])
	})
}

const loadAdSlotDebounced = useDebounceFn(loadAdSlot, 1000)

watch(adSlot, () => (loadedAdSlot ? loadAdSlotDebounced() : loadAdSlot()))

const VIDEO_AD_SELECTOR = 'aditude-video-ad'
const DISPLAY_AD_SELECTOR = ".tudeserve-wrap, iframe[id*='google_ads_iframe_']"
const AD_MUTATION_OPTIONS = { childList: true, subtree: true, attributes: true }

const adContainer = ref(null)
const adFilled = ref(false)
const hasIdleVideoAd = ref(false)
const observedShadowRoots = new WeakSet()
let adObserver = null

/**
 * Aditude inserts its video player before it has a video to play, and leaves it in the slot after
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
 * The player lives in a shadow root that the slot's observer can't see into, so each one is observed
 * separately. `transitionend` is also listened for because a fade-out can flip the container's
 * visibility without any DOM mutation.
 *
 * @param {Element} videoAd
 * @returns {void}
 */
function watchVideoAd(videoAd) {
	const shadowRoot = videoAd.shadowRoot
	if (!shadowRoot || observedShadowRoots.has(shadowRoot)) return

	observedShadowRoots.add(shadowRoot)
	adObserver?.observe(shadowRoot, AD_MUTATION_OPTIONS)
	shadowRoot.addEventListener('transitionend', syncAdFilled)
}

/**
 * Decides whether the slot covers the Modrinth Hosting placeholder. A served ad grows the slot to
 * full size so smaller ads are centred on the card. An idle video player is hidden instead, since
 * the slot's card background would otherwise cover the placeholder with an empty box.
 *
 * @returns {void}
 */
function syncAdFilled() {
	const container = adContainer.value
	if (!container) return

	const videoAds = [...container.querySelectorAll(VIDEO_AD_SELECTOR)]
	videoAds.forEach(watchVideoAd)

	adFilled.value = !!container.querySelector(DISPLAY_AD_SELECTOR) || videoAds.some(isVideoAdShowing)
	hasIdleVideoAd.value = !adFilled.value && videoAds.length > 0
}

onBeforeUnmount(() => adObserver?.disconnect())

onMounted(() => {
	adObserver = new MutationObserver(syncAdFilled)
	if (adContainer.value) adObserver.observe(adContainer.value, AD_MUTATION_OPTIONS)
	syncAdFilled()

	window.tude = window.tude || { cmd: [] }
	window.Raven = window.Raven || { cmd: [] }

	window.Raven.cmd.push(({ config }) => {
		config.setCustom({
			param1: 'web',
		})
	})

	loadAdSlot()
})
</script>
<style>
/*
 * Ad iframes default to a light color-scheme. When that differs from the page's (dark mode), the
 * browser paints an opaque white backdrop behind the iframe, which shows as white letterboxing
 * around video ads. Matching the scheme keeps the iframe transparent. This covers every iframe in
 * the slot, not only Google's, since video players use their own iframes.
 */
iframe[id^='google_ads_iframe'],
.ad-slot iframe {
	color-scheme: normal;
	background: transparent;
}

#qc-cmp2-ui {
	background: var(--color-raised-bg);
	border-radius: var(--radius-lg);
	color: var(--color-base);
}

#qc-cmp2-ui::before,
#qc-cmp2-ui::after {
	background: var(--color-raised-bg);
}

#qc-cmp2-ui button[mode='primary'],
#qc-cmp2-ui button[mode='secondary'] {
	background: var(--color-brand);
	color: var(--color-accent-contrast);
	border-radius: var(--radius-lg);
	border: none;
}

#qc-cmp2-ui button[mode='link'] {
	color: var(--color-link);
}

#qc-cmp2-ui h2 {
	color: var(--color-contrast);
	font-size: 1.5rem;
}

#qc-cmp2-ui div,
#qc-cmp2-ui li,
#qc-cmp2-ui strong,
#qc-cmp2-ui p,
#qc-cmp2-ui .qc-cmp2-list-item-title,
#qc-cmp2-ui .qc-cmp2-expandable-info {
	color: var(--color-base);
	font-family: var(--font-standard);
}

#qc-cmp2-ui .qc-cmp2-toggle[aria-checked='true'] {
	background-color: var(--color-brand);
	border: 1px solid var(--color-brand);
}

@media (max-width: 1024px) {
	.wrapper {
		display: none;
	}
}

.wrapper > * {
	box-shadow: var(--shadow-card);
}
</style>

<style scoped>
.light,
.light-mode {
	.dark-image {
		display: none;
	}

	.light-image {
		display: block;
	}
}
</style>
