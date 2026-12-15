<template>
	<Transition :css="false" @enter="onCollapseEnter" @leave="onCollapseLeave">
		<div
			v-if="filteredLinks.length > 1"
			:class="
				pageNav ? '-mx-6 -mt-2 mb-1 overflow-x-auto px-6 py-2' : animateCollapse ? '' : 'contents'
			"
			v-bind="pageNav ? $attrs : {}"
		>
			<nav
				ref="scrollContainer"
				class="relative flex w-fit gap-2 rounded-full bg-bg-raised p-[3px] text-xs font-semibold sm:text-base sm:leading-5"
				:class="{
					'shadow-card border border-surface-4': mode === 'navigation',
					'tab-color-delayed': colorChangeDelayed,
				}"
				v-bind="pageNav ? {} : $attrs"
			>
				<template v-if="mode === 'navigation'">
					<RouterLink
						v-for="(link, index) in filteredLinks"
						v-show="link.shown ?? true"
						:key="link.href"
						ref="tabLinkElements"
						:replace="replace"
						:to="query ? (link.href ? `?${query}=${link.href}` : '?') : link.href"
						data-tab
						class="no-click-animation z-[1] flex flex-row items-center gap-2 px-4 py-2.5 focus:rounded-full"
						:class="getSSRFallbackClasses(index)"
						@click="onNavigationClick($event, index)"
						@mouseenter="link.onHover?.()"
						@focus="link.onHover?.()"
					>
						<component
							:is="link.icon"
							v-if="link.icon"
							class="tab-color hidden sm:block size-5"
							:class="getIconClasses(index)"
						/>
						<span class="tab-color text-nowrap" :class="getLabelClasses(index)">
							{{ link.label }}
						</span>
					</RouterLink>
				</template>

				<template v-else>
					<div
						v-for="(link, index) in filteredLinks"
						v-show="link.shown ?? true"
						:key="link.href"
						ref="tabLinkElements"
						data-tab
						class="z-[1] flex flex-row items-center gap-2 px-4 py-2.5 hover:cursor-pointer focus:rounded-full"
						:class="getSSRFallbackClasses(index)"
						@click="emit('tabClick', index, link)"
					>
						<component
							:is="link.icon"
							v-if="link.icon"
							class="tab-color size-5"
							:class="getIconClasses(index)"
						/>
						<span class="tab-color text-nowrap" :class="getLabelClasses(index)">
							{{ link.label }}
						</span>
					</div>
				</template>

				<div
					v-if="sliderReady && currentActiveIndex !== -1"
					class="pointer-events-none absolute rounded-full"
					:class="[
						subpageSelected ? 'bg-button-bg' : 'bg-button-bgSelected',
						{ 'navtabs-transition': transitionsEnabled },
					]"
					:style="sliderStyle"
					aria-hidden="true"
				/>
			</nav>
		</div>
	</Transition>
</template>

<script setup lang="ts">
import type { Component } from 'vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { RouterLink, useRoute, useRouter } from 'vue-router'

import { measureSliderInsets } from '../../utils/slider-insets'

const route = useRoute()
const router = useRouter()

defineOptions({ inheritAttrs: false })

interface Tab {
	label: string
	href: string
	shown?: boolean
	icon?: Component
	subpages?: string[]
	onHover?: () => void
}

const props = withDefaults(
	defineProps<{
		replace?: boolean
		links: Tab[]
		query?: string
		mode?: 'navigation' | 'local'
		activeIndex?: number
		pageNav?: boolean
		/** Collapses the tabs in and out instead of jumping when filtering leaves a single tab. */
		animateCollapse?: boolean
	}>(),
	{
		mode: 'navigation',
		query: undefined,
		activeIndex: undefined,
		pageNav: false,
		animateCollapse: false,
	},
)

const emit = defineEmits<{
	tabClick: [index: number, tab: Tab]
}>()

// DOM refs
const scrollContainer = ref<HTMLElement | null>(null)
const tabLinkElements = ref<HTMLElement[]>()

const sliderLeft = ref(0)
const sliderTop = ref(0)
const sliderRight = ref(0)
const sliderBottom = ref(0)

const currentActiveIndex = ref(-1)
const subpageSelected = ref(false)

