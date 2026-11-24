<template>
	<FullImage
		v-if="cachedSrc && !failed"
		ref="imgComponent"
		class="avatar shrink-0"
		:style="`--_size: ${cssSize}`"
		:class="{
			circle: circle,
			detecting: padTransparentCorners && !hasDetectedCorners,
			'no-shadow': noShadow,
			padded: padTransparentCorners && hasTransparentCorners,
			raised: raised,
			pixelated: pixelated,
			'fade-in': fadeIn,
			'fade-in-pending': fadeIn && !imageLoaded,
		}"
		:src="cachedSrc"
		:raw-src="rawSrc ?? (isCachedIcon ? src : undefined)"
		:crossorigin="isCachedIcon ? 'anonymous' : undefined"
		:alt="alt"
		:loading="loading"
		@load="onLoad"
		@error="onError"
	/>
	<span
		v-else-if="cachedIconPending"
		class="avatar shrink-0 animate-pulse"
		:style="`--_size: ${cssSize}`"
		:class="{ circle: circle, 'no-shadow': noShadow, raised: raised }"
		aria-hidden="true"
	/>
	<span
		v-else-if="!!$slots.default"
		class="avatar avatar--icon shrink-0"
		:style="`--_size: ${cssSize}${tint ? `;--_tint:oklch(50% 75% ${tint})` : ''}`"
		:class="{
			tint: tint,
			circle: circle,
			'no-shadow': noShadow,
			raised: raised,
		}"
		aria-hidden="true"
	>
		<slot />
	</span>
	<svg
		v-else
		class="avatar shrink-0"
		:style="`--_size: ${cssSize}${tint ? `;--_tint:oklch(50% 75% ${tint})` : ''}`"
		:class="{
			tint: tint,
			circle: circle,
			'no-shadow': noShadow,
			raised: raised,
		}"
		xml:space="preserve"
		fill-rule="evenodd"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-miterlimit="1.5"
		clip-rule="evenodd"
		viewBox="0 0 104 104"
		aria-hidden="true"
	>
		<path fill="none" d="M0 0h103.4v103.4H0z" />
		<path
			fill="none"
			stroke="#9a9a9a"
			stroke-width="5"
			d="M51.7 92.5V51.7L16.4 31.3l35.3 20.4L87 31.3 51.7 11 16.4 31.3v40.8l35.3 20.4L87 72V31.3L51.7 11"
		/>
	</svg>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import { useDebugLogger } from '../../composables'
import { useCachedIcon } from '../../composables/use-cached-icon'
import FullImage from './FullImage.vue'

const debug = useDebugLogger('Avatar')

const pixelated = ref(false)
const hasTransparentCorners = ref(false)
const hasDetectedCorners = ref(false)
const imgComponent = useTemplateRef<InstanceType<typeof FullImage>>('imgComponent')
const img = computed(() => imgComponent.value?.img ?? null)
const failed = ref(false)
let detectionTimeout: number | undefined
let detectingSource: string | undefined

const DETECTION_TIMEOUT_MS = 2000
const CORNER_SAMPLE_SIZE = 8

defineExpose({
	failed,
})

const props = withDefaults(
	defineProps<{
		src?: string | null
		rawSrc?: string | null
		alt?: string
		size?: string
		circle?: boolean
		noShadow?: boolean
		padTransparentCorners?: boolean
		loading?: 'eager' | 'lazy'
		raised?: boolean
		tintBy?: string | null
		cacheIcon?: boolean
	}>(),
	{
		src: null,
		rawSrc: null,
		alt: '',
		size: '2rem',
		circle: false,
		noShadow: false,
		padTransparentCorners: false,
		loading: 'eager',
		raised: false,
		tintBy: null,
		cacheIcon: false,
	},
)

const LEGACY_PRESETS: Record<string, string> = {
	xxs: '1.25rem',
	xs: '2.5rem',
	sm: '3rem',
	md: '6rem',
	lg: '9rem',
}

