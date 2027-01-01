import { onScopeDispose, type Ref, shallowRef } from 'vue'

export type DragGatherPoint = { x: number; y: number }

export type DragGatherRect = { left: number; top: number; width: number; height: number }

export interface DragGatherItem<T> {
	key: string
	data: T
	rect: DragGatherRect
}

export interface DragGatherEntry<T> {
	key: string
	data: T
	element: HTMLElement | null | undefined
}

export interface DragGatherSelection<T> {
	source: HTMLElement | null | undefined
	entries: DragGatherEntry<T>[]
}

export interface UseDragGatherOptions {
	ownerWindow?: () => Window
	preview?: Ref<HTMLElement | null | undefined>
}

export const DRAG_GATHER_DURATION = 500

export function useDragGather<T>(options: UseDragGatherOptions = {}) {
	const items = shallowRef<DragGatherItem<T>[]>([])
	const target = shallowRef<DragGatherPoint>({ x: 0, y: 0 })
	const isGathering = shallowRef(false)
	let anchorOffset: DragGatherPoint = { x: 0, y: 0 }
	let anchorSize = { width: 0, height: 0 }
	let lastPointer: DragGatherPoint = { x: 0, y: 0 }
	let cleanupTimer: ReturnType<typeof setTimeout> | undefined
	let alignFrame: { id: number; window: Window } | undefined

	function clearCleanupTimer() {
		if (cleanupTimer === undefined) return
		clearTimeout(cleanupTimer)
		cleanupTimer = undefined
	}

	function cancelAlignFrame() {
		if (alignFrame === undefined) return
		alignFrame.window.cancelAnimationFrame(alignFrame.id)
		alignFrame = undefined
	}

	function clear() {
		clearCleanupTimer()
		cancelAlignFrame()
		items.value = []
		anchorOffset = { x: 0, y: 0 }
		anchorSize = { width: 0, height: 0 }
		isGathering.value = false
	}

	function updateTarget(pointer: DragGatherPoint) {
		lastPointer = pointer
		const preview = options.preview?.value
		const width = options.preview ? (preview?.offsetWidth ?? 0) : anchorSize.width
		const height = options.preview ? (preview?.offsetHeight ?? 0) : anchorSize.height
		target.value = {
			x: pointer.x + anchorOffset.x + width / 2,
			y: pointer.y + anchorOffset.y + height / 2,
		}
	}

	function start(
		pointer: DragGatherPoint,
		resolve: () => DragGatherSelection<T> | null | undefined,
	) {
		clear()
		const ownerWindow = options.ownerWindow?.() ?? window
		if (ownerWindow.matchMedia('(prefers-reduced-motion: reduce)').matches) return

		const selection = resolve()
		if (!selection) return

		const sourceRect = selection.source?.getBoundingClientRect()
		if (sourceRect) {
			anchorOffset = { x: sourceRect.left - pointer.x, y: sourceRect.top - pointer.y }
			anchorSize = { width: sourceRect.width, height: sourceRect.height }
		}

		items.value = selection.entries.flatMap(({ key, data, element }) => {
			if (!element || element.getClientRects().length === 0) return []
			const rect = element.getBoundingClientRect()
			return [
				{
					key,
					data,
					rect: { left: rect.left, top: rect.top, width: rect.width, height: rect.height },
				},
			]
		})
		updateTarget(pointer)
		isGathering.value = items.value.length > 0
		if (isGathering.value) {
			alignFrame = {
				id: ownerWindow.requestAnimationFrame(() => {
					alignFrame = undefined
					updateTarget(lastPointer)
				}),
				window: ownerWindow,
			}
		}
	}

	function finish() {
		isGathering.value = false
		clearCleanupTimer()
		cleanupTimer = setTimeout(() => {
			items.value = []
			cleanupTimer = undefined
		}, 400)
	}

	onScopeDispose(() => {
		clearCleanupTimer()
		cancelAlignFrame()
	})

	return { items, target, isGathering, start, updateTarget, clear, finish }
}