const sliderReady = ref(false)
const transitionsEnabled = ref(false)
const colorChangeDelayed = ref(false)

const sliderDelays = ref({ left: '0ms', top: '0ms', right: '0ms', bottom: '0ms' })

const filteredLinks = computed(() => props.links.filter((link) => link.shown ?? true))

const sliderStyle = computed(() => ({
	left: `${sliderLeft.value}px`,
	top: `${sliderTop.value}px`,
	right: `${sliderRight.value}px`,
	bottom: `${sliderBottom.value}px`,
}))

const leftDelay = computed(() => sliderDelays.value.left)
const rightDelay = computed(() => sliderDelays.value.right)
const topDelay = computed(() => sliderDelays.value.top)
const bottomDelay = computed(() => sliderDelays.value.bottom)

const isActiveAndNotSubpage = computed(
	() => (index: number) => currentActiveIndex.value === index && !subpageSelected.value,
)

function getSSRFallbackClasses(index: number) {
	if (sliderReady.value) return {}
	if (currentActiveIndex.value !== index) return {}

	return {
		'rounded-full': true,
		'bg-button-bgSelected': !subpageSelected.value,
		'bg-button-bg': subpageSelected.value,
	}
}

function getIconClasses(index: number) {
	return {
		'text-button-textSelected': isActiveAndNotSubpage.value(index),
		'text-secondary': !isActiveAndNotSubpage.value(index),
	}
}

function getLabelClasses(index: number) {
	return {
		'text-button-textSelected': isActiveAndNotSubpage.value(index),
		'text-contrast': !isActiveAndNotSubpage.value(index),
	}
}

function computeActiveIndex(): { index: number; isSubpage: boolean } {
	if (props.mode === 'local' && props.activeIndex !== undefined) {
		return {
			index: Math.min(props.activeIndex, filteredLinks.value.length - 1),
			isSubpage: false,
		}
	}

	let subpageIndex = -1

	for (let i = filteredLinks.value.length - 1; i >= 0; i--) {
		const link = filteredLinks.value[i]
		const decodedPath = decodeURIComponent(route.path)
		const decodedHref = decodeURIComponent(link.href.split('?')[0])

		if (props.query) {
			const queryValue = route.query[props.query]
			if (queryValue === link.href || (!queryValue && !link.href)) {
				return { index: i, isSubpage: false }
			}
			continue
		}

		if (decodedPath === decodedHref) {
			return { index: i, isSubpage: false }
		}

		const isSubpageMatch =
			(decodedPath.startsWith(decodedHref) &&
				(decodedPath.length === decodedHref.length || decodedPath[decodedHref.length] === '/')) ||
			link.subpages?.some((subpage) => decodedPath.includes(subpage))

		if (isSubpageMatch && subpageIndex === -1) {
			subpageIndex = i
		}
	}

	return { index: subpageIndex, isSubpage: subpageIndex !== -1 }
}

function getTabElement(index: number): HTMLElement | null {
	if (index === -1) return null

	const container = scrollContainer.value as HTMLElement | undefined
	if (!container) return null

	const tabs = container.querySelectorAll('[data-tab]')
	const element = tabs[index] as HTMLElement | undefined

	if (!element) return null

	return element
}

function getSliderPosition() {
	const el = getTabElement(currentActiveIndex.value)
	const parent = scrollContainer.value
	if (!el || !parent) return null

	return measureSliderInsets(parent, el)
}

function applySliderPosition(newPosition: {
	left: number
	top: number
	right: number
	bottom: number
}) {
	sliderLeft.value = newPosition.left
	sliderTop.value = newPosition.top
	sliderRight.value = newPosition.right
	sliderBottom.value = newPosition.bottom
}

function animateSliderTo(newPosition: {
	left: number
	top: number
	right: number
	bottom: number
}) {
	const STAGGER_DELAY = '100ms'

	sliderDelays.value = {
		left: newPosition.left < sliderLeft.value ? '0ms' : STAGGER_DELAY,
		right: newPosition.left < sliderLeft.value ? STAGGER_DELAY : '0ms',
		top: newPosition.top < sliderTop.value ? '0ms' : STAGGER_DELAY,
		bottom: newPosition.top < sliderTop.value ? STAGGER_DELAY : '0ms',
	}

	applySliderPosition(newPosition)
}

