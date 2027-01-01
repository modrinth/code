<template>
	<span ref="modalAnchor" hidden />
	<Teleport :to="modalTarget">
		<div
			v-if="open"
			class="modal-root"
			:style="{
				'--modal-max-width': resolvedMaxWidth,
				'--modal-width': resolvedWidth,
				'--modal-mouse-x-offset': mouseXOffset,
				'--modal-mouse-y-offset': mouseYOffset,
			}"
			data-modal-root
			:data-modal-id="modalId"
			:data-modal-depth="stackDepth"
		>
			<div
				:class="{ shown: visible }"
				:style="{ zIndex: stackTauriZ }"
				class="tauri-overlay"
				data-tauri-drag-region
				@pointerdown="onTauriOverlayPointerDown"
				@click="onTauriOverlayClick"
			/>
			<div
				:class="[
					'modal-overlay',
					{
						shown: visible,
						noblur: effectiveNoblur,
					},
					computedFade,
				]"
				:style="{ zIndex: stackOverlayZ }"
				@click="() => (closeOnClickOutside && closable ? hide() : {})"
			/>
			<div
				class="modal-container"
				:class="{ shown: visible, 'mobile-sheet': mobileSheet }"
				:style="{ zIndex: stackContainerZ }"
			>
				<div
					ref="modalBodyRef"
					role="dialog"
					aria-modal="true"
					tabindex="-1"
					:aria-labelledby="hideHeader ? undefined : headerId"
					:aria-label="hideHeader ? header : undefined"
					class="modal-body flex flex-col bg-bg-raised rounded-2xl border border-surface-5 outline-none"
					:class="{ 'changing-stage': contentTransitioning, resizing }"
					:inert="contentTransitioning"
					:style="sheetDragStyle"
					v-bind="$attrs"
					@pointerdown="onSheetPointerDown"
					@pointermove="onSheetPointerMove"
					@pointerup="onSheetPointerUp"
					@pointercancel="onSheetPointerCancel"
				>
					<div v-if="mobileSheet" aria-hidden="true" class="sheet-handle" data-sheet-drag-handle />
					<div
						v-if="!hideHeader"
						data-tauri-drag-region
						class="grid grid-cols-[1fr_auto] items-center gap-4 p-6 border-0 border-b border-surface-5 max-w-full"
					>
						<div :id="headerId" class="flex text-wrap break-words items-center gap-3 min-w-0">
							<slot name="title">
								<span v-if="header" class="text-2xl font-semibold text-contrast">
									{{ header }}
								</span>
							</slot>
						</div>
						<div class="flex items-center gap-2">
							<slot name="header-actions" />
							<IconButton
								v-if="closable"
								v-tooltip="closeLabel"
								:label="closeLabel"
								:disabled="disableClose"
								@click="hide"
							>
								<XIcon aria-hidden="true" />
							</IconButton>
						</div>
					</div>

					<div v-if="props.mergeHeader && closable" class="absolute top-4 right-4 z-10">
						<IconButton
							v-tooltip="closeLabel"
							:label="closeLabel"
							type="quiet"
							:disabled="disableClose"
							@click="hide"
						>
							<XIcon aria-hidden="true" />
						</IconButton>
					</div>

					<div v-if="scrollable" class="relative flex-1 min-h-0 flex flex-col">
						<Transition
							enter-active-class="transition-all duration-200 ease-out"
							enter-from-class="opacity-0 max-h-0"
							enter-to-class="opacity-100 max-h-6"
							leave-active-class="transition-all duration-200 ease-in"
							leave-from-class="opacity-100 max-h-6"
							leave-to-class="opacity-0 max-h-0"
						>
							<div
								v-if="showTopFade"
								class="pointer-events-none absolute left-0 right-0 top-0 z-10 h-6 bg-gradient-to-b from-bg-raised to-transparent"
							/>
						</Transition>

						<div
							ref="scrollContainer"
							data-modal-content
							:class="[
								'flex-1 min-h-0 overflow-y-auto',
								props.noPadding ? '' : 'p-6',
								{ '!pb-1': $slots.actions && !actionsDivider && !props.noPadding },
								{ 'pt-12': props.mergeHeader && closable && !props.noPadding },
							]"
							:style="{ maxHeight: maxContentHeight }"
							@scroll="checkScrollState"
						>
							<slot
								>Something went wrong. We were unable to show you the content of this modal. Please
								contact support and explain what you were doing.</slot
							>
						</div>

						<Transition
							enter-active-class="transition-all duration-200 ease-out"
							enter-from-class="opacity-0 max-h-0"
							enter-to-class="opacity-100 max-h-6"
							leave-active-class="transition-all duration-200 ease-in"
							leave-from-class="opacity-100 max-h-6"
							leave-to-class="opacity-0 max-h-0"
						>
							<div
								v-if="showBottomFade"
								class="pointer-events-none absolute bottom-0 left-0 right-0 z-10 h-6 bg-gradient-to-t from-bg-raised to-transparent"
							/>
						</Transition>
					</div>

					<div
						v-else
						data-modal-content
						:class="[
							'min-h-0',
							props.noPadding ? '' : 'overflow-y-auto p-6',
							{ '!pb-1': $slots.actions && !actionsDivider && !props.noPadding },
							{ 'pt-12': props.mergeHeader && closable && !props.noPadding },
						]"
					>
						<slot />
					</div>

					<div
						v-if="$slots.actions"
						:class="{
							'pt-4 border-0 border-t border-surface-5': actionsDivider,
							'pt-3': !actionsDivider && !props.noPadding,
						}"
						class="p-4"
					>
						<slot name="actions" />
					</div>
				</div>
			</div>
		</div>
	</Teleport>
