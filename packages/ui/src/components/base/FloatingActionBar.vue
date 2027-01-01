<script setup lang="ts">
import { XIcon } from '@modrinth/assets'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'

import { defineMessages, useVIntl } from '../../composables/i18n'
import {
	getModalStackZBase,
	MODAL_CONTAINER_Z_OFFSET,
	useModalStack,
} from '../../composables/modal-stack'
import { injectPageContext } from '../../providers'
import { commonMessages } from '../../utils/common-messages'
import { Button } from './buttons'
import FloatingActionBarDivider from './FloatingActionBarDivider.vue'

const visibleFloatingActionBars = new Set<symbol>()

function updateFloatingActionBarBodyClass() {
	if (typeof document === 'undefined') return

	document.body.classList.toggle('floating-action-bar-shown', visibleFloatingActionBars.size > 0)
}

const props = withDefaults(
	defineProps<{
		shown: boolean
		ariaLabel?: string
		belowModal?: boolean
		hideWhenModalOpen?: boolean
		inline?: boolean
		selectedCount?: number
		selectedLabel?: string
		clearDisabled?: boolean
	}>(),
	{
		belowModal: true,
		selectedCount: undefined,
		selectedLabel: undefined,
	},
)

const emit = defineEmits<{
	clear: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	selectedCount: {
		id: 'content.selection-bar.selected-count-simple',
		defaultMessage: '{count, number} selected',
	},
})

const hasSelection = computed(
	() => props.selectedCount !== undefined || props.selectedLabel !== undefined,
)
const selectionText = computed(
	() =>
		props.selectedLabel ?? formatMessage(messages.selectedCount, { count: props.selectedCount }),
)
const clearLabel = computed(() => formatMessage(commonMessages.clearButton))

const INTERCOM_BUBBLE_GAP = 8

const barEl = ref<HTMLElement | null>(null)
const toolbarEl = ref<HTMLElement | null>(null)
const compact = ref(false)
const attentionRequested = ref(false)

const { stackCount } = useModalStack()
const pageContext = injectPageContext(null)
const shown = computed(() => props.shown && (!props.hideWhenModalOpen || stackCount.value === 0))
const floatingActionBarId = Symbol('floating-action-bar')
const intercomBubbleClearanceRequestId = Symbol('floating-action-bar')
const BELOW_MODAL_Z_OFFSET = 8
const zIndex = computed(() => {
	if (props.belowModal || stackCount.value === 0) {
		return getModalStackZBase(stackCount.value) + BELOW_MODAL_Z_OFFSET
	}

	return getModalStackZBase(stackCount.value - 1) + MODAL_CONTAINER_Z_OFFSET + 1
})
const leftOffset = computed(() =>
	stackCount.value > 0
		? '0px'
		: (pageContext?.floatingActionBarOffsets?.left.value ?? 'var(--left-bar-width, 0px)'),
)
const rightOffset = computed(() =>
	stackCount.value > 0
		? '0px'
		: (pageContext?.floatingActionBarOffsets?.right.value ?? 'var(--right-bar-width, 0px)'),
)
const barStyle = computed(() => ({
	zIndex: zIndex.value,
	'--floating-action-bar-left-offset': leftOffset.value,
	'--floating-action-bar-right-offset': rightOffset.value,
}))

function checkCompact() {
	const el = toolbarEl.value
	if (!el) return

	const parent = el.parentElement!
	const clone = el.cloneNode(true) as HTMLElement
	clone.classList.remove('bar-compact')
	clone.style.position = 'absolute'
	clone.style.visibility = 'hidden'
	clone.style.pointerEvents = 'none'
	clone.style.width = 'max-content'
	clone.style.minWidth = '0'
	clone.style.maxWidth = 'none'

	parent.appendChild(clone)
	const labelledWidth = clone.getBoundingClientRect().width
	clone.remove()

	compact.value = labelledWidth > getAvailableWidth(el, parent)
}

