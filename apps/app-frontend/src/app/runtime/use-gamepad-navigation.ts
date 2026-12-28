import { useEventListener, useRafFn } from '@vueuse/core'
import type { Ref } from 'vue'
import { useRouter } from 'vue-router'

import { type Direction, findInitialFocus, findNextFocus, isFocusable } from './spatial-navigation'

// Indices from the W3C standard gamepad mapping
const BUTTON_CONFIRM = 0
const BUTTON_BACK = 1
const DPAD_BUTTONS: Record<Direction, number> = { up: 12, down: 13, left: 14, right: 15 }
const AXIS_LEFT_X = 0
const AXIS_LEFT_Y = 1
const AXIS_RIGHT_Y = 3

const STICK_THRESHOLD = 0.5
const SCROLL_DEADZONE = 0.2
const SCROLL_PIXELS_PER_MS = 1.5
const REPEAT_DELAY_MS = 400
const REPEAT_INTERVAL_MS = 120

const POPUP_SELECTOR = '[role="menu"], .fixed[role="listbox"]'

const ARROW_KEYS: Record<Direction, string> = {
	up: 'ArrowUp',
	down: 'ArrowDown',
	left: 'ArrowLeft',
	right: 'ArrowRight',
}

function getGamepads() {
	return navigator.getGamepads().filter((gamepad): gamepad is Gamepad => !!gamepad?.connected)
}

function getDirection(gamepads: Gamepad[]): Direction | null {
	for (const { buttons, axes } of gamepads) {
		for (const direction of Object.keys(DPAD_BUTTONS) as Direction[]) {
			if (buttons[DPAD_BUTTONS[direction]]?.pressed) return direction
		}

		const x = axes[AXIS_LEFT_X] ?? 0
		const y = axes[AXIS_LEFT_Y] ?? 0
		if (Math.max(Math.abs(x), Math.abs(y)) < STICK_THRESHOLD) continue
		if (Math.abs(x) > Math.abs(y)) return x > 0 ? 'right' : 'left'
		return y > 0 ? 'down' : 'up'
	}
	return null
}

/** Sends a key press through the page's own handlers. Returns whether one of them handled it. */
function pressKey(target: Element, key: string) {
	return !target.dispatchEvent(
		new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
	)
}

function getOpenPopup() {
	return Array.from(document.querySelectorAll<HTMLElement>(POPUP_SELECTOR))
		.reverse()
		.find((popup) => popup.checkVisibility({ visibilityProperty: true }))
}

function getTopmostModal() {
	const getDepth = (modal: Element) =>
		Number(modal.closest<HTMLElement>('[data-modal-root]')?.dataset.modalDepth ?? -1)

	return Array.from(document.querySelectorAll<HTMLElement>('[aria-modal="true"]'))
		.filter((modal) => modal.checkVisibility({ visibilityProperty: true }))
		.sort((a, b) => getDepth(b) - getDepth(a))[0]
}

/** The part of the page that navigation is confined to, such as an open menu or modal. */
function getScope(active: Element): HTMLElement {
	const popup = getOpenPopup()
	return (
		popup?.closest<HTMLElement>('#teleports') ??
		popup ??
		active.closest<HTMLElement>('[role="dialog"]') ??
		getTopmostModal() ??
		document.body
	)
}

function focusInitial(scope: HTMLElement) {
	const viewport = scope === document.body ? document.querySelector('.app-viewport') : null
	focus((viewport && findInitialFocus(viewport)) ?? findInitialFocus(scope))
}

function focus(element: HTMLElement | null) {
	if (!element) return
	const options: FocusOptions & { focusVisible: boolean } = {
		preventScroll: true,
		focusVisible: true,
	}
	element.focus(options)
	element.scrollIntoView({
		block: 'center',
		inline: 'nearest',
		behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth',
	})
}