</template>

<script setup lang="ts">
import { XIcon } from '@modrinth/assets'
import { useEventListener, useMediaQuery, useResizeObserver } from '@vueuse/core'
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue'

import { IconButton } from '#ui/components/base/buttons'

import { useVIntl } from '../../composables/i18n'
import {
	getModalStackZBase,
	MODAL_CONTAINER_Z_OFFSET,
	MODAL_OVERLAY_Z_OFFSET,
	MODAL_TAURI_Z_OFFSET,
	useModalStack,
} from '../../composables/modal-stack'
import { useScrollIndicator } from '../../composables/scroll-indicator'
import { injectModalBehavior } from '../../providers'
import { commonMessages } from '../../utils/common-messages'

const { formatMessage } = useVIntl()

const modalBehavior = injectModalBehavior(null)
const {
	push: pushModal,
	pop: popModal,
	isTopmost: isTopmostModal,
	stackSize: modalStackSize,
} = useModalStack(getModalDocument)

const props = withDefaults(
	defineProps<{
		noblur?: boolean
		closable?: boolean
		/** @deprecated Use `fade="danger"` instead */
		danger?: boolean
		fade?: 'standard' | 'warning' | 'danger'
		closeOnEsc?: boolean
		/** Handles Escape in place of the default close action. */
		onEscape?: () => void
		closeOnClickOutside?: boolean
		warnOnClose?: boolean
		header?: string
		hideHeader?: boolean
		onHide?: () => void
		onAfterHide?: () => void
		onShow?: () => void
		onAfterShow?: () => void
		beforeHide?: () => boolean
		initialFocus?: () => HTMLElement | null
		mergeHeader?: boolean
		scrollable?: boolean
		maxContentHeight?: string
		/** Removes padding from the content area. Useful for edge-to-edge layouts. */
		noPadding?: boolean
		/** Max width for the modal (e.g., '460px', '600px'). Defaults to '60rem'. */
		maxWidth?: string
		/** Width for the modal body (e.g., '460px', '600px'). */
		width?: string
		animateResize?: boolean
		/** Disables all close actions (close button, ESC key, click outside). */
		disableClose?: boolean
		actionsDivider?: boolean
		/** Displays the modal as a full-width bottom sheet on small screens. */
		mobileSheet?: boolean
	}>(),
	{
		type: true,
		noblur: undefined,
		closable: true,
		danger: false,
		fade: undefined,
		closeOnClickOutside: true,
		closeOnEsc: true,
		warnOnClose: false,
		header: undefined,
		hideHeader: false,
		onHide: () => {},
		onAfterHide: () => {},
		onShow: () => {},
		onAfterShow: () => {},
		beforeHide: undefined,
		initialFocus: undefined,
		mergeHeader: false,
		// TODO: migrate all modals to use scrollable and remove this prop
		scrollable: false,
		maxContentHeight: '70vh',
		noPadding: false,
		maxWidth: undefined,
		width: undefined,
		animateResize: true,
		disableClose: false,
		actionsDivider: false,
		mobileSheet: false,
	},
)

