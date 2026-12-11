const KEYBOARD_CONTEXT_MENU = '__keyboardContextMenu'

export function contextMenuEventForElement(target: HTMLElement): MouseEvent {
	const rect = target.getBoundingClientRect()
	const event = new MouseEvent('contextmenu', {
		bubbles: true,
		cancelable: true,
		clientX: Math.round(rect.left + Math.min(12, rect.width / 2)),
		clientY: Math.round(rect.top + Math.min(12, rect.height / 2)),
		view: target.ownerDocument.defaultView ?? window,
	})
	Object.defineProperty(event, KEYBOARD_CONTEXT_MENU, { value: true })
	return event
}

export function isKeyboardContextMenuEvent(event: MouseEvent): boolean {
	return KEYBOARD_CONTEXT_MENU in event
}