const cssSize = computed(() => LEGACY_PRESETS[props.size] ?? props.size)
const { src: cachedIconSrc, pending: cachedIconPending } = useCachedIcon(() =>
	props.cacheIcon ? props.src : null,
)
const cachedSrc = computed(() => (props.cacheIcon ? cachedIconSrc.value : (props.src ?? undefined)))
const fadeIn = ref(false)
const imageLoaded = ref(false)

watch(
	cachedIconPending,
	(pending) => {
		if (pending) fadeIn.value = true
	},
	{ immediate: true },
)

function applyCachedDetection(source: string | undefined) {
	const cached = source ? detectionCache.get(source) : undefined
	pixelated.value = cached?.pixelated ?? false
	hasTransparentCorners.value = cached?.transparentCorners ?? false
	hasDetectedCorners.value = cached?.transparentCorners !== undefined
}

function cacheDetection(source: string | undefined, transparentCorners?: boolean) {
	if (!source) return
	const cached = detectionCache.get(source)
	detectionCache.set(source, {
		pixelated: pixelated.value,
		transparentCorners: transparentCorners ?? cached?.transparentCorners,
	})
}

applyCachedDetection(cachedSrc.value)

const isCachedIcon = computed(
	() => props.cacheIcon && !!cachedSrc.value && cachedSrc.value !== props.src,
)

watch(cachedSrc, (source) => {
	clearDetectionTimeout()
	detectingSource = undefined
	failed.value = false
	imageLoaded.value = false
	applyCachedDetection(source)
})

onMounted(() => {
	const image = img.value
	if (!image?.complete || hasDetectedCorners.value) return

	if (image.naturalWidth > 0) {
		onLoad()
	} else {
		failed.value = true
	}
})

onBeforeUnmount(clearDetectionTimeout)

function clearDetectionTimeout() {
	if (detectionTimeout !== undefined) {
		window.clearTimeout(detectionTimeout)
		detectionTimeout = undefined
	}
}

function onError(e) {
	clearDetectionTimeout()
	detectingSource = undefined
	debug('Avatar image failed to load:', props.src, e)
	failed.value = true
}

function onLoad() {
	const image = img.value
	if (!image) return
	imageLoaded.value = true
	const source = image.currentSrc
	if (detectingSource === source) return

	const cacheKey = cachedSrc.value
	pixelated.value = !!image.naturalWidth && image.naturalWidth < 32
	cacheDetection(cacheKey)

	if (!props.padTransparentCorners) {
		return
	}

	const cachedCorners = cacheKey ? detectionCache.get(cacheKey)?.transparentCorners : undefined
	if (cachedCorners !== undefined) {
		hasTransparentCorners.value = cachedCorners
		hasDetectedCorners.value = true
		return
	}

	detectingSource = source
	clearDetectionTimeout()

	if (canReadImagePixels(source) || image.crossOrigin === 'anonymous') {
		const transparentCorners = detectTransparentCorners(image)
		if (transparentCorners !== null) {
			detectingSource = undefined
			hasTransparentCorners.value = transparentCorners
			hasDetectedCorners.value = true
			cacheDetection(cacheKey, transparentCorners)
			return
		}
	}

	const probe = new Image()
	let detectionFinished = false
	probe.crossOrigin = 'anonymous'
	probe.onload = () => {
		if (detectionFinished || img.value?.currentSrc !== source) return
		detectionFinished = true
		detectingSource = undefined
		clearDetectionTimeout()
		hasTransparentCorners.value = detectTransparentCorners(probe) ?? false
		hasDetectedCorners.value = true
		cacheDetection(cacheKey, hasTransparentCorners.value)
	}
	probe.onerror = () => {
		if (detectionFinished || img.value?.currentSrc !== source) return
		detectionFinished = true
		detectingSource = undefined
		clearDetectionTimeout()
		hasDetectedCorners.value = true
		cacheDetection(cacheKey, false)
	}
	detectionTimeout = window.setTimeout(() => {
		if (img.value?.currentSrc !== source) return
		detectionFinished = true
		detectingSource = undefined
		detectionTimeout = undefined
		hasDetectedCorners.value = true
	}, DETECTION_TIMEOUT_MS)
	probe.src = source
}