const effectiveNoblur = computed(() => props.noblur ?? modalBehavior?.noblur.value ?? false)

const TAURI_DRAG_THRESHOLD_PX = 4
let tauriPointerScreen: { x: number; y: number } | null = null

function onTauriOverlayPointerDown(event: PointerEvent) {
	if (event.button !== 0) {
		return
	}
	tauriPointerScreen = { x: event.screenX, y: event.screenY }
}

function onTauriOverlayClick(event: MouseEvent) {
	const start = tauriPointerScreen
	tauriPointerScreen = null
	if (
		start &&
		Math.hypot(event.screenX - start.x, event.screenY - start.y) >= TAURI_DRAG_THRESHOLD_PX
	) {
		return
	}
	if (props.closeOnClickOutside && props.closable && !props.disableClose) {
		hide()
	}
}

const computedFade = computed(() => {
	if (props.fade) {
		return props.fade
	}
	if (props.danger) {
		return 'danger'
	}
	return 'standard'
})

const modalId = `modal-${Math.random().toString(36).slice(2, 9)}`
const headerId = `${modalId}-header`
const closeLabel = computed(() => formatMessage(commonMessages.closeButton))

const modalAnchor = ref<HTMLElement | null>(null)
const modalDocument = shallowRef<Document>()
const modalTarget = computed(
	() =>
		modalDocument.value?.body ??
		modalAnchor.value?.ownerDocument.body ??
		(typeof document !== 'undefined' ? document.body : 'body'),
)
function getModalDocument() {
	return modalDocument.value ?? document
}
function getModalWindow() {
	return getModalDocument().defaultView ?? window
}

const open = ref(false)
const visible = ref(false)
const stackDepth = ref(0)
const modalBodyRef = ref<HTMLElement | null>(null)
const contentTransitioning = ref(false)
const resizing = ref(false)
let contentTransitionRun = 0
let contentAnimations: Animation[] = []
const prefersReducedMotion = useMediaQuery('(prefers-reduced-motion: reduce)')
let previousHeight: number | undefined
let resizeAnimation: Animation | undefined

function resetResizeAnimation() {
	resizeAnimation?.cancel()
	resizeAnimation = undefined
	previousHeight = undefined
	resizing.value = false
}

watch([modalBodyRef, visible, () => props.animateResize, prefersReducedMotion], () => {
	if (!modalBodyRef.value || !visible.value || !props.animateResize || prefersReducedMotion.value) {
		resetResizeAnimation()
	}
})

useResizeObserver(modalBodyRef, ([entry]) => {
	if (!entry || resizeAnimation || contentTransitioning.value) return

	const height = entry.borderBoxSize[0]?.blockSize ?? modalBodyRef.value?.offsetHeight
	if (height === undefined) return

	const fromHeight = previousHeight
	previousHeight = height
	if (
		!visible.value ||
		!props.animateResize ||
		prefersReducedMotion.value ||
		fromHeight === undefined ||
		Math.abs(height - fromHeight) < 1
	) {
		return
	}

	const animation = entry.target.animate(
		[{ height: `${fromHeight}px` }, { height: `${height}px` }],
		{ duration: 200, easing: 'ease-in-out' },
	)
	resizing.value = true
	resizeAnimation = animation
	const finishResize = () => {
		if (resizeAnimation !== animation) return
		resizeAnimation = undefined
		resizing.value = false
	}
	animation.onfinish = finishResize
	animation.oncancel = finishResize
})

let previousFocusEl: Element | null = null
let hideTimeout: ReturnType<typeof setTimeout> | null = null
let showTimeout: ReturnType<typeof setTimeout> | undefined

const scrollContainer = ref<HTMLElement | null>(null)
const { showTopFade, showBottomFade, checkScrollState } = useScrollIndicator(scrollContainer)

const FOCUSABLE_SELECTOR =
	'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'

const inputModality = { keyboard: false }
if (typeof window !== 'undefined') {
	useEventListener(
		getModalWindow,
		'keydown',
		(event) => {
			if (event.metaKey || event.altKey || event.ctrlKey) {
				return
			}
			inputModality.keyboard = true
		},
		true,
	)
	useEventListener(
		getModalWindow,
		'pointerdown',
		() => {
			inputModality.keyboard = false
		},
		true,
	)
}

