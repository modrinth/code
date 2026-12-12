import type { LocationQuery } from 'vue-router'

import { getQueryString } from '@/composables/launcher-auth.ts'
import { type OAuthProviderId, oauthProviders } from '@/composables/oauth-providers.ts'

export const OAUTH_ATTEMPT_QUERY_PARAM = 'oauth_attempt'
export const OAUTH_PROVIDER_QUERY_PARAM = 'oauth_provider'

const STORAGE_KEY = 'auth-pending-sign-in-oauth-provider'
const ATTEMPT_TTL = 30 * 60_000
const FLOW_TTL = { code: 60_000, '2fa': 30 * 60_000, signup: 10 * 60_000 } as const
type OAuthFlowKind = keyof typeof FLOW_TTL

interface PendingOAuthSignIn {
	id: string
	provider: OAuthProviderId
	expiresAt: number
	flow?: string
}

let expiryTimer: ReturnType<typeof setTimeout> | undefined

function scheduleExpiry(expiresAt: number) {
	clearTimeout(expiryTimer)
	expiryTimer = setTimeout(readPendingOAuthSignIn, Math.max(0, expiresAt - Date.now()))
}

function writePendingOAuthSignIn(attempt: PendingOAuthSignIn | null) {
	if (!import.meta.client) return

	clearTimeout(expiryTimer)
	try {
		if (attempt) {
			window.sessionStorage.setItem(STORAGE_KEY, JSON.stringify(attempt))
			scheduleExpiry(attempt.expiresAt)
		} else {
			window.sessionStorage.removeItem(STORAGE_KEY)
		}
	} catch {
		// Sign-in can continue without history if tab storage is unavailable.
	}
}

function readPendingOAuthSignIn(): PendingOAuthSignIn | null {
	if (!import.meta.client) return null

	try {
		const raw = window.sessionStorage.getItem(STORAGE_KEY)
		if (!raw) return null
		const attempt = JSON.parse(raw) as PendingOAuthSignIn | null
		if (
			attempt &&
			typeof attempt.id === 'string' &&
			Number.isFinite(attempt.expiresAt) &&
			attempt.expiresAt > Date.now() &&
			oauthProviders.some(({ id }) => id === attempt.provider) &&
			(attempt.flow === undefined || typeof attempt.flow === 'string')
		) {
			return attempt
		}
	} catch {
		// Discard unreadable records, including the old provider-only value.
	}

	writePendingOAuthSignIn(null)
	return null
}

export function startPendingOAuthSignIn(id: string, provider: OAuthProviderId) {
	writePendingOAuthSignIn({ id, provider, expiresAt: Date.now() + ATTEMPT_TTL })
}

export function clearPendingOAuthSignIn(attemptId?: string | null) {
	if (attemptId === undefined || (attemptId && readPendingOAuthSignIn()?.id === attemptId)) {
		writePendingOAuthSignIn(null)
	}
}

export function bindPendingOAuthSignIn(query: LocationQuery, kind: OAuthFlowKind, flowId: string) {
	const attempt = readPendingOAuthSignIn()
	if (
		!flowId ||
		!attempt ||
		getQueryString(query[OAUTH_ATTEMPT_QUERY_PARAM]) !== attempt.id ||
		getQueryString(query[OAUTH_PROVIDER_QUERY_PARAM]) !== attempt.provider
	) {
		return null
	}

	const flow = `${kind}:${flowId}`
	if (attempt.flow === undefined) {
		writePendingOAuthSignIn({ ...attempt, flow, expiresAt: Date.now() + FLOW_TTL[kind] })
	} else if (attempt.flow === flow) {
		scheduleExpiry(attempt.expiresAt)
	} else {
		return null
	}
	return attempt.id
}

export function completePendingOAuthSignIn(
	attemptId: string | null,
	kind: OAuthFlowKind,
	flowId: string,
) {
	if (!attemptId) return null
	const attempt = readPendingOAuthSignIn()
	if (attempt?.id !== attemptId || attempt.flow !== `${kind}:${flowId}`) return null
	writePendingOAuthSignIn(null)
	return attempt.provider
}
