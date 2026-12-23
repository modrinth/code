import type { CSSProperties, Ref } from 'vue'
import { nextTick, onUnmounted, ref, watch } from 'vue'

import { dismissTooltip } from '../providers/tooltip'

export type AnchoredTeleportPlacement =
	| 'bottom-start'
	| 'bottom-end'
	| 'bottom-center'
	| 'top-start'
	| 'top-end'
	| 'top-center'
	| 'right-start'
	| 'right-end'
	| 'left-start'
	| 'left-end'
export type AnchoredTeleportSide = 'top' | 'right' | 'bottom' | 'left'

export interface AnchoredTeleportAnchor {
	getBoundingClientRect(): DOMRect
}

const viewportPadding = 8
const anchorPadding = 18
const defaultDistance = ref(8)
const defaultAlignOffset = ref(0)
const defaultArrowAnchor = ref<HTMLElement | null>(null)

export function pointAnchor(x: number, y: number): AnchoredTeleportAnchor {
	const rect = new DOMRect(x, y, 0, 0)
	return { getBoundingClientRect: () => rect }
}

export function useAnchoredTeleport(
	trigger: Readonly<Ref<AnchoredTeleportAnchor | null>>,
	panel: Readonly<Ref<HTMLElement | null>>,
	placement: Readonly<Ref<AnchoredTeleportPlacement>>,
	distance: Readonly<Ref<number>> = defaultDistance,
	alignOffset: Readonly<Ref<number>> = defaultAlignOffset,
	arrowAnchor: Readonly<Ref<HTMLElement | null>> = defaultArrowAnchor,
) {
	const isOpen = ref(false)
	const panelStyle = ref<CSSProperties>({
		top: '0px',
		left: '0px',
		visibility: 'hidden',
	})
	const anchorStyle = ref<CSSProperties>({})
	const resolvedSide = ref<AnchoredTeleportSide>('bottom')
	const expandOrigin = ref('top center')

	let resizeObserver: ResizeObserver | undefined
	let listenerDocument: Document | undefined
	function ownerWindow() {
		return panel.value?.ownerDocument.defaultView ?? window
	}

	function updatePosition() {
		if (!isOpen.value || !trigger.value || !panel.value) return

		const triggerRect = trigger.value.getBoundingClientRect()
		const scrollRegion =
			panel.value.querySelector<HTMLElement>('[data-anchored-scroll-region]') ?? panel.value
		const panelRect = { width: panel.value.offsetWidth, height: scrollRegion.scrollHeight }
		const offset = distance.value
		const alignsEnd = placement.value.endsWith('end')
		const alignsCenter = placement.value.endsWith('center')
		const isHorizontal = placement.value.startsWith('right') || placement.value.startsWith('left')
		let idealTop: number
		let idealLeft: number
		let maxHeight: number | undefined

		if (isHorizontal) {
			const prefersRight = placement.value.startsWith('right')
			const spaceRight = ownerWindow().innerWidth - triggerRect.right - viewportPadding
			const spaceLeft = triggerRect.left - viewportPadding
			const opensRight = prefersRight
				? panelRect.width + offset <= spaceRight || spaceRight > spaceLeft
				: panelRect.width + offset > spaceLeft && spaceRight > spaceLeft

			resolvedSide.value = opensRight ? 'right' : 'left'
			idealTop =
				(alignsEnd ? triggerRect.bottom - panelRect.height : triggerRect.top) + alignOffset.value
			idealLeft = opensRight
				? triggerRect.right + offset
				: triggerRect.left - panelRect.width - offset
		} else {
			const prefersTop = placement.value.startsWith('top')
			const spaceBelow = ownerWindow().innerHeight - triggerRect.bottom - viewportPadding
			const spaceAbove = triggerRect.top - viewportPadding
			const opensAbove = prefersTop
				? panelRect.height + offset <= spaceAbove || spaceAbove > spaceBelow
				: panelRect.height + offset > spaceBelow && spaceAbove > spaceBelow

			resolvedSide.value = opensAbove ? 'top' : 'bottom'
			const availableHeight = opensAbove ? spaceAbove : spaceBelow
			if (panelRect.height + offset > availableHeight) {
				maxHeight = Math.max(0, availableHeight - offset)
			}
			idealTop = opensAbove
				? triggerRect.top - (maxHeight ?? panelRect.height) - offset
				: triggerRect.bottom + offset
			if (alignsCenter) {
				const centered = triggerRect.left + triggerRect.width / 2 - panelRect.width / 2
				if (centered < viewportPadding) {
					idealLeft = triggerRect.left
				} else if (centered + panelRect.width > ownerWindow().innerWidth - viewportPadding) {
					idealLeft = triggerRect.right - panelRect.width
				} else {
					idealLeft = centered
				}
			} else {
				idealLeft =
					(alignsEnd ? triggerRect.right - panelRect.width : triggerRect.left) + alignOffset.value
			}
		}

		const effectiveHeight = maxHeight ?? panelRect.height
		const maxTop = Math.max(
			viewportPadding,
			ownerWindow().innerHeight - effectiveHeight - viewportPadding,
		)
		const maxLeft = Math.max(
			viewportPadding,
			ownerWindow().innerWidth - panelRect.width - viewportPadding,
		)
		const panelTop = Math.min(Math.max(idealTop, viewportPadding), maxTop)
		const panelLeft = Math.min(Math.max(idealLeft, viewportPadding), maxLeft)
		const originY = triggerRect.top + triggerRect.height / 2 - panelTop
		const originX = isHorizontal
			? (resolvedSide.value === 'right' ? triggerRect.right : triggerRect.left) - panelLeft
			: triggerRect.left + triggerRect.width / 2 - panelLeft

		const arrowRect = arrowAnchor.value?.getBoundingClientRect()
		const anchorRect = arrowRect ?? triggerRect
		const anchorCenter = isHorizontal
			? anchorRect.top + anchorRect.height / 2 - panelTop
			: anchorRect.left + anchorRect.width / 2 - panelLeft
		const anchorLength = isHorizontal ? panelRect.height : panelRect.width
		const anchorPosition = Math.min(
			Math.max(anchorCenter, anchorPadding),
			Math.max(anchorPadding, anchorLength - anchorPadding),
		)
		const expandX = arrowRect && !isHorizontal ? anchorPosition : originX
		const expandY = arrowRect && isHorizontal ? anchorPosition : originY
		expandOrigin.value = `${expandX}px ${expandY}px`

		panelStyle.value = {
			top: `${panelTop}px`,
			left: `${panelLeft}px`,
			visibility: 'visible',
			...(maxHeight !== undefined ? { maxHeight: `${maxHeight}px` } : {}),
		}
		anchorStyle.value = isHorizontal
			? { top: `${anchorPosition}px` }
			: { left: `${anchorPosition}px` }
	}

	function triggerElement() {
		return trigger.value instanceof HTMLElement ? trigger.value : null
	}

	function handlePointerDown(event: PointerEvent) {
		const target = event.target as Node | null
		if (!target || triggerElement()?.contains(target) || panel.value?.contains(target)) return
		if (panel.value?.ownerDocument.getElementById('teleports')?.contains(target)) return
		close()
	}

	function handleWindowClose() {
		close()
	}

	function observePositionTargets() {
		const element = triggerElement()
		if (element) resizeObserver?.observe(element)
		if (panel.value) resizeObserver?.observe(panel.value)
		if (arrowAnchor.value) resizeObserver?.observe(arrowAnchor.value)
	}

	function addListeners() {
		listenerDocument = panel.value?.ownerDocument ?? document
		listenerDocument.addEventListener('pointerdown', handlePointerDown)
		listenerDocument.defaultView?.addEventListener('resize', updatePosition)
		listenerDocument.defaultView?.addEventListener('beforeunload', handleWindowClose)
		listenerDocument.defaultView?.addEventListener('scroll', updatePosition, true)

		resizeObserver = new ResizeObserver(updatePosition)
		observePositionTargets()
	}

	function removeListeners() {
		listenerDocument?.removeEventListener('pointerdown', handlePointerDown)
		listenerDocument?.defaultView?.removeEventListener('resize', updatePosition)
		listenerDocument?.defaultView?.removeEventListener('beforeunload', handleWindowClose)
		listenerDocument?.defaultView?.removeEventListener('scroll', updatePosition, true)
		resizeObserver?.disconnect()
		resizeObserver = undefined
		listenerDocument = undefined
	}

	async function open() {
		if (isOpen.value) return
		dismissTooltip()
		panelStyle.value = { top: '0px', left: '0px', visibility: 'hidden' }
		isOpen.value = true
		await nextTick()
		updatePosition()
		addListeners()
	}

	function close(restoreFocus = false) {
		if (!isOpen.value) return
		isOpen.value = false
		removeListeners()
		if (!restoreFocus) return
		const closingPanel = panel.value
		nextTick(() => {
			const element = triggerElement()
			if (!element) return
			const active = element.ownerDocument.activeElement
			if (active && active !== element.ownerDocument.body && !closingPanel?.contains(active)) return
			element.focus()
		})
	}

	watch([placement, distance, alignOffset, trigger], updatePosition)
	watch([panel, arrowAnchor], () => {
		if (!isOpen.value) return
		resizeObserver?.disconnect()
		observePositionTargets()
		updatePosition()
	})

	onUnmounted(removeListeners)

	return {
		isOpen,
		panelStyle,
		anchorStyle,
		resolvedSide,
		expandOrigin,
		open,
		close,
		updatePosition,
	}
}