function getFocusableElements(): HTMLElement[] {
	if (!modalBodyRef.value) {
		return []
	}
	return Array.from(modalBodyRef.value.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
		(el) =>
			!el.closest('[inert]') &&
			(el.offsetWidth > 0 || el.offsetHeight > 0 || el.getClientRects().length > 0),
	)
}

function isFocusInsideModal() {
	return !!modalBodyRef.value?.contains(getModalDocument().activeElement)
}

function focusElement(el: HTMLElement) {
	el.focus({ preventScroll: true, focusVisible: inputModality.keyboard })
}

function focusModal() {
	const dialog = modalBodyRef.value
	if (!dialog) {
		return false
	}
	const initialFocus = props.initialFocus?.()
	if (initialFocus && dialog.contains(initialFocus)) {
		focusElement(initialFocus)
		if (isFocusInsideModal()) {
			return true
		}
	}

	if (inputModality.keyboard) {
		for (const el of getFocusableElements()) {
			focusElement(el)
			if (isFocusInsideModal()) {
				return true
			}
		}
	}

	focusElement(dialog)
	if (isFocusInsideModal()) {
		return true
	}

	for (const el of getFocusableElements()) {
		focusElement(el)
		if (isFocusInsideModal()) {
			return true
		}
	}

	return false
}

function scheduleFocus(attempt = 0) {
	if (focusModal() || attempt >= 10) {
		return
	}
	requestAnimationFrame(() => scheduleFocus(attempt + 1))
}

function nextRenderedModalDepth(): number {
	return Array.from(getModalDocument().querySelectorAll<HTMLElement>('[data-modal-root]'))
		.filter((root) => root.dataset.modalId !== modalId)
		.reduce((nextDepth, root) => {
			const depth = Number(root.dataset.modalDepth)
			return Number.isFinite(depth) ? Math.max(nextDepth, depth + 1) : nextDepth + 1
		}, 0)
}

function cancelContentTransition() {
	contentTransitionRun++
	for (const animation of contentAnimations) animation.cancel()
	contentAnimations = []
	contentTransitioning.value = false
}

async function transitionContent(update: () => void) {
	const body = modalBodyRef.value
	if (
		!body ||
		!visible.value ||
		getModalWindow().matchMedia('(prefers-reduced-motion: reduce)').matches
	) {
		update()
		await nextTick()
		checkScrollState()
		return
	}

	const run = ++contentTransitionRun
	const hadFocus = isFocusInsideModal()
	resetResizeAnimation()
	const before = { width: getComputedStyle(body).width, height: getComputedStyle(body).height }
	contentTransitioning.value = true
	const outgoing = Array.from(body.children, (element) =>
		element.animate([{ opacity: 1 }, { opacity: 0 }], {
			duration: 200,
			easing: 'ease-in',
			fill: 'both',
		}),
	)
	contentAnimations = outgoing
	await Promise.all(outgoing.map((animation) => animation.finished.catch(() => {})))
	if (run !== contentTransitionRun) return

	update()
	await nextTick()
	if (run !== contentTransitionRun) return
	for (const animation of outgoing) animation.cancel()
	const after = { width: getComputedStyle(body).width, height: getComputedStyle(body).height }
	const timing: KeyframeAnimationOptions = {
		duration: 200,
		easing: 'cubic-bezier(0.2, 0, 0, 1)',
		fill: 'both',
	}
	const incoming = Array.from(body.children, (element) => {
		const style = getComputedStyle(element)
		const layout = { width: style.width, height: style.height, flex: '0 0 auto' }
		return element.animate(
			[
				{ ...layout, opacity: 0 },
				{ ...layout, opacity: 1 },
			],
			timing,
		)
	})
	contentAnimations = [...incoming, body.animate([before, after], timing)]
	await Promise.all(contentAnimations.map((animation) => animation.finished.catch(() => {})))
	if (run !== contentTransitionRun) return

	contentTransitioning.value = false
	await nextTick()
	if (run !== contentTransitionRun) return
	for (const animation of contentAnimations) animation.cancel()
	contentAnimations = []
	checkScrollState()
	if (hadFocus && !isFocusInsideModal()) focusModal()
}

