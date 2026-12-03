<template>
	<img
		ref="img"
		:src="src"
		v-bind="$attrs"
		@contextmenu="onContextMenu"
		@pointerdown="onPointerDown"
		@error="onError"
	/>
</template>

<script setup lang="ts">
import { useTemplateRef } from 'vue'

defineOptions({
	inheritAttrs: false,
})

const props = defineProps<{
	src?: string | null
	rawSrc?: string | null
}>()

const emit = defineEmits<{
	error: [event: Event]
}>()

const img = useTemplateRef<HTMLImageElement>('img')

// Set while the full-size image is showing, so it can be swapped back if it fails to load
let revertSwap: (() => void) | null = null
// Not every image has a full-size version, so don't keep requesting one that failed
let failedRawSrc: string | null = null

defineExpose({
	img,
})

function swapImageSrc(
	imgEl: HTMLImageElement,
	fullUrl: string,
	revertTargets: { target: EventTarget; type: string; capture?: boolean }[],
) {
	const originalSrc = imgEl.src
	if (originalSrc === fullUrl) return

	imgEl.src = fullUrl

	let reverted = false
	const revert = () => {
		if (reverted) return
		reverted = true
		revertSwap = null
		imgEl.src = originalSrc
		for (const { target, type, capture } of revertTargets) {
			target.removeEventListener(type, revert, capture)
		}
	}

	revertSwap = revert
	for (const { target, type, capture } of revertTargets) {
		target.addEventListener(type, revert, capture)
	}
}

function onError(event: Event) {
	if (revertSwap) {
		// The full-size image is missing, so go back to the one that loaded instead of passing
		// the error on (Avatar would replace the image with its placeholder)
		failedRawSrc = props.rawSrc ?? null
		revertSwap()
		return
	}
	emit('error', event)
}

function onContextMenu(event: MouseEvent) {
	if (!props.rawSrc || props.rawSrc === failedRawSrc) return

	swapImageSrc(event.currentTarget as HTMLImageElement, props.rawSrc, [
		{ target: window, type: 'focus' },
		{ target: window, type: 'pointerdown', capture: true },
		{ target: window, type: 'keydown', capture: true },
		{ target: window, type: 'pointermove', capture: true },
		{ target: window, type: 'wheel', capture: true },
		{ target: window, type: 'touchstart', capture: true },
	])
}

function onPointerDown(event: PointerEvent) {
	if (!props.rawSrc || props.rawSrc === failedRawSrc || event.button !== 0) return
	swapImageSrc(event.currentTarget as HTMLImageElement, props.rawSrc, [
		{ target: window, type: 'pointerup', capture: true },
		{ target: event.currentTarget as HTMLImageElement, type: 'dragend' },
	])
}
</script>
