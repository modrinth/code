export type Direction = 'up' | 'down' | 'left' | 'right'

const FOCUSABLE_SELECTOR = [
	'a[href]:not([tabindex="-1"])',
	'button:not([disabled]):not([tabindex="-1"])',
	'input:not([disabled]):not([tabindex="-1"])',
	'select:not([disabled]):not([tabindex="-1"])',
	'textarea:not([disabled]):not([tabindex="-1"])',
	'summary',
	'[role="tab"]:not([disabled])',
	'[tabindex]:not([tabindex="-1"])',
].join(',')

const EDGE_TOLERANCE = 4
const CROSS_GAP_WEIGHT = 3
const ALIGNMENT_WEIGHT = 0.1

function getFocusableElements(scope: Element) {
	return Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter((element) => {
		const rect = element.getBoundingClientRect()
		return (
			rect.width > 0 &&
			rect.height > 0 &&
			!element.closest('[inert]') &&
			element.checkVisibility({ visibilityProperty: true })
		)
	})
}

function intersects(a: DOMRect, b: DOMRect) {
	return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

function contains(outer: DOMRect, inner: DOMRect) {
	return (
		outer.width * outer.height > inner.width * inner.height &&
		outer.left <= inner.left + 1 &&
		outer.top <= inner.top + 1 &&
		outer.right >= inner.right - 1 &&
		outer.bottom >= inner.bottom - 1
	)
}

/** Whether an element is hidden by a container that `from` is not inside of, and so can't scroll. */
function isClipped(element: HTMLElement, from: Element | null) {
	const rect = element.getBoundingClientRect()
	for (let parent = element.parentElement; parent; parent = parent.parentElement) {
		if (from && parent.contains(from)) return false
		if (
			getComputedStyle(parent).overflow !== 'visible' &&
			!intersects(rect, parent.getBoundingClientRect())
		) {
			return true
		}
	}
	return false
}

/** Scores a candidate, where lower is closer. Returns null when it isn't in the given direction. */
function getScore(from: DOMRect, to: DOMRect, direction: Direction) {
	// Controls inside a focusable card are entered with right and left again with left.
	if (contains(from, to)) {
		return direction === 'right' ? to.left - from.left + to.top - from.top : null
	}
	if (contains(to, from)) return direction === 'left' ? from.left - to.left : null

	const distance = {
		up: from.top - to.bottom,
		down: to.top - from.bottom,
		left: from.left - to.right,
		right: to.left - from.right,
	}[direction]
	if (distance < -EDGE_TOLERANCE) return null

	const vertical = direction === 'up' || direction === 'down'
	const crossGap = vertical
		? Math.max(0, to.left - from.right, from.left - to.right)
		: Math.max(0, to.top - from.bottom, from.top - to.bottom)
	const misalignment = vertical ? Math.abs(to.left - from.left) : Math.abs(to.top - from.top)

	return Math.max(0, distance) + crossGap * CROSS_GAP_WEIGHT + misalignment * ALIGNMENT_WEIGHT
}

export function isFocusable(element: Element | null) {
	return !!element?.matches(FOCUSABLE_SELECTOR)
}

export function findInitialFocus(scope: Element) {
	const viewport = new DOMRect(0, 0, window.innerWidth, window.innerHeight)
	return (
		getFocusableElements(scope).find(
			(element) =>
				intersects(element.getBoundingClientRect(), viewport) && !isClipped(element, null),
		) ?? null
	)
}

export function findNextFocus(scope: Element, from: Element, direction: Direction) {
	const fromRect = from.getBoundingClientRect()
	const candidates = getFocusableElements(scope)
		.filter((element) => element !== from)
		.map((element) => ({
			element,
			score: getScore(fromRect, element.getBoundingClientRect(), direction),
		}))
		.filter((candidate): candidate is { element: HTMLElement; score: number } => {
			return candidate.score !== null
		})
		.sort((a, b) => a.score - b.score)

	return candidates.find(({ element }) => !isClipped(element, from))?.element ?? null
}