function show(event?: MouseEvent) {
	cancelContentTransition()
	clearModalTimers()
	modalDocument.value = modalAnchor.value?.ownerDocument ?? document
	props.onShow?.()
	const wasEmpty = modalStackSize() === 0
	stackDepth.value = Math.max(modalStackSize(), nextRenderedModalDepth())
	open.value = true
	previousFocusEl = getModalDocument().activeElement
	pushModal()
	if (wasEmpty) {
		modalBehavior?.onShow?.()
	}

	getModalDocument().body.style.overflow = 'hidden'
	getModalWindow().addEventListener('keydown', handleWindowKeyDown)
	getModalWindow().addEventListener('mousedown', updateMousePosition)
	getModalWindow().addEventListener('beforeunload', handleWindowClose)
	if (event) {
		updateMousePosition(event)
	} else {
		mouseX.value = Math.round(getModalWindow().innerWidth / 2)
		mouseY.value = Math.round(getModalWindow().innerHeight / 2)
	}
	showTimeout = setTimeout(() => {
		visible.value = true
		nextTick(() => {
			scheduleFocus()
			props.onAfterShow?.()
		})
	}, 50)
}

function hide(): boolean {
	if (props.disableClose || contentTransitioning.value) {
		return false
	}
	if (props.beforeHide?.() === false) {
		return false
	}
	props.onHide?.()
	resetMousePosition()
	stopModal()
	if (previousFocusEl instanceof HTMLElement) {
		previousFocusEl.focus()
	}
	previousFocusEl = null
	hideTimeout = setTimeout(() => {
		finishHide()
		nextTick(() => props.onAfterHide?.())
	}, 300)
	return true
}

function clearModalTimers() {
	clearTimeout(showTimeout)
	if (hideTimeout) clearTimeout(hideTimeout)
	showTimeout = undefined
	hideTimeout = null
}

function stopModal() {
	if (open.value && !hideTimeout) releaseModal()
	clearModalTimers()
	resetResizeAnimation()
	visible.value = false
}

function finishHide() {
	open.value = false
	previousFocusEl = null
	modalDocument.value = undefined
	hideTimeout = null
}

function releaseModal() {
	popModal()
	if (modalStackSize() === 0) {
		modalBehavior?.onHide?.()
		getModalDocument().body.style.overflow = ''
	}
	getModalWindow().removeEventListener('keydown', handleWindowKeyDown)
	getModalWindow().removeEventListener('mousedown', updateMousePosition)
	getModalWindow().removeEventListener('beforeunload', handleWindowClose)
}

function handleWindowClose() {
	if (props.beforeHide?.() === false) return
	const wasOpen = open.value && !hideTimeout
	stopModal()
	finishHide()
	if (wasOpen) props.onHide?.()
	nextTick(() => props.onAfterHide?.())
}

const SHEET_DRAG_START_PX = 6
const SHEET_DISMISS_DISTANCE_RATIO = 0.25
const SHEET_DISMISS_VELOCITY = 0.5
const SHEET_VELOCITY_WINDOW_MS = 100

const sheetDragOffset = ref<number | null>(null)
let sheetDrag: {
	pointerId: number
	startY: number
	lastY: number
	lastTime: number
	velocity: number
} | null = null

const sheetDragStyle = computed(() =>
	sheetDragOffset.value === null
		? undefined
		: { translate: `0 ${sheetDragOffset.value}px`, transition: 'none' },
)

function isSheetLayout() {
	return props.mobileSheet && getModalWindow().matchMedia('(max-width: 640px)').matches
}

function onSheetPointerDown(event: PointerEvent) {
	if (event.button !== 0 || !props.closable || props.disableClose || !isSheetLayout()) return
	if (!(event.target instanceof Element) || !event.target.closest('[data-sheet-drag-handle]')) {
		return
	}
	sheetDrag = {
		pointerId: event.pointerId,
		startY: event.clientY,
		lastY: event.clientY,
		lastTime: event.timeStamp,
		velocity: 0,
	}
}

function activeSheetDrag(event: PointerEvent) {
	return sheetDrag?.pointerId === event.pointerId ? sheetDrag : null
}

function endSheetDrag() {
	sheetDrag = null
	sheetDragOffset.value = null
}

function onSheetPointerMove(event: PointerEvent) {
	const drag = activeSheetDrag(event)
	if (!drag) return
	const offset = Math.max(0, event.clientY - drag.startY)
	if (sheetDragOffset.value === null) {
		if (offset < SHEET_DRAG_START_PX) return
		modalBodyRef.value?.setPointerCapture(event.pointerId)
	}
	const elapsed = event.timeStamp - drag.lastTime
	if (elapsed > 0) drag.velocity = (event.clientY - drag.lastY) / elapsed
	drag.lastY = event.clientY
	drag.lastTime = event.timeStamp
	sheetDragOffset.value = offset
}

