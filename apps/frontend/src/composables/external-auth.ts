import { useEventListener } from '@vueuse/core'
import { nextTick, ref } from 'vue'

import { isAuthEmbedded } from '@/composables/auth-modal.ts'
import { type OAuthProviderId, oauthProviders } from '@/composables/oauth-providers.ts'
import { clearPendingOAuthSignIn, startPendingOAuthSignIn } from '@/composables/oauth-sign-in.ts'
import { isModifierKeyDown } from '@/helpers/events.ts'

export const authProviderHandoff = ref(false)

let handoffToken: object | null = null

export function startAuthProviderHandoff(url: string) {
	authProviderHandoff.value = true
	const token = {}
	handoffToken = token

	void nextTick(() => {
		requestAnimationFrame(() => {
			requestAnimationFrame(() => {
				if (handoffToken !== token) {
					return
				}
				window.location.assign(url)
			})
		})
	})
}

export function cancelAuthProviderHandoff() {
	if (!authProviderHandoff.value) {
		return
	}
	authProviderHandoff.value = false
	handoffToken = null
	window.stop()
}

export function useProviderOpening() {
	const openingProviderName = ref<string | null>(null)
	const embedded = isAuthEmbedded()
	let pendingAttemptId: string | null = null

	function beginProviderHandoff(
		provider: OAuthProviderId,
		event: MouseEvent,
		getUrl: (attemptId: string) => string | undefined,
		options?: { skip?: boolean; prepare?: () => void },
	) {
		if (!isPlainPrimaryClick(event)) return
		event.preventDefault()
		const attemptId = crypto.randomUUID()
		const url = getUrl(attemptId)
		if (!url) return

		startPendingOAuthSignIn(attemptId, provider)
		pendingAttemptId = attemptId
		options?.prepare?.()
		const name = oauthProviders.find((item) => item.id === provider)?.name
		if (!name || !embedded || options?.skip) {
			window.location.assign(url)
			return
		}

		openingProviderName.value = name
		startAuthProviderHandoff(url)
	}

	function cancelProviderOpening() {
		cancelAuthProviderHandoff()
		openingProviderName.value = null
		clearPendingOAuthSignIn(pendingAttemptId)
		pendingAttemptId = null
	}

	useEventListener('pageshow', (event) => {
		if (event.persisted && pendingAttemptId) cancelProviderOpening()
	})

	return { openingProviderName, beginProviderHandoff, cancelProviderOpening }
}

function isPlainPrimaryClick(event: MouseEvent) {
	return event.button === 0 && !isModifierKeyDown(event)
}
