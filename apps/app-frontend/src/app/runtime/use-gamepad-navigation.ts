import { useEventListener, useRafFn } from '@vueuse/core'
import type { Ref } from 'vue'
import { useRouter } from 'vue-router'

import { type Direction, findInitialFocus, findNextFocus, isFocusable } from './spatial-navigation'

// Indices from the W3C standard gamepad mapping
const BUTTON_CONFIRM = 0
const BUTTON_BACK = 1
const DPAD_BUTTONS: [number, Direction][] = [
	[12, 'ArrowUp'],
	[13, 'ArrowDown'],
	[14, 'ArrowLeft'],
	[15, 'ArrowRight'],
]
const AXIS_LEFT_X = 0
const AXIS_LEFT_Y = 1
const AXIS_RIGHT_Y = 3

const STICK_THRESHOLD = 0.5
const SCROLL_DEADZONE = 0.2
const SCROLL_PIXELS_PER_MS = 1.5
const REPEAT_DELAY_MS = 400
const REPEAT_INTERVAL_MS = 120

const CURSOR_HIDDEN_CLASS = 'cursor-hidden'

/** Widgets that move through their own options with the arrow keys. */
const ARROW_KEY_WIDGETS = '[aria-expanded="true"], [role="menu"] *, [role="listbox"] *'

function getGamepads() {
	return navigator.getGamepads().filter((gamepad): gamepad is Gamepad => !!gamepad?.connected)
}

function getDirection({ buttons, axes }: Gamepad): Direction | undefined {
	const pressed = DPAD_BUTTONS.find(([button]) => buttons[button]?.pressed)
	if (pressed) return pressed[1]

	const x = axes[AXIS_LEFT_X] ?? 0
	const y = axes[AXIS_LEFT_Y] ?? 0
	if (Math.max(Math.abs(x), Math.abs(y)) < STICK_THRESHOLD) return undefined
	if (Math.abs(x) > Math.abs(y)) return x > 0 ? 'ArrowRight' : 'ArrowLeft'
	return y > 0 ? 'ArrowDown' : 'ArrowUp'
}

function getActiveElement() {
	return document.activeElement ?? document.body
}

/** The open dialog, or the whole page when there is none. */
function getScope() {
	return (
		getActiveElement().closest('[role="dialog"]') ??
		document.querySelector('[aria-modal="true"]') ??
		document.body
	)
}

/** Presses a key on the focused element. Returns whether the page handled it. */
function pressKey(key: string) {
	return !getActiveElement().dispatchEvent(
		new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }),
	)
}

function focus(element: HTMLElement | undefined) {
	element?.focus({ preventScroll: true, focusVisible: true })
	element?.scrollIntoView({ block: 'center', inline: 'nearest', behavior: 'smooth' })
}

function focusInitial() {
	const scope = getScope()
	const page = scope === document.body ? document.querySelector('.app-viewport') : null
	focus((page && findInitialFocus(page)) ?? findInitialFocus(scope))
}

function move(direction: Direction) {
	const active = getActiveElement()
	if (active.matches(ARROW_KEY_WIDGETS) && pressKey(direction)) return

	if (isFocusable(active)) focus(findNextFocus(getScope(), active, direction))
	else focusInitial()
}

function confirm() {
	const active = getActiveElement()
	if (active === document.body) focusInitial()
	else if (!pressKey('Enter') && active.matches('a, button, input, summary')) {
		;(active as HTMLElement).click()
	}
}

function hideCursor() {
	document.documentElement.classList.add(CURSOR_HIDDEN_CLASS)
}

function showCursor() {
	document.documentElement.classList.remove(CURSOR_HIDDEN_CLASS)
}

function findScrollContainer(element: Element | null): Element | null {
	if (!element) return null
	const scrollable =
		element.scrollHeight > element.clientHeight &&
		['auto', 'scroll'].includes(getComputedStyle(element).overflowY)
	return scrollable ? element : findScrollContainer(element.parentElement)
}

function scroll(top: number) {
	const center = document.elementFromPoint(window.innerWidth / 2, window.innerHeight / 2)
	const container = findScrollContainer(getActiveElement()) ?? findScrollContainer(center)
	container?.scrollBy({ top, behavior: 'instant' })
}

/**
 * Lets the app be used with a controller. The D-pad and left stick move focus, A activates the
 * focused control, B closes what is open or else goes back, and the right stick scrolls. The cursor
 * is hidden until the mouse moves again.
 */
export function useGamepadNavigation(canNavigateBack: Readonly<Ref<boolean>>) {
	const router = useRouter()
	const heldButtons = new Set<number>()
	let heldDirection: Direction | undefined
	let nextRepeatAt = 0

	function goBack() {
		const dialogOpen = getScope() !== document.body
		if (!pressKey('Escape') && !dialogOpen && canNavigateBack.value) router.back()
	}

	const { pause, resume } = useRafFn(
		({ delta, timestamp }) => {
			const gamepads = getGamepads()
			// The game receives the same controller input, so ignore it while the app isn't focused.
			const focused = document.hasFocus()

			function onPress(button: number, action: () => void) {
				const pressed = gamepads.some(({ buttons }) => buttons[button]?.pressed)
				if (pressed && !heldButtons.has(button) && focused) {
					hideCursor()
					action()
				}
				if (pressed) heldButtons.add(button)
				else heldButtons.delete(button)
			}

			onPress(BUTTON_CONFIRM, confirm)
			onPress(BUTTON_BACK, goBack)

			const direction = gamepads.map(getDirection).find(Boolean)
			const changed = direction !== heldDirection
			if (changed || timestamp >= nextRepeatAt) {
				heldDirection = direction
				nextRepeatAt = timestamp + (changed ? REPEAT_DELAY_MS : REPEAT_INTERVAL_MS)
				if (direction && focused) {
					hideCursor()
					move(direction)
				}
			}

			const scrollAxis = gamepads
				.map(({ axes }) => axes[AXIS_RIGHT_Y] ?? 0)
				.find((value) => Math.abs(value) > SCROLL_DEADZONE)
			if (scrollAxis && focused) {
				hideCursor()
				scroll(scrollAxis * delta * SCROLL_PIXELS_PER_MS)
			}
		},
		{ immediate: false },
	)

	useEventListener(window, 'gamepadconnected', resume)
	useEventListener(window, 'gamepaddisconnected', () => {
		if (getGamepads().length === 0) pause()
	})
	useEventListener(window, 'mousemove', ({ movementX, movementY }) => {
		// Scrolling content under a still cursor can also fire this event.
		if (movementX || movementY) showCursor()
	})
}