function onSheetPointerUp(event: PointerEvent) {
	const drag = activeSheetDrag(event)
	if (!drag) return
	const velocity = event.timeStamp - drag.lastTime > SHEET_VELOCITY_WINDOW_MS ? 0 : drag.velocity
	const offset = sheetDragOffset.value ?? 0
	const height = modalBodyRef.value?.offsetHeight ?? 0
	endSheetDrag()
	if (offset > height * SHEET_DISMISS_DISTANCE_RATIO || velocity > SHEET_DISMISS_VELOCITY) {
		hide()
	}
}

function onSheetPointerCancel(event: PointerEvent) {
	if (activeSheetDrag(event)) endSheetDrag()
}

async function scrollToBottom(behavior: ScrollBehavior = 'smooth') {
	await nextTick()
	if (!scrollContainer.value) {
		return
	}

	scrollContainer.value.scrollTo({
		top: scrollContainer.value.scrollHeight,
		behavior,
	})
	requestAnimationFrame(checkScrollState)
}

defineExpose({
	show,
	hide,
	transitionContent,
	checkScrollState,
	scrollToBottom,
})

const mouseX = ref(0)
const mouseY = ref(0)

const stackZBase = computed(() => getModalStackZBase(stackDepth.value))
const stackOverlayZ = computed(() => stackZBase.value + MODAL_OVERLAY_Z_OFFSET)
const stackTauriZ = computed(() => stackZBase.value + MODAL_TAURI_Z_OFFSET)
const stackContainerZ = computed(() => stackZBase.value + MODAL_CONTAINER_Z_OFFSET)
const resolvedMaxWidth = computed(() => props.maxWidth ?? '60rem')
const resolvedWidth = computed(() => props.width ?? 'fit-content')
const mouseXOffset = computed(() => `calc((-50vw + ${mouseX.value}px) / 16)`)
const mouseYOffset = computed(() => `calc((-50vh + ${mouseY.value}px) / 16)`)

function updateMousePosition(event: { clientX: number; clientY: number }) {
	mouseX.value = event.clientX
	mouseY.value = event.clientY
}

function resetMousePosition() {
	mouseX.value = Math.round(getModalWindow().innerWidth / 2)
	mouseY.value = Math.round(getModalWindow().innerHeight / 2)
}

onUnmounted(() => {
	cancelContentTransition()
	stopModal()
	finishHide()
})

function handleWindowKeyDown(event: KeyboardEvent) {
	if (!isTopmostModal() || event.defaultPrevented) {
		return
	}

	if (event.key === 'Tab') {
		trapFocus(event)
		return
	}

	if (props.closeOnEsc && event.key === 'Escape' && props.closable) {
		if (!props.onEscape) {
			hide()
		} else if (
			!props.disableClose &&
			!contentTransitioning.value &&
			!event.repeat &&
			!event.isComposing
		) {
			event.preventDefault()
			props.onEscape()
		}
	}
}

function trapFocus(event: KeyboardEvent) {
	const dialog = modalBodyRef.value
	if (!dialog) {
		return
	}

	const focusable = getFocusableElements()
	if (focusable.length === 0) {
		event.preventDefault()
		focusElement(dialog)
		return
	}

	const first = focusable[0]
	const last = focusable[focusable.length - 1]
	const active = getModalDocument().activeElement
	const inside = dialog.contains(active)
	const beforeFirst = !!(active?.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING)
	const afterLast = !!(active?.compareDocumentPosition(last) & Node.DOCUMENT_POSITION_PRECEDING)

	if (!inside) {
		event.preventDefault()
		focusElement(event.shiftKey ? last : first)
		return
	}

	if (event.shiftKey && (active === first || active === dialog || beforeFirst)) {
		event.preventDefault()
		focusElement(last)
	} else if (!event.shiftKey && (active === last || afterLast)) {
		event.preventDefault()
		focusElement(first)
	}
}

defineOptions({
	inheritAttrs: false,
})
</script>

<style scoped>
.tauri-overlay {
	position: fixed;
	visibility: hidden;
	top: 0;
	left: 0;
	width: 100%;
	height: 100px;

	&.shown {
		opacity: 1;
		visibility: visible;
	}
}

