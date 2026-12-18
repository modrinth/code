import { createContext } from '@modrinth/ui'
import { useEventListener } from '@vueuse/core'
import { onBeforeUnmount, type Ref, ref } from 'vue'

const OPEN_DELAY = 400
const CLOSE_DELAY = 200

export interface FriendProfileCardContext {
	activeKey: Ref<string | null>
	rowEnter: (key: string) => void
	rowLeave: () => void
	cardEnter: () => void
	cardLeave: () => void
	close: () => void
}

export const [injectFriendProfileCard, provideFriendProfileCard] =
	createContext<FriendProfileCardContext>('FriendsList', 'friendProfileCard')

export function setupFriendProfileCard(): FriendProfileCardContext {
	const activeKey = ref<string | null>(null)
	let openTimer: ReturnType<typeof setTimeout> | undefined
	let closeTimer: ReturnType<typeof setTimeout> | undefined

	function clearTimers() {
		clearTimeout(openTimer)
		clearTimeout(closeTimer)
	}

	function show(key: string) {
		clearTimers()
		activeKey.value = key
	}

	function close() {
		clearTimers()
		activeKey.value = null
	}

	function scheduleClose() {
		clearTimeout(closeTimer)
		closeTimer = setTimeout(close, CLOSE_DELAY)
	}

	function rowEnter(key: string) {
		clearTimeout(closeTimer)
		if (activeKey.value === key) return
		clearTimeout(openTimer)
		openTimer = setTimeout(() => show(key), activeKey.value ? 0 : OPEN_DELAY)
	}

	function rowLeave() {
		clearTimeout(openTimer)
		if (activeKey.value) scheduleClose()
	}

	function cardEnter() {
		clearTimeout(closeTimer)
	}

	function cardLeave() {
		scheduleClose()
	}

	useEventListener(window, 'scroll', close, { capture: true, passive: true })
	useEventListener(document, 'keydown', (event: KeyboardEvent) => {
		if (event.key === 'Escape' && activeKey.value) close()
	})
	onBeforeUnmount(clearTimers)

	return provideFriendProfileCard({
		activeKey,
		rowEnter,
		rowLeave,
		cardEnter,
		cardLeave,
		close,
	})
}
