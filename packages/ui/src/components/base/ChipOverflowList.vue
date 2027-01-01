<script setup lang="ts">
import { usePreferredReducedMotion } from '@vueuse/core'
import { nextTick, ref, useTemplateRef } from 'vue'

import { CHIP_TOGGLE_CLASS } from './chip'

const props = withDefaults(
	defineProps<{
		hiddenCount: number
		moreLabel: string
		lessLabel: string
		durationMs?: number
	}>(),
	{ durationMs: 200 },
)

const expanded = defineModel<boolean>('expanded', { default: false })

const EASING = 'ease-in-out'

const root = useTemplateRef<HTMLElement>('root')
const extra = useTemplateRef<HTMLElement>('extra')
const toggleButton = useTemplateRef<HTMLButtonElement>('toggleButton')
const reducedMotion = usePreferredReducedMotion()

const animating = ref(false)

let run = 0
let running: Animation[] = []

function cancelRunning() {
	running.forEach((animation) => animation.cancel())
	running = []
}

function track(animation: Animation) {
	running.push(animation)
	return animation
}

function animateHeight(element: HTMLElement, from: number, to: number) {
	animating.value = true
	return track(
		element.animate([{ height: `${from}px` }, { height: `${to}px` }], {
			duration: props.durationMs,
			easing: EASING,
			fill: 'forwards',
		}),
	)
}

function fade(elements: Element[], from: number, to: number) {
	elements.forEach((element) =>
		track(
			element.animate([{ opacity: from }, { opacity: to }], {
				duration: props.durationMs,
				easing: EASING,
				fill: 'forwards',
			}),
		),
	)
}

function revealedElements() {
	return [...(extra.value?.children ?? []), ...(toggleButton.value ? [toggleButton.value] : [])]
}

function finish(token: number) {
	if (token !== run) return
	cancelRunning()
	animating.value = false
}

async function renderExpanded(value: boolean, token: number) {
	expanded.value = value
	await nextTick()
	return token === run
}

async function expand(element: HTMLElement, token: number) {
	const from = element.getBoundingClientRect().height
	cancelRunning()
	if (!(await renderExpanded(true, token))) return

	const height = animateHeight(element, from, element.offsetHeight)
	fade(revealedElements(), 0, 1)
	height.finished.then(() => finish(token)).catch(() => {})
}

async function collapse(element: HTMLElement, token: number) {
	const from = element.getBoundingClientRect().height
	cancelRunning()
	if (!(await renderExpanded(false, token))) return
	const to = element.offsetHeight
	if (!(await renderExpanded(true, token))) return

	const height = animateHeight(element, from, to)
	fade(revealedElements(), 1, 0)
	height.finished
		.then(async () => {
			if (!(await renderExpanded(false, token))) return
			finish(token)
			if (toggleButton.value) fade([toggleButton.value], 0, 1)
		})
		.catch(() => {})
}

function toggle() {
	const token = ++run
	const element = root.value
	const opening = !expanded.value

	if (!element || reducedMotion.value === 'reduce') {
		cancelRunning()
		animating.value = false
		expanded.value = opening
		return
	}

	if (opening) {
		expand(element, token)
	} else {
		collapse(element, token)
	}
}
</script>

<template>
	<div ref="root" class="flex flex-wrap gap-1.5" :class="{ 'overflow-hidden': animating }">
		<slot />
		<div v-if="expanded" ref="extra" class="contents">
			<slot name="extra" />
		</div>
		<button
			v-if="hiddenCount > 0"
			ref="toggleButton"
			type="button"
			:class="CHIP_TOGGLE_CLASS"
			:aria-expanded="expanded"
			@click="toggle"
		>
			{{ expanded ? lessLabel : moreLabel }}
		</button>
	</div>
</template>
