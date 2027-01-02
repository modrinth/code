export type Direction = 'ArrowUp' | 'ArrowDown' | 'ArrowLeft' | 'ArrowRight'

const FOCUSABLE_SELECTOR =
	':is(a[href], button:enabled, input:enabled, select:enabled, textarea:enabled, summary, [tabindex]):not([tabindex="-1"]), [role="tab"]:enabled'

const EDGE_TOLERANCE = 4
const CROSS_GAP_WEIGHT = 3
const ALIGNMENT_WEIGHT = 0.1

function getFocusableElements(scope: Element) {
	return Array.from(scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
		(element) =>
			!element.closest('[inert]') && element.checkVisibility({ visibilityProperty: true }),
	)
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

/** Whether an element is scrolled or clipped out of view by a container that `from` is outside of. */
function isClipped(element: HTMLElement, from?: Element) {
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

/** Scores a candidate, where lower is closer. Infinite when it isn't in the given direction. */
function getScore(from: DOMRect, to: DOMRect, direction: Direction) {
	// Controls inside a focusable card are entered with right and left again with left.
	if (contains(from, to)) {
		return direction === 'ArrowRight' ? to.left - from.left + to.top - from.top : Infinity
	}
	if (contains(to, from)) return direction === 'ArrowLeft' ? from.left - to.left : Infinity

	const distance = {
		ArrowUp: from.top - to.bottom,
		ArrowDown: to.top - from.bottom,
		ArrowLeft: from.left - to.right,
		ArrowRight: to.left - from.right,
	}[direction]
	if (distance < -EDGE_TOLERANCE) return Infinity

	const vertical = direction === 'ArrowUp' || direction === 'ArrowDown'
	const crossGap = vertical
		? Math.max(0, to.left - from.right, from.left - to.right)
		: Math.max(0, to.top - from.bottom, from.top - to.bottom)
	const misalignment = vertical ? Math.abs(to.left - from.left) : Math.abs(to.top - from.top)

	return Math.max(0, distance) + crossGap * CROSS_GAP_WEIGHT + misalignment * ALIGNMENT_WEIGHT
}

export function isFocusable(element: Element) {
	return element.matches(FOCUSABLE_SELECTOR)
}

export function findInitialFocus(scope: Element) {
	return getFocusableElements(scope).find((element) => !isClipped(element))
}

export function findNextFocus(scope: Element, from: Element, direction: Direction) {
	const fromRect = from.getBoundingClientRect()
	return getFocusableElements(scope)
		.filter((element) => element !== from)
		.map((element) => ({
			element,
			score: getScore(fromRect, element.getBoundingClientRect(), direction),
		}))
		.filter(({ score }) => score < Infinity)
		.sort((a, b) => a.score - b.score)
		.find(({ element }) => !isClipped(element, from))?.element
}
