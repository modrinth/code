<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, onUpdated, ref, watch } from 'vue'

import { measureSliderInsets } from '../../../utils/slider-insets'
import type { TabFrameColor, TabFrameSize } from './types'

const props = withDefaults(
	defineProps<{
		activeIndex: number
		size?: TabFrameSize
		color?: TabFrameColor
		fullWidth?: boolean
		equalWidth?: boolean
		disabled?: boolean
	}>(),
	{
		size: 'md',
		color: 'brand',
		fullWidth: false,
		equalWidth: false,
		disabled: false,
	},
)

const SLIDE_DURATION_MS = 200
const STAGGER_DELAY_MS = 100

const containerSizeClasses: Record<TabFrameSize, string> = {
	sm: 'h-9 gap-0.5 rounded-xl p-px',
	md: 'gap-1 rounded-[14px] p-[3px]',
}

const tabSizeClasses: Record<TabFrameSize, string> = {
	sm: 'h-8 rounded-[10px] px-3 text-sm font-medium',
	md: 'h-[34px] rounded-[10px] px-3 text-base font-semibold',
}

const inactiveTextClasses: Record<TabFrameSize, string> = {
	sm: 'text-contrast',
	md: 'text-primary [.light-mode_&]:text-secondary [.light_&]:text-secondary',
}

const activeTextClasses: Record<TabFrameColor, string> = {
	brand: 'text-brand [.light-mode_&]:text-green-700 [.light_&]:text-green-700',
	green: 'text-green [.light-mode_&]:text-green-700 [.light_&]:text-green-700',
	neutral: 'text-contrast',
}

const container = ref<HTMLElement | null>(null)
const sliderReady = ref(false)
const transitionsEnabled = ref(false)
const sliding = ref(false)
const slider = ref({ left: 0, top: 0, right: 0, bottom: 0 })
const sliderDelays = ref({ left: '0ms', top: '0ms', right: '0ms', bottom: '0ms' })

let slideEndTimeout: ReturnType<typeof setTimeout> | undefined
let tabsSignature = ''

const layoutClass = computed(() => {
	if (props.equalWidth) return 'inline-grid w-fit max-w-full auto-cols-fr grid-flow-col'
	return props.fullWidth ? 'flex w-full' : 'inline-flex w-fit max-w-full'
})

const sliderStyle = computed(() => ({
	left: `${slider.value.left}px`,
	top: `${slider.value.top}px`,
	right: `${slider.value.right}px`,
	bottom: `${slider.value.bottom}px`,
	transitionDelay: transitionsEnabled.value
		? `${sliderDelays.value.left}, ${sliderDelays.value.right}, ${sliderDelays.value.top}, ${sliderDelays.value.bottom}, 0ms, 0ms`
		: undefined,
}))

function tabClass(index: number) {
	const active = index === props.activeIndex
	return [
		'tab-frame-tab relative z-[1] flex shrink-0 cursor-pointer select-none items-center justify-center whitespace-nowrap border border-transparent bg-transparent leading-5 no-underline focus-visible:outline-none focus-visible:ring-4 focus-visible:ring-brand-shadow disabled:cursor-not-allowed',
		tabSizeClasses[props.size],
		props.disabled ? '' : 'disabled:opacity-50',
		{ 'flex-1': props.fullWidth },
		active ? activeTextClasses[props.color] : inactiveTextClasses[props.size],
		{ 'tab-frame-hover': !active && !sliding.value },
		{ 'tab-frame-active': active && !sliderReady.value },
	]
}

function tabElements() {
	return Array.from(container.value?.querySelectorAll<HTMLElement>('[data-tab]') ?? [])
}

function getSliderPosition() {
	const parent = container.value
	const tab = tabElements()[props.activeIndex]
	if (!parent || !tab) return null

	return measureSliderInsets(parent, tab)
}

function ownerWindow() {
	return container.value?.ownerDocument.defaultView ?? null
}