function getAvailableWidth(el: HTMLElement, parent: HTMLElement) {
	const view = el.ownerDocument.defaultView ?? window
	const parentStyle = view.getComputedStyle(parent)
	const parentWidth =
		parent.clientWidth -
		Number.parseFloat(parentStyle.paddingLeft) -
		Number.parseFloat(parentStyle.paddingRight)
	const maxWidth = view.getComputedStyle(el).maxWidth

	if (maxWidth.endsWith('%')) return (parentWidth * Number.parseFloat(maxWidth)) / 100
	if (maxWidth.endsWith('px')) return Math.min(parentWidth, Number.parseFloat(maxWidth))
	return parentWidth
}

function clearIntercomBubbleClearance() {
	pageContext?.intercomBubble?.requestVerticalClearance(intercomBubbleClearanceRequestId, null)
}

function updateIntercomBubbleClearance() {
	const intercomBubble = pageContext?.intercomBubble
	if (!intercomBubble) return

	if (
		typeof window === 'undefined' ||
		props.inline ||
		!shown.value ||
		stackCount.value > 0 ||
		!barEl.value ||
		!toolbarEl.value
	) {
		clearIntercomBubbleClearance()
		return
	}

	const barRect = barEl.value.getBoundingClientRect()
	const toolbarRight = barRect.left + toolbarEl.value.offsetLeft + toolbarEl.value.offsetWidth
	const bubbleLeft =
		window.innerWidth - intercomBubble.horizontalPadding.value - intercomBubble.width.value

	if (toolbarRight + INTERCOM_BUBBLE_GAP <= bubbleLeft) {
		clearIntercomBubbleClearance()
		return
	}

	const barStyle = window.getComputedStyle(barEl.value)
	const bottomOffset = Number.parseFloat(barStyle.bottom) || 0
	intercomBubble.requestVerticalClearance(
		intercomBubbleClearanceRequestId,
		Math.ceil(bottomOffset + barEl.value.offsetHeight + INTERCOM_BUBBLE_GAP),
	)
}

function updateBodyState(isShown = shown.value) {
	if (typeof document === 'undefined') return

	if (isShown && !props.inline) {
		visibleFloatingActionBars.add(floatingActionBarId)
	} else {
		visibleFloatingActionBars.delete(floatingActionBarId)
	}

	updateFloatingActionBarBodyClass()
	if (!isShown) {
		clearIntercomBubbleClearance()
	}
}

let observer: ResizeObserver | null = null
let updateFrame: number | null = null

function scheduleIntercomBubbleClearanceUpdate() {
	if (typeof window === 'undefined') return
	if (updateFrame !== null) {
		window.cancelAnimationFrame(updateFrame)
	}

	updateFrame = window.requestAnimationFrame(() => {
		updateFrame = null
		updateIntercomBubbleClearance()
	})
}

watch(
	toolbarEl,
	(el) => {
		observer?.disconnect()
		if (!el) return
		observer = new ResizeObserver(() => {
			checkCompact()
			scheduleIntercomBubbleClearanceUpdate()
		})
		observer.observe(el.parentElement!)
		observer.observe(el)
		checkCompact()
		scheduleIntercomBubbleClearanceUpdate()
	},
	{ immediate: true },
)

watch(
	[shown, () => props.inline],
	async (isShown) => {
		await nextTick()
		updateBodyState(isShown[0])
		scheduleIntercomBubbleClearanceUpdate()
	},
	{ immediate: true },
)

watch(
	[
		shown,
		leftOffset,
		rightOffset,
		stackCount,
		() => pageContext?.intercomBubble?.horizontalPadding.value,
		() => pageContext?.intercomBubble?.width.value,
	],
	() => scheduleIntercomBubbleClearanceUpdate(),
	{ immediate: true },
)

onMounted(() => {
	window.addEventListener('resize', scheduleIntercomBubbleClearanceUpdate)
	scheduleIntercomBubbleClearanceUpdate()
})

onUnmounted(() => {
	observer?.disconnect()
	window.removeEventListener('resize', scheduleIntercomBubbleClearanceUpdate)
	if (updateFrame !== null) {
		window.cancelAnimationFrame(updateFrame)
	}
	clearIntercomBubbleClearance()
	visibleFloatingActionBars.delete(floatingActionBarId)
	if (typeof document === 'undefined') return
	updateFloatingActionBarBodyClass()
})