function canReadImagePixels(source: string): boolean {
	try {
		const url = new URL(source, window.location.href)
		return url.protocol === 'data:' || url.origin === window.location.origin
	} catch {
		return false
	}
}

function detectTransparentCorners(image: HTMLImageElement): boolean | null {
	if (image.naturalWidth < CORNER_SAMPLE_SIZE || image.naturalHeight < CORNER_SAMPLE_SIZE) {
		return false
	}

	const canvas = document.createElement('canvas')
	canvas.width = CORNER_SAMPLE_SIZE * 2
	canvas.height = CORNER_SAMPLE_SIZE * 2
	const context = canvas.getContext('2d', { willReadFrequently: true })
	if (!context) return false

	const right = image.naturalWidth - CORNER_SAMPLE_SIZE
	const bottom = image.naturalHeight - CORNER_SAMPLE_SIZE
	const drawCorner = (
		sourceX: number,
		sourceY: number,
		destinationX: number,
		destinationY: number,
	) =>
		context.drawImage(
			image,
			sourceX,
			sourceY,
			CORNER_SAMPLE_SIZE,
			CORNER_SAMPLE_SIZE,
			destinationX,
			destinationY,
			CORNER_SAMPLE_SIZE,
			CORNER_SAMPLE_SIZE,
		)

	try {
		drawCorner(0, 0, 0, 0)
		drawCorner(right, 0, CORNER_SAMPLE_SIZE, 0)
		drawCorner(0, bottom, 0, CORNER_SAMPLE_SIZE)
		drawCorner(right, bottom, CORNER_SAMPLE_SIZE, CORNER_SAMPLE_SIZE)
		const pixels = context.getImageData(0, 0, canvas.width, canvas.height).data
		for (let alpha = 3; alpha < pixels.length; alpha += 4) {
			if (pixels[alpha] !== 0) return false
		}
		return true
	} catch {
		return null
	}
}

const tint = computed(() => {
	if (props.tintBy) {
		return hash(props.tintBy) % 360
	} else {
		return null
	}
})

function hash(str: string): number {
	let hash = 0
	for (let i = 0, len = str.length; i < len; i++) {
		const chr = str.charCodeAt(i)
		hash = (hash << 5) - hash + chr
		hash |= 0
	}
	return hash
}
</script>

<script lang="ts">
const detectionCache = new Map<string, { pixelated: boolean; transparentCorners?: boolean }>()
</script>

<style scoped>
.avatar {
	--_size: 2rem;

	outline: 1px solid var(--color-avatar-outline);
	outline-offset: -1px;
	background-color: var(--color-button-bg);
	object-fit: contain;
	border-radius: calc(16 / 96 * var(--_override-size, var(--_size)));
	position: relative;
	height: var(--_override-size, var(--_size));
	width: var(--_override-size, var(--_size));
	min-height: var(--_override-size, var(--_size));
	min-width: var(--_override-size, var(--_size));

	&.circle {
		border-radius: 50%;
	}

	&:not(.no-shadow) {
		box-shadow: var(--shadow-card);
	}

	&.no-shadow {
		box-shadow: none;
	}

	&.pixelated {
		image-rendering: pixelated;
	}

	&.fade-in {
		transition: opacity 0.2s ease-out;
	}

	&.fade-in-pending {
		opacity: 0;
	}

	&.detecting {
		visibility: hidden;
	}

	&.padded {
		padding: calc(6 / 96 * var(--_override-size, var(--_size)));
	}

	&.raised {
		background-color: var(--color-raised-bg);
	}

	&.tint {
		background-color: color-mix(in oklch, var(--color-button-bg) 100%, var(--_tint) 5%);
	}

	&.avatar--icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;

		& :deep(svg) {
			width: calc(0.6 * var(--_override-size, var(--_size)));
			height: calc(0.6 * var(--_override-size, var(--_size)));
		}
	}
}
</style>
