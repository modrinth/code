import {
	commonMessages,
	defineMessages,
	injectModrinthClient,
	injectNotificationManager,
	useGlobals,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import type { ComputedRef, InjectionKey, Ref } from 'vue'
import type { LocationQuery } from 'vue-router'

import {
	inferLauncherAuthMethod,
	type StoredAccountAuthMethod,
} from '@/composables/account-auth-method.ts'
import {
	hydrateStoredAccounts,
	rememberLastSignInAuthMethod,
	rememberSessionCreated,
	rememberStoredAccount,
	type StoredAccount,
	useLastSignInAuthMethod,
	useStoredAccounts,
} from '@/composables/accounts.ts'
import { ADD_ACCOUNT_QUERY_PARAM, useAuthState } from '@/composables/auth.ts'
import { getAuthErrorMessage } from '@/composables/auth-form.ts'
import { finishAuth, useAuthPageTitle, useAuthRoute } from '@/composables/auth-modal.ts'
import {
	createLauncherHandoff,
	getQueryString,
	hideLauncherSessionCode,
	isLauncherProtocolV2,
	LAUNCHER_REAUTH_ACCOUNT_STORAGE_KEY,
	launcherAuthMessages,
	type LauncherHandoff,
} from '@/composables/launcher-auth.ts'
import {
	claimLoginCode,
	clearOauthCodeVerifier,
	isLoginCode,
	readOauthCodeVerifier,
} from '@/composables/oauth-pkce.ts'
import {
	bindPendingOAuthSignIn,
	clearPendingOAuthSignIn,
	completePendingOAuthSignIn,
	OAUTH_ATTEMPT_QUERY_PARAM,
} from '@/composables/oauth-sign-in.ts'
import { getPasskeyCredential } from '@/helpers/passkey.ts'

type LauncherCallback = Extract<LauncherHandoff, { type: 'callback' }>

interface ReauthAccountPreview {
	id: string
	username: string
	avatarUrl?: string | null
	authMethod: StoredAccountAuthMethod | null
}

interface SignInContext {
	showSignIn: ComputedRef<boolean>
	launcherHandoff: Ref<LauncherCallback | null>
	flow: Ref<string>
	twoFactorCode: Ref<string>
	twoFactorPending: Ref<boolean>
	twoFactorError: Ref<boolean>
	accounts: ComputedRef<StoredAccount[]>
	reauthAccount: ComputedRef<ReauthAccountPreview | null>
	redirectTarget: string
	routeQuery: ComputedRef<LocationQuery>
	globals: ReturnType<typeof useGlobals>['data']
	email: Ref<string>
	password: Ref<string>
	token: Ref<string>
	beginPasswordSignIn: () => Promise<void>
	begin2FASignIn: (code: string) => Promise<void>
	beginPasskeySignin: () => Promise<void>
	setCaptchaRef: (captchaRef: unknown) => void
	cancelReauth: () => void
	onSelectLauncherAccount: (account: { id: string }) => void
}

const SIGN_IN_KEY: InjectionKey<SignInContext> = Symbol('sign-in')

export function provideSignIn() {
	const client = injectModrinthClient()
	const queryClient = useQueryClient()
	const { addNotification } = injectNotificationManager()
	const { formatMessage } = useVIntl()

	const messages = defineMessages({
		signInTitle: {
			id: 'auth.sign-in.title',
			defaultMessage: 'Sign In',
		},
		signInCodeFailed: {
			id: 'auth.sign-in.code-failed',
			defaultMessage: 'This sign-in link is invalid or has expired. Try again.',
		},
	})

	useAuthPageTitle(() => formatMessage(messages.signInTitle))

	const route = useAuthRoute()
	const auth = useAuthState()
	const lastSignInOAuthProvider = useLastSignInAuthMethod()

	const redirectTarget = getQueryString(route.query.redirect) ?? ''
	const routeQuery = computed(() => route.query)
	const launcherHandoff = ref<LauncherCallback | null>(null)
	const reauthAccount = ref<StoredAccount | null>(null)
	const isProtocolV2 = isLauncherProtocolV2(route)

	const isAddingAccount = route.query[ADD_ACCOUNT_QUERY_PARAM] !== undefined
	const isLauncherSignIn = route.query.launcher !== undefined
	const storedAccounts = useStoredAccounts()
	const pendingLoginCode = isLoginCode(getQueryString(route.query.code) ?? '')
	const signInReady = ref(!isLauncherSignIn && !pendingLoginCode)
	const email = ref('')
	const password = ref('')
	const token = ref('')

	const choosableAccounts = computed((): StoredAccount[] => {
		const user = auth.value.user
		const token = auth.value.token
		const accounts = storedAccounts.value.map((stored) => {
			if (user && token && stored.id === user.id) {
				return {
					...stored,
					username: user.username,
					avatarUrl: user.avatar_url ?? stored.avatarUrl,
					token,
					role: user.role,
				}
			}

			return stored
		})

		if (user && token && !accounts.some((account) => account.id === user.id)) {
			accounts.push({
				id: user.id,
				username: user.username,
				avatarUrl: user.avatar_url ?? null,
				token,
				role: user.role,
			})
		}

		return accounts.map((account) => {
			const activeUser = user?.id === account.id ? user : undefined
			const lastMethod = activeUser || accounts.length === 1 ? lastSignInOAuthProvider.value : null
			return {
				...account,
				authMethod: inferLauncherAuthMethod(account, lastMethod ?? undefined, activeUser),
			}
		})
	})

	const launcherAccountChoices = computed(() => {
		if (!isLauncherSignIn) {
			return []
		}

		const minimumAccounts = isProtocolV2 || isAddingAccount ? 1 : 2
		return choosableAccounts.value.length >= minimumAccounts ? choosableAccounts.value : []
	})

	const accounts = computed(() => (reauthAccount.value ? [] : launcherAccountChoices.value))

	const reauthAccountPreview = computed(() => {
		const account = reauthAccount.value
		if (!account) {
			return null
		}
		return {
			id: account.id,
			username: account.username,
			avatarUrl: account.avatarUrl,
			authMethod: account.authMethod ?? null,
		}
	})

	function notifySignInCodeFailed() {
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: formatMessage(messages.signInCodeFailed),
			type: 'error',
		})
		signInReady.value = true
	}

	onMounted(async () => {
		await finishSessionCode()

		if (!isLauncherSignIn) {
			return
		}

		hydrateStoredAccounts()

		if (launcherHandoff.value) {
			signInReady.value = true
			return
		}

		if (
			!isProtocolV2 &&
			auth.value.user &&
			!isAddingAccount &&
			choosableAccounts.value.length === 1 &&
			route.query.code === undefined
		) {
			await showLauncherOpeningPage(auth.value.token)
			if (launcherHandoff.value) {
				signInReady.value = true
			}
			return
		}

		signInReady.value = true
	})

	async function showLauncherOpeningPage(
		sessionToken: string,
		authMethod?: StoredAccountAuthMethod | null,
	) {
		try {
			const handoff = await createLauncherHandoff(route, sessionToken)
			if (authMethod !== undefined) rememberLastSignInAuthMethod(authMethod)
			if (handoff.type === 'external') {
				await navigateTo(handoff.url, {
					external: true,
				})
				return
			}

			launcherHandoff.value = handoff
			if (isProtocolV2) {
				hideLauncherSessionCode()
			}
		} catch (err) {
			console.error(err)
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: formatMessage(launcherAuthMessages.handoffFailed),
				type: 'error',
			})
		}
	}

	function onSelectLauncherAccount(account: { id: string }) {
		const stored = choosableAccounts.value.find((choice) => choice.id === account.id)
		if (!stored) {
			return
		}

		if (!isProtocolV2) {
			void showLauncherOpeningPage(stored.token)
			return
		}

		reauthAccount.value = stored
		email.value = stored.username
		password.value = ''
		if (import.meta.client) {
			window.sessionStorage.setItem(LAUNCHER_REAUTH_ACCOUNT_STORAGE_KEY, stored.id)
		}
	}

	function cancelReauth() {
		clearPendingOAuthSignIn()
		reauthAccount.value = null
		email.value = ''
		password.value = ''
		if (import.meta.client) {
			window.sessionStorage.removeItem(LAUNCHER_REAUTH_ACCOUNT_STORAGE_KEY)
		}
	}

	const captcha = ref<{ reset?: () => void } | null>(null)
	const setCaptchaRef = (captchaRef: unknown) => {
		captcha.value = (captchaRef as { reset?: () => void } | null) ?? null
	}

	const { data: globals } = useGlobals()

	const oauthFlow = getQueryString(route.query.flow) ?? ''
	const twoFactorAttemptId =
		getQueryString(route.query.error) === '2fa_required'
			? bindPendingOAuthSignIn(route.query, '2fa', oauthFlow)
			: null
	onUnmounted(() => clearPendingOAuthSignIn(twoFactorAttemptId))
	const flow = ref(oauthFlow)

	async function beginPasswordSignIn() {
		clearPendingOAuthSignIn()
		startLoading()
		try {
			const res = await client.labrinth.auth_v2.login({
				username: email.value,
				password: password.value,
				challenge: token.value,
				app_session: shouldRequestAppSession(),
			})

			if (res.flow) {
				flow.value = res.flow
			} else {
				rememberSessionCreated(res.session, res.created)
				await finishSignIn(res.session, res.app_session, 'password')
			}
		} catch (err) {
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: getAuthErrorMessage(err),
				type: 'error',
			})
			captcha.value?.reset?.()
		}
		stopLoading()
	}

	const twoFactorCode = ref('')
	const twoFactorPending = ref(false)
	const twoFactorError = ref(false)

	async function begin2FASignIn(code: string) {
		if (twoFactorPending.value) {
			return
		}
		twoFactorPending.value = true
		twoFactorError.value = false
		startLoading()
		try {
			const loginFlow = flow.value
			const res = await client.labrinth.auth_v2.login2FA({
				flow: loginFlow,
				code,
				app_session: shouldRequestAppSession(),
			})

			const authMethod =
				loginFlow === oauthFlow
					? completePendingOAuthSignIn(twoFactorAttemptId, '2fa', loginFlow)
					: 'password'
			rememberSessionCreated(res.session, res.created)
			await finishSignIn(res.session, res.app_session, authMethod)
		} catch {
			twoFactorCode.value = ''
			twoFactorError.value = true
		} finally {
			twoFactorPending.value = false
			stopLoading()
		}
	}

	async function beginPasskeySignin() {
		clearPendingOAuthSignIn()
		startLoading()
		try {
			const start = await client.labrinth.auth_v2.authenticatePasskeyStart()

			const credential = await getPasskeyCredential(start.options.publicKey)

			const result = await client.labrinth.auth_v2.authenticatePasskeyFinish({
				flow: start.flow,
				credential,
				app_session: shouldRequestAppSession(),
			})

			rememberSessionCreated(result.session, result.created)
			await finishSignIn(result.session, result.app_session, 'passkey')
		} catch (err) {
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: getAuthErrorMessage(err),
				type: 'error',
			})
		}
		stopLoading()
	}

	function isKnownAccountReauth() {
		if (reauthAccount.value) {
			return true
		}
		if (!import.meta.client) {
			return false
		}
		return window.sessionStorage.getItem(LAUNCHER_REAUTH_ACCOUNT_STORAGE_KEY) != null
	}

	const shouldRequestAppSession = () => isProtocolV2 && !isKnownAccountReauth()

	async function refreshMountedQueries() {
		await queryClient.resetQueries()
	}

	async function adoptWebsiteSession(
		sessionToken: string,
		authMethod: StoredAccountAuthMethod | null,
	) {
		await useAuth(sessionToken)
		await useUser()
		await refreshMountedQueries()

		const signedIn = await useAuth()
		if (signedIn.value.user && signedIn.value.token === sessionToken) {
			rememberStoredAccount(signedIn.value.user, sessionToken, { authMethod })
		}
	}

	async function completeProtocolV2SignIn(
		sessionToken: string,
		appSessionToken: string | null | undefined,
		authMethod: StoredAccountAuthMethod | null,
	) {
		const knownAccount = isKnownAccountReauth()

		if (!knownAccount) {
			if (!appSessionToken) {
				addNotification({
					title: formatMessage(commonMessages.errorNotificationTitle),
					text: formatMessage(launcherAuthMessages.handoffFailed),
					type: 'error',
				})
				return
			}

			try {
				await adoptWebsiteSession(sessionToken, authMethod)
			} catch (err) {
				addNotification({
					title: formatMessage(commonMessages.errorNotificationTitle),
					text: getAuthErrorMessage(err),
					type: 'error',
				})
				return
			}
		} else if (import.meta.client) {
			// The handoff does not identify which account owns the returned session.
			window.sessionStorage.removeItem(LAUNCHER_REAUTH_ACCOUNT_STORAGE_KEY)
		}

		await showLauncherOpeningPage(appSessionToken ?? sessionToken, authMethod)
	}

	async function finishSignIn(
		sessionToken: string | null | undefined,
		appSessionToken: string | null | undefined,
		authMethod: StoredAccountAuthMethod | null,
	) {
		if (route.query.launcher) {
			if (isProtocolV2) {
				if (sessionToken) {
					await completeProtocolV2SignIn(sessionToken, appSessionToken, authMethod)
				}
				return
			}

			const sessionTokenForLauncher = sessionToken ?? auth.value.token
			if (sessionTokenForLauncher) {
				await showLauncherOpeningPage(
					sessionTokenForLauncher,
					sessionToken ? authMethod : undefined,
				)
			}

			return
		}

		if (sessionToken) {
			await adoptWebsiteSession(sessionToken, authMethod)
			rememberLastSignInAuthMethod(authMethod)
		}

		const signedIn = await useAuth()

		if (route.query.redirect) {
			await finishAuth(decodeURIComponent(getQueryString(route.query.redirect) ?? ''), true)
		} else if (signedIn.value.user) {
			await finishAuth(`/user/${signedIn.value.user.username}`, true)
		} else {
			await finishAuth()
		}
	}

	const showSignIn = computed(() => signInReady.value || launcherHandoff.value != null)

	async function loadAuth() {
		await useAuth()
	}

	async function redirectOAuthState() {
		if (route.query.state === undefined) {
			return
		}
		await navigateTo(
			{
				path: '/auth/create/oauth',
				query: route.query,
			},
			{
				replace: true,
			},
		)
	}

	async function finishSessionCode() {
		if (!import.meta.client) {
			return
		}

		const query = route.query
		const code = getQueryString(query.code) ?? ''
		const error = getQueryString(query.error)
		const callbackAttemptId = getQueryString(query[OAUTH_ATTEMPT_QUERY_PARAM])
		const signInCodeRequired = error === 'sign_in_code_required'
		if (!code && !signInCodeRequired) {
			if (error && error !== '2fa_required') {
				clearPendingOAuthSignIn(callbackAttemptId)
			} else if (!error && !oauthFlow && query.state === undefined) {
				clearPendingOAuthSignIn()
			}
			return
		}
		if (!claimLoginCode(code || 'sign_in_code_required')) {
			return
		}

		hideLauncherSessionCode()
		if (!isLoginCode(code)) {
			clearPendingOAuthSignIn(callbackAttemptId)
			notifySignInCodeFailed()
			return
		}

		const verifier = readOauthCodeVerifier()
		clearOauthCodeVerifier()
		if (!verifier) {
			clearPendingOAuthSignIn(callbackAttemptId)
			notifySignInCodeFailed()
			return
		}

		const attemptId = bindPendingOAuthSignIn(query, 'code', code)
		try {
			const session = await client.labrinth.auth_v2.exchangeLoginCode({
				code,
				verifier,
			})
			const authMethod = completePendingOAuthSignIn(attemptId, 'code', code)
			rememberSessionCreated(session.session, session.created)
			await finishSignIn(session.session, session.app_session, authMethod)
		} catch (error) {
			clearPendingOAuthSignIn(attemptId)
			console.error(error)
			notifySignInCodeFailed()
		}
	}

	const signIn = {
		showSignIn,
		launcherHandoff,
		flow,
		twoFactorCode,
		twoFactorPending,
		twoFactorError,
		accounts,
		reauthAccount: reauthAccountPreview,
		redirectTarget,
		routeQuery,
		globals,
		email,
		password,
		token,
		beginPasswordSignIn,
		begin2FASignIn,
		beginPasskeySignin,
		setCaptchaRef,
		cancelReauth,
		onSelectLauncherAccount,
	}

	provide(SIGN_IN_KEY, signIn)
	return {
		showSignIn,
		loadAuth,
		redirectOAuthState,
		finishSessionCode,
	}
}

export function useSignIn() {
	const signIn = inject(SIGN_IN_KEY)
	if (!signIn) {
		throw new Error('useSignIn() must be used within the sign-in screen')
	}
	return signIn
}
