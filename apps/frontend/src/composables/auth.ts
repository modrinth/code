import type { Labrinth } from '@modrinth/api-client'
import type { RouteLocationNormalizedLoaded } from 'vue-router'

import { rememberSessionCreated, rememberStoredAccount } from '@/composables/accounts.ts'
import { useAuthCookie } from '@/composables/auth-cookie.ts'
import { useAuthRoute } from '@/composables/auth-modal.ts'
import {
	getQueryString,
	LAUNCHER_APP_SESSION_QUERY_PARAM,
	LAUNCHER_AUTH_QUERY_PARAMS,
} from '@/composables/launcher-auth.ts'
import {
	OAUTH_ATTEMPT_QUERY_PARAM,
	OAUTH_PROVIDER_QUERY_PARAM,
} from '@/composables/oauth-sign-in.ts'
import { runPrivileged } from '@/composables/reauth.ts'

type AuthState = {
	user: Labrinth.Users.v2.User | null
	token: string
}

type FullPathRoute = Pick<RouteLocationNormalizedLoaded, 'fullPath'>
type AuthInitRoute = Pick<RouteLocationNormalizedLoaded, 'fullPath' | 'path' | 'query'>

const normalizeAuthToken = (value: unknown) => {
	if (typeof value === 'string') {
		return value
	}
	return ''
}

const getErrorStatus = (error: unknown): number | undefined => {
	if (!error || typeof error !== 'object') {
		return undefined
	}

	const typedError = error as { statusCode?: unknown; status?: unknown }
	const status = typedError.statusCode ?? typedError.status

	return typeof status === 'number' ? status : undefined
}

// only when labrinth actually gives us an auth error
const isAuthFailure = (error: unknown): boolean => {
	const status = getErrorStatus(error)
	return status === 401 || status === 403
}

const clearAuthCookie = (auth: AuthState, authCookie: { value: string | null }) => {
	authCookie.value = null
	auth.token = ''
	auth.user = null
}

export const useAuthState = () =>
	useState<AuthState>('auth', () => ({
		user: null,
		token: '',
	}))

export const useAuth = async (
	oldToken: string | null | undefined = null,
	route?: AuthInitRoute,
) => {
	const auth = useAuthState()

	if (!auth.value.user || oldToken) {
		auth.value = await initAuth(oldToken, route)
	}

	return auth
}

export const initAuth = async (
	oldToken: string | null | undefined = null,
	_route?: AuthInitRoute,
) => {
	const auth: AuthState = {
		user: null,
		token: '',
	}

	if (oldToken === 'none') {
		return auth
	}

	const authCookie = useAuthCookie()

	if (oldToken) {
		const normalized = normalizeAuthToken(oldToken)
		if (normalized) {
			authCookie.value = normalized
		}
	}

	const tokenStr = normalizeAuthToken(authCookie.value)
	let shouldRefresh = false

	if (authCookie.value != null && tokenStr === '') {
		authCookie.value = null
	} else if (tokenStr) {
		auth.token = tokenStr

		if (!auth.token.startsWith('mra_')) {
			return auth
		}

		try {
			auth.user = (await useBaseFetch(
				'user',
				{
					apiVersion: 3,
					headers: {
						Authorization: auth.token,
					},
				},
				true,
			)) as Labrinth.Users.v2.User
		} catch (error) {
			// only refresh when the token was rejected. not on timeouts or other errors (think this was the cause of random logouts)
			shouldRefresh = isAuthFailure(error)
		}
	}

	if (!auth.user && auth.token && shouldRefresh) {
		try {
			const session = (await useBaseFetch(
				'session/refresh',
				{
					method: 'POST',
					headers: {
						Authorization: auth.token,
					},
				},
				true,
			)) as { session: unknown; created?: string }

			auth.token = normalizeAuthToken(session.session)
			if (auth.token) {
				if (session.created) {
					rememberSessionCreated(auth.token, session.created)
				}
				authCookie.value = auth.token
				try {
					auth.user = (await useBaseFetch(
						'user',
						{
							apiVersion: 3,
							headers: {
								Authorization: auth.token,
							},
						},
						true,
					)) as Labrinth.Users.v2.User
				} catch (error) {
					if (isAuthFailure(error)) {
						clearAuthCookie(auth, authCookie)
					}
				}
			} else {
				clearAuthCookie(auth, authCookie)
			}
		} catch (error) {
			if (isAuthFailure(error)) {
				clearAuthCookie(auth, authCookie)
			}
		}
	}

	if (auth.user && auth.token) {
		rememberStoredAccount(auth.user, auth.token)
	}

	return auth
}

export const getSignInRedirectPath = (route: FullPathRoute) => {
	const fullPath = route.fullPath
	if (fullPath === '/auth' || fullPath.startsWith('/auth/')) return undefined
	return fullPath
}

export const getSignInRouteObj = (route: FullPathRoute, redirectOverride?: string | null) => ({
	path: '/auth/sign-in',
	query: {
		redirect: redirectOverride ?? getSignInRedirectPath(route),
	},
})

export const ADD_ACCOUNT_QUERY_PARAM = 'add_account'

export const getAuthUrl = (
	provider: string,
	redirect?: string,
	includeAppSession = false,
	codeChallenge?: string | null,
	oauthAttemptId?: string,
) => {
	const config = useRuntimeConfig()
	const route = useAuthRoute()
	const launcher = getQueryString(route.query.launcher)
	const addingAccount =
		route.query[ADD_ACCOUNT_QUERY_PARAM] !== undefined || route.path === '/auth/reauthenticate'

	const callbackUrl = new URL('/auth/sign-in', config.public.siteUrl)
	if (launcher) {
		callbackUrl.searchParams.set('launcher', launcher)

		for (const param of LAUNCHER_AUTH_QUERY_PARAMS) {
			const value = getQueryString(route.query[param])
			if (value) {
				callbackUrl.searchParams.set(param, value)
			}
		}
		if (includeAppSession) {
			callbackUrl.searchParams.set(LAUNCHER_APP_SESSION_QUERY_PARAM, 'true')
		}
	} else if (redirect) {
		callbackUrl.searchParams.set('redirect', redirect)
	}

	if (addingAccount) {
		callbackUrl.searchParams.set(ADD_ACCOUNT_QUERY_PARAM, 'true')
	}
	if (codeChallenge && oauthAttemptId) {
		callbackUrl.searchParams.set(OAUTH_ATTEMPT_QUERY_PARAM, oauthAttemptId)
		callbackUrl.searchParams.set(OAUTH_PROVIDER_QUERY_PARAM, provider)
	}

	const challengeQuery = codeChallenge ? `&code_challenge=${encodeURIComponent(codeChallenge)}` : ''

	return `${config.public.apiBaseUrl}auth/init?provider=${provider}&url=${encodeURIComponent(callbackUrl.toString())}${challengeQuery}`
}

export const removeAuthProvider = async (provider: string) => {
	startLoading()
	try {
		await runPrivileged(async () => {
			await useBaseFetch('auth/provider', {
				method: 'DELETE',
				body: {
					provider,
				},
			})
		})
		await useAuth(useAuthState().value.token)
	} finally {
		stopLoading()
	}
}