function positionSlider(animate = true) {
	const newPosition = getSliderPosition()
	if (!newPosition) {
		return
	}

	if (!sliderReady.value) {
		applySliderPosition(newPosition)
		sliderReady.value = true
		nextTick(() => {
			requestAnimationFrame(() => {
				transitionsEnabled.value = true
			})
		})
		return
	}

	if (!animate) {
		transitionsEnabled.value = false
		applySliderPosition(newPosition)
		requestAnimationFrame(() => {
			transitionsEnabled.value = true
		})
		return
	}

	animateSliderTo(newPosition)
}

function resetSliderPosition() {
	if (!sliderReady.value || currentActiveIndex.value === -1) {
		return
	}
	positionSlider(false)
}

function setActiveTab(index: number, isSubpage: boolean) {
	if (index !== currentActiveIndex.value) {
		colorChangeDelayed.value = sliderReady.value
	}
	currentActiveIndex.value = index
	subpageSelected.value = isSubpage

	if (index !== -1) {
		positionSlider()
	}
}

async function updateActiveTab() {
	await nextTick()
	const { index, isSubpage } = computeActiveIndex()
	setActiveTab(index, isSubpage)
}

function onNavigationClick(event: MouseEvent, index: number) {
	if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) {
		return
	}
	setActiveTab(index, false)
}

const initialActive = computeActiveIndex()
currentActiveIndex.value = initialActive.index
subpageSelected.value = initialActive.isSubpage

function runCollapseAnimation(el: Element, collapsing: boolean, done: () => void) {
	if (!props.animateCollapse || window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
		done()
		return
	}

	const element = el as HTMLElement
	const parentGap = element.parentElement
		? parseFloat(getComputedStyle(element.parentElement).rowGap) || 0
		: 0
	const expanded = { height: `${element.offsetHeight}px`, marginBottom: '0px', opacity: 1 }
	const collapsed = { height: '0px', marginBottom: `-${parentGap}px`, opacity: 0 }

	element.style.overflow = 'hidden'
	const animation = element.animate(collapsing ? [expanded, collapsed] : [collapsed, expanded], {
		duration: 200,
		easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
	})
	animation.onfinish = () => {
		element.style.overflow = ''
		done()
	}
}

function onCollapseEnter(el: Element, done: () => void) {
	runCollapseAnimation(el, false, done)
}

function onCollapseLeave(el: Element, done: () => void) {
	runCollapseAnimation(el, true, done)
}

let resizeObserver: ResizeObserver | undefined
let removeAfterEach: (() => void) | undefined

onMounted(() => {
	updateActiveTab()
	removeAfterEach = router.afterEach((_to, _from, failure) => {
		if (failure && props.mode === 'navigation') {
			updateActiveTab()
		}
	})
	resizeObserver = new ResizeObserver(resetSliderPosition)
	if (scrollContainer.value) {
		resizeObserver.observe(scrollContainer.value)
	}
})

onUnmounted(() => {
	resizeObserver?.disconnect()
	removeAfterEach?.()
})

watch(scrollContainer, (container, previousContainer) => {
	if (previousContainer) resizeObserver?.unobserve(previousContainer)
	if (container) resizeObserver?.observe(container)
})

watch(
	() => [route.path, route.query],
	() => {
		if (props.mode === 'navigation') {
			updateActiveTab()
		}
	},
)

watch(
	() => props.activeIndex,
	() => {
		if (props.mode === 'local') {
			updateActiveTab()
		}
	},
)

watch(
	() => props.links,
	async () => {
		await nextTick()
		updateActiveTab()
	},
	{ deep: true },
)
</script>

<style scoped>
.navtabs-transition {
	transition:
		left 200ms cubic-bezier(0.4, 0, 0.2, 1) v-bind(leftDelay),
		right 200ms cubic-bezier(0.4, 0, 0.2, 1) v-bind(rightDelay),
		top 200ms cubic-bezier(0.4, 0, 0.2, 1) v-bind(topDelay),
		bottom 200ms cubic-bezier(0.4, 0, 0.2, 1) v-bind(bottomDelay);
}

.tab-color {
	transition: color 150ms cubic-bezier(0.4, 0, 0.2, 1);
}

.tab-color-delayed .tab-color {
	transition-delay: 150ms;
}
</style>