.modal-overlay {
	position: fixed;
	inset: -5rem;
	opacity: 0;
	visibility: hidden;
	pointer-events: none;
	transition: all 0.2s ease-out;
	/*transform: translate( */
	/*    calc((-50vw + var(--_mouse-x, 50vw) * 1px) / 2), */
	/*    calc((-50vh + var(--_mouse-y, 50vh) * 1px) / 2) */
	/*  ) */
	/*  scaleX(0.8) scaleY(0.5); */
	border-radius: 180px;
	/*filter: blur(5px); */

	/* Fade variants */
	&.standard {
		background: linear-gradient(to bottom, rgba(29, 48, 43, 0.52) 0%, rgba(14, 21, 26, 0.95) 100%);
	}

	&.warning {
		background: linear-gradient(to bottom, rgba(48, 38, 29, 0.52) 0%, rgba(26, 20, 14, 0.95) 100%);
	}

	&.danger {
		background: linear-gradient(to bottom, rgba(43, 18, 26, 0.52) 0%, rgba(49, 10, 15, 0.95) 100%);
	}

	@media (prefers-reduced-motion) {
		transition: none !important;
	}

	&.shown {
		opacity: 1;
		visibility: visible;
		pointer-events: auto;
		backdrop-filter: blur(5px);
	}

	&.noblur {
		backdrop-filter: none;
		filter: none;
	}
}

.modrinth-parent__no-modal-blurs {
	.modal-overlay {
		backdrop-filter: none;
	}
}

.modal-container {
	position: fixed;
	top: 0;
	left: 0;
	width: 100%;
	height: 100%;
	display: flex;
	justify-content: center;
	align-items: center;
	visibility: hidden;
	pointer-events: none;
	transform: translate(var(--modal-mouse-x-offset), var(--modal-mouse-y-offset));
	transition: none;

	&.shown {
		visibility: visible;
		transform: translate(0, 0);
		transition: all 0.2s ease-out;

		> .modal-body {
			opacity: 1;
			visibility: visible;
			scale: 1;
		}
	}

	> .modal-body {
		position: fixed;
		box-shadow: 4px 4px 26px 10px rgba(0, 0, 0, 0.08);
		max-height: calc(100dvh - 6rem);
		max-width: min(var(--modal-max-width), calc(100vw - 6rem));
		overflow-y: hidden;
		overflow-x: hidden;
		width: var(--modal-width);
		pointer-events: auto;
		scale: 0.97;

		visibility: hidden;
		opacity: 0;
		transition:
			opacity 0.2s ease-in-out,
			visibility 0.2s ease-in-out,
			scale 0.2s ease-in-out;

		&.resizing {
			transition: none;

			[data-modal-content] {
				overflow-y: hidden;
			}
		}

		&.changing-stage {
			transition: none;

			& > * {
				opacity: 0;
			}
		}

		@media (prefers-reduced-motion) {
			transition: none !important;
		}

		@media screen and (max-width: 640px) {
			width: calc(100% - 2 * var(--gap-lg));
			max-height: calc(100% - 2 * var(--gap-lg));
			max-width: min(var(--modal-max-width), calc(100% - 2 * var(--gap-lg)));
		}
	}
}

.sheet-handle {
	display: none;
}

@media screen and (max-width: 640px) {
	.modal-container.mobile-sheet,
	.modal-container.mobile-sheet.shown {
		transform: none;
	}

	.modal-container.mobile-sheet > .modal-body {
		top: 2.5rem;
		right: 0;
		bottom: 0;
		left: 0;
		width: 100%;
		max-width: 100%;
		max-height: none;
		padding-bottom: env(safe-area-inset-bottom);
		border-bottom-width: 0;
		border-radius: 20px 20px 0 0;
		scale: 1;
		translate: 0 100%;
		transition:
			translate 0.3s cubic-bezier(0.32, 0.72, 0, 1),
			opacity 0.2s ease-in-out,
			visibility 0.3s ease-in-out;

		> [data-modal-content] {
			display: flex;
			flex: 1 1 auto;
			flex-direction: column;
		}

		> .sheet-handle {
			display: block;
			flex-shrink: 0;
			width: 2.25rem;
			height: 0.25rem;
			margin: 0.5rem auto 0;
			border-radius: 0.25rem;
			background: var(--surface-5);
			touch-action: none;
		}
	}

	.modal-container.mobile-sheet.shown > .modal-body {
		translate: 0 0;
	}
}
</style>