function move(direction: Direction) {
	const active = document.activeElement ?? document.body
	const scope = getScope(active)

	if (getOpenPopup() && pressKey(active, ARROW_KEYS[direction])) return

	if (active instanceof HTMLInputElement && active.type === 'range') {
		if (direction === 'left' || direction === 'right') {
			if (direction === 'left') active.stepDown()
			else active.stepUp()
			active.dispatchEvent(new Event('input', { bubbles: true }))
			active.dispatchEvent(new Event('change', { bubbles: true }))
			return
		}
	}

	const next = isFocusable(active) ? findNextFocus(scope, active, direction) : null
	if (next) focus(next)
	else if (!isFocusable(active) || !scope.contains(active)) focusInitial(scope)
}

function confirm() {
	const active = document.activeElement
	if (!(active instanceof HTMLElement) || active === document.body) {
		focusInitial(getScope(document.body))
		return
	}
	if (!pressKey(active, 'Enter') && active.matches('a, button, input, summary')) active.click()
}

function isScrollable(element: Element) {
	return (
		element.scrollHeight > element.clientHeight &&
		['auto', 'scroll'].includes(getComputedStyle(element).overflowY)
	)
}

function findScrollTarget() {
	const active = document.activeElement ?? document.body
	const scope = getScope(active)
	for (
		let element: Element | null = active;
		element && scope.contains(element);
		element = element.parentElement
	) {
		if (isScrollable(element)) return element
	}
	if (scope === document.body) return document.querySelector('.app-viewport')
	return Array.from(scope.querySelectorAll('*')).find(isScrollable) ?? null
}

/**
 * Lets the app be used with a controller. The D-pad and left stick move focus, A activates the
 * focused control, B closes the open menu or modal or else goes back, and the right stick scrolls.
 */
export function useGamepadNavigation(canNavigateBack: Readonly<Ref<boolean>>) {
	const router = useRouter()
	let previousDirection: Direction | null = null
	let nextRepeatAt = 0
	let confirmHeld = false
	let backHeld = false
	let scrollTarget: Element | null = null

	function goBack() {
		const active = document.activeElement ?? document.body
		const scope = getScope(active)
		const dismissing =
			scope !== document.body || active.matches('[aria-haspopup][aria-expanded="true"]')
		const target = active === document.body ? (getOpenPopup() ?? scope) : active

		if (!pressKey(target, 'Escape') && !dismissing && canNavigateBack.value) router.back()
	}

	const { pause, resume } = useRafFn(
		({ delta, timestamp }) => {
			const gamepads = getGamepads()
			// The game receives the same controller input, so ignore it while the app isn't focused.
			const focused = document.hasFocus()

			const direction = getDirection(gamepads)
			if (direction !== previousDirection) {
				previousDirection = direction
				nextRepeatAt = timestamp + REPEAT_DELAY_MS
				if (direction && focused) move(direction)
			} else if (direction && focused && timestamp >= nextRepeatAt) {
				nextRepeatAt = timestamp + REPEAT_INTERVAL_MS
				move(direction)
			}

			const confirmPressed = gamepads.some(({ buttons }) => buttons[BUTTON_CONFIRM]?.pressed)
			if (confirmPressed && !confirmHeld && focused) confirm()
			confirmHeld = confirmPressed

			const backPressed = gamepads.some(({ buttons }) => buttons[BUTTON_BACK]?.pressed)
			if (backPressed && !backHeld && focused) goBack()
			backHeld = backPressed

			const scroll = gamepads
				.map(({ axes }) => axes[AXIS_RIGHT_Y] ?? 0)
				.find((value) => Math.abs(value) > SCROLL_DEADZONE)
			if (scroll && focused) {
				scrollTarget ??= findScrollTarget()
				scrollTarget?.scrollBy({ top: scroll * delta * SCROLL_PIXELS_PER_MS, behavior: 'instant' })
			} else {
				scrollTarget = null
			}
		},
		{ immediate: false },
	)

	useEventListener(window, 'gamepadconnected', resume)
	useEventListener(window, 'gamepaddisconnected', () => {
		if (getGamepads().length === 0) pause()
	})
}