async function nudge(): Promise<void> {
	attentionRequested.value = false
	await nextTick()
	attentionRequested.value = true
}

defineExpose({ nudge })
defineOptions({
	inheritAttrs: false,
})
</script>

<template>
	<Teleport to="body" :disabled="inline">
		<Transition name="floating-action-bar" appear>
			<div
				v-if="shown"
				v-bind="$attrs"
				ref="barEl"
				class="floating-action-bar drop-shadow-2xl"
				:class="
					inline ? 'floating-action-bar--inline z-10' : 'pointer-events-none fixed bottom-0 p-4'
				"
				:style="inline ? undefined : barStyle"
				aria-live="polite"
			>
				<div
					ref="toolbarEl"
					role="toolbar"
					:aria-label="ariaLabel"
					class="pointer-events-auto relative overflow-clip flex items-center gap-1.5 rounded-[20px] bg-surface-3 border border-surface-5 px-3 py-2.5 shadow-[0px_1px_3px_0px_rgba(0,0,0,0.3),0px_6px_10px_0px_rgba(0,0,0,0.15)]"
					:class="[
						{
							'bar-compact': compact,
							'floating-action-bar-attention': attentionRequested,
						},
						inline ? 'w-full' : 'mx-auto w-fit min-w-[min(560px,100%)] max-w-full md:max-w-[75%]',
					]"
					@animationend="attentionRequested = false"
				>
					<div v-if="hasSelection" class="flex min-w-0 items-center gap-0.5">
						<slot name="selection-prefix" />
						<span class="px-4 py-2.5 text-base font-semibold tabular-nums text-contrast">
							{{ selectionText }}
						</span>
						<FloatingActionBarDivider />
						<Button
							v-tooltip="compact ? clearLabel : undefined"
							:aria-label="clearLabel"
							type="quiet"
							:disabled="clearDisabled"
							@click="emit('clear')"
						>
							<XIcon class="hidden cq-show-icon" aria-hidden="true" />
							<span class="bar-label">{{ clearLabel }}</span>
						</Button>
					</div>
					<slot />
				</div>
			</div>
		</Transition>
	</Teleport>
</template>

<style scoped>
.floating-action-bar {
	left: var(--floating-action-bar-left-offset, var(--left-bar-width, 0px));
	right: var(--floating-action-bar-right-offset, var(--right-bar-width, 0px));
	transition: bottom 0.25s ease-in-out;
}

.floating-action-bar--inline {
	left: auto;
	right: auto;
}

.floating-action-bar-attention {
	animation: floating-action-bar-attention 300ms ease-in-out;
}

@keyframes floating-action-bar-attention {
	0%,
	100% {
		transform: translateX(0);
	}
	25% {
		transform: translateX(-0.4rem);
	}
	50% {
		transform: translateX(0.4rem);
	}
	75% {
		transform: translateX(-0.2rem);
	}
}

.floating-action-bar-enter-active {
	transition:
		transform 0.25s cubic-bezier(0.15, 1.4, 0.64, 0.96),
		opacity 0.25s cubic-bezier(0.15, 1.4, 0.64, 0.96);
}

.floating-action-bar-leave-active {
	transition:
		transform 0.25s ease,
		opacity 0.25s ease;
}

.floating-action-bar-enter-from {
	transform: scale(0.5) translateY(10rem);
	opacity: 0;
}

.floating-action-bar-leave-to {
	transform: scale(0.96) translateY(0.25rem);
	opacity: 0;
}

@media (any-hover: none) and (max-width: 640px) {
	.floating-action-bar:not(.floating-action-bar--inline) {
		bottom: var(--size-mobile-navbar-height);
	}

	.expanded-mobile-nav .floating-action-bar:not(.floating-action-bar--inline) {
		bottom: var(--size-mobile-navbar-height-expanded);
	}
}

@media (prefers-reduced-motion: reduce) {
	.floating-action-bar-attention {
		animation: none;
	}
}
</style>

<style>
.bar-compact .bar-label {
	display: none;
}

.bar-compact .cq-show-icon {
	display: block;
}
</style>