function positionSlider(animate = true) {
	const position = getSliderPosition()
	clearTimeout(slideEndTimeout)
	if (!position) {
		sliding.value = false
		return
	}

	if (!sliderReady.value || !animate) {
		sliding.value = false
		transitionsEnabled.value = false
		slider.value = position
		sliderReady.value = true
		void nextTick(() =>
			ownerWindow()?.requestAnimationFrame(() => (transitionsEnabled.value = true)),
		)
		return
	}

	const stagger = `${STAGGER_DELAY_MS}ms`
	const movingLeft = position.left < slider.value.left
	const movingUp = position.top < slider.value.top
	sliderDelays.value = {
		left: movingLeft ? '0ms' : stagger,
		right: movingLeft ? stagger : '0ms',
		top: movingUp ? '0ms' : stagger,
		bottom: movingUp ? stagger : '0ms',
	}
	slider.value = position
	sliding.value = true
	slideEndTimeout = setTimeout(() => (sliding.value = false), SLIDE_DURATION_MS + STAGGER_DELAY_MS)
}

function readTabsSignature() {
	return tabElements()
		.map((tab) => tab.textContent)
		.join('|')
}

let resizeObserver: ResizeObserver | undefined

onMounted(() => {
	tabsSignature = readTabsSignature()
	positionSlider(false)
	const view = ownerWindow()
	if (!container.value || !view) return
	resizeObserver = new view.ResizeObserver(() => positionSlider(false))
	resizeObserver.observe(container.value)
})

onUpdated(() => {
	const signature = readTabsSignature()
	if (signature === tabsSignature) return
	tabsSignature = signature
	positionSlider(false)
})

onUnmounted(() => {
	resizeObserver?.disconnect()
	clearTimeout(slideEndTimeout)
})

watch(
	() => props.activeIndex,
	async () => {
		await nextTick()
		positionSlider()
	},
)
</script>

<template>
	<div
		ref="container"
		class="tab-frame relative min-w-0 items-center overflow-x-auto border border-surface-5"
		:class="[
			containerSizeClasses[size],
			layoutClass,
			{ 'tab-frame-delayed': transitionsEnabled, 'opacity-50': disabled },
		]"
		:data-color="color"
	>
		<slot :tab-class="tabClass" />
		<div
			v-if="sliderReady && activeIndex !== -1"
			class="tab-frame-active pointer-events-none absolute rounded-[10px] border"
			:class="{ 'tab-frame-slider-transition': transitionsEnabled }"
			:style="sliderStyle"
			aria-hidden="true"
		/>
	</div>
</template>

<style>
.tab-frame {
	--tab-frame-color: var(--color-brand);
}

.tab-frame[data-color='green'] {
	--tab-frame-color: var(--color-green);
}

.tab-frame .tab-frame-active {
	background-color: color-mix(in srgb, var(--tab-frame-color) 30%, var(--surface-3));
	border-color: transparent;
}

:is(.light-mode, .light) .tab-frame .tab-frame-active {
	background-color: color-mix(in srgb, var(--color-green-500) 20%, var(--surface-4));
}

.tab-frame[data-color='neutral'] .tab-frame-active {
	background-color: var(--surface-4);
	border-color: var(--surface-5);
}

.tab-frame-slider-transition {
	transition-property: left, right, top, bottom, background-color, border-color;
	transition-duration: 200ms, 200ms, 200ms, 200ms, 100ms, 100ms;
	transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
}

.tab-frame-tab {
	transition: color 150ms cubic-bezier(0.4, 0, 0.2, 1);
}

.tab-frame-delayed .tab-frame-tab {
	transition-delay: 150ms;
}

.tab-frame-tab.tab-frame-hover {
	transition:
		color 150ms cubic-bezier(0.4, 0, 0.2, 1),
		background-color 100ms cubic-bezier(0.4, 0, 0.2, 1);
}

.tab-frame-delayed .tab-frame-tab.tab-frame-hover {
	transition-delay: 150ms, 0ms;
}

.tab-frame-tab.tab-frame-hover:not(:disabled):hover {
	background-color: color-mix(in srgb, var(--surface-4) 50%, transparent);
}
</style>
