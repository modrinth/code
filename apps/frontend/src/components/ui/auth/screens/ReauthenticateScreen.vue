<template>
	<AuthCard>
		<OpeningAuthProvider
			v-if="openingProviderName"
			:provider="openingProviderName"
			@cancel="cancelProviderOpening"
		/>
		<template v-else-if="flow">
			<div class="flex flex-col gap-4" :aria-busy="twoFactorPending">
				<div class="flex flex-col items-center gap-3 text-center">
					<Avatar v-if="account" :src="account.avatarUrl" size="64px" circle />
					<div class="flex flex-col gap-2">
						<h1 class="m-0 justify-center text-2xl font-semibold text-contrast">
							{{ formatMessage(messages.twoFactorCodeLabel) }}
						</h1>
						<p id="two-factor-description" class="m-0 text-primary">
							{{ formatMessage(messages.twoFactorCodeDescription) }}
						</p>
					</div>
				</div>
				<TwoFactorAuthCodeInput
					id="two-factor-code"
					ref="twoFactorInput"
					v-model="twoFactorCode"
					class="mx-auto"
					allow-backup-code
					autofocus
					:readonly="twoFactorPending"
					:error="twoFactorError"
					aria-labelledby="two-factor-description"
					:aria-describedby="twoFactorError ? 'two-factor-error' : undefined"
					@complete="begin2FASignIn"
				/>
				<Admonition
					v-if="twoFactorError"
					id="two-factor-error"
					class="shadow-none"
					type="critical"
					role="alert"
				>
					{{ formatMessage(messages.twoFactorIncorrect) }}
				</Admonition>
			</div>
		</template>
		<template v-else-if="account">
			<div class="flex flex-col items-center gap-3 text-center">
				<Avatar :src="account.avatarUrl" size="64px" circle />
				<div class="flex flex-col gap-2">
					<h1 class="m-0 text-2xl font-semibold text-contrast">
						{{ formatMessage(messages.title, { name: account.username }) }}
					</h1>
					<p v-if="account.authMethod" class="m-0 text-primary">
						{{ formatMessage(messages.lastSignedInWith, { method: account.authMethod }) }}
					</p>
				</div>
			</div>

			<template v-if="oauthProvider">
				<div class="flex flex-col gap-2.5">
					<ButtonLink
						type="colored"
						color="brand"
						class="!w-full !justify-center"
						:disabled="!oauthCodeChallenge"
						:href="providerAuthUrl(oauthProvider.id)"
						:aria-label="
							formatMessage(messages.signInWithProvider, { provider: oauthProvider.name })
						"
						@click="onOAuthProviderClick(oauthProvider.id, $event)"
					>
						<component :is="oauthProvider.icon" />
						{{ formatMessage(messages.signInWithProvider, { provider: oauthProvider.name }) }}
					</ButtonLink>
					<Button v-if="embedded" class="!w-full !justify-center" @click="signInAnotherWay">
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink v-else class="!w-full !justify-center" :to="signInAnotherWayRoute">
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</div>
			</template>

			<template v-else-if="account.authMethod === 'passkey'">
				<div class="flex flex-col gap-2.5">
					<Button
						type="colored"
						color="brand"
						class="!w-full !justify-center"
						@click="beginPasskeySignIn"
					>
						<UserKeyIcon />
						{{ formatMessage(messages.continueWithPasskey) }}
					</Button>
					<Button v-if="embedded" class="!w-full !justify-center" @click="signInAnotherWay">
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink v-else class="!w-full !justify-center" :to="signInAnotherWayRoute">
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</div>
			</template>

			<template v-else>
				<section
					v-if="account.authMethod !== 'password'"
					class="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
				>
					<ButtonLink
						v-for="provider in oauthProviders"
						:key="provider.id"
						class="relative w-full !justify-center"
						:disabled="!oauthCodeChallenge"
						:href="providerAuthUrl(provider.id)"
						:aria-label="formatMessage(messages.signInWithProvider, { provider: provider.name })"
						@click="onOAuthProviderClick(provider.id, $event)"
					>
						<component :is="provider.icon" />
						<span>{{ provider.name }}</span>
					</ButtonLink>
					<Button class="w-full !justify-center sm:col-span-2" @click="beginPasskeySignIn">
						<UserKeyIcon />
						{{ formatMessage(messages.continueWithPasskey) }}
					</Button>
				</section>

				<div v-if="account.authMethod !== 'password'" class="h-px w-full bg-surface-5" />

				<section class="flex w-full flex-col gap-2.5">
					<label for="reauth-username" hidden>
						{{ formatMessage(commonMessages.emailUsernameLabel) }}
					</label>
					<Input
						id="reauth-username"
						:model-value="loginIdentifier"
						:icon="MailIcon"
						type="text"
						autocomplete="username"
						disabled
						wrapper-class="w-full"
					/>

					<label for="reauth-password" hidden>
						{{ formatMessage(commonMessages.passwordLabel) }}
					</label>
					<Input
						id="reauth-password"
						v-model="password"
						:icon="KeyIcon"
						type="password"
						autocomplete="current-password"
						:placeholder="formatMessage(commonMessages.passwordLabel)"
						wrapper-class="w-full"
						@keyup.enter="beginPasswordSignIn"
					/>

					<Turnstile
						v-if="globals.captcha_enabled && password"
						:ref="setCaptchaRef"
						v-model="captchaToken"
					/>

					<Button
						type="colored"
						color="brand"
						class="!w-full"
						:disabled="globals.captcha_enabled ? !captchaToken : false"
						@click="beginPasswordSignIn"
					>
						{{ formatMessage(commonMessages.signInButton) }}
						<RightArrowIcon />
					</Button>
					<Button
						v-if="embedded && account.authMethod === 'password'"
						class="!w-full !justify-center"
						@click="signInAnotherWay"
					>
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink
						v-else-if="account.authMethod === 'password'"
						class="!w-full !justify-center"
						:to="signInAnotherWayRoute"
					>
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</section>
			</template>
		</template>
	</AuthCard>
</template>

<script setup lang="ts">
import { KeyIcon, MailIcon, RightArrowIcon, UserKeyIcon } from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	ButtonLink,
	commonMessages,
	defineMessages,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	useGlobals,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'

import AuthCard from '@/components/ui/auth/AuthCard.vue'
import OpeningAuthProvider from '@/components/ui/auth/OpeningAuthProvider.vue'
import Turnstile from '@/components/ui/auth/Turnstile.vue'
import TwoFactorAuthCodeInput from '@/components/ui/auth/TwoFactorAuthCodeInput.vue'
import {
	hydrateStoredAccounts,
	rememberSessionCreated,
	rememberStoredAccount,
	setPendingAuthMethod,
	type StoredAccountAuthMethod,
	useStoredAccounts,
} from '@/composables/accounts.ts'
import { getAuthUrl, promotePendingSignInOAuthProvider } from '@/composables/auth.ts'
import { authQueryString, getAuthErrorMessage } from '@/composables/auth-form.ts'
import {
	finishAuth,
	isAuthEmbedded,
	useAuthNavigation,
	useAuthPageTitle,
	useAuthRoute,
} from '@/composables/auth-modal.ts'
import { useProviderOpening } from '@/composables/external-auth.ts'
import { useOAuthCodeChallenge } from '@/composables/oauth-pkce.ts'
import { type OAuthProviderId, oauthProviders } from '@/composables/oauth-providers.ts'
import { getPasskeyCredential } from '@/helpers/passkey.ts'

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const { formatMessage } = useVIntl()
const props = defineProps<{
	accountId?: string
	redirect?: string
}>()

const route = useAuthRoute()
const { go } = useAuthNavigation()
const embedded = isAuthEmbedded()
const storedAccounts = useStoredAccounts()

const messages = defineMessages({
	twoFactorIncorrect: {
		id: 'auth.two-factor.incorrect-code',
		defaultMessage: 'The two-factor code is incorrect. Try again or use a backup code.',
	},
	title: {
		id: 'auth.reauthenticate.title',
		defaultMessage: 'Sign in as {name} to continue',
	},
	lastSignedInWith: {
		id: 'auth.reauthenticate.last-signed-in-with',
		defaultMessage:
			'You last signed in with {method, select, password {a password} passkey {a passkey} github {GitHub} discord {Discord} google {Google} microsoft {Microsoft} gitlab {GitLab} steam {Steam} paypal {PayPal} other {{method}} }.',
	},
	signInWithProvider: {
		id: 'auth.reauthenticate.sign-in-with-provider',
		defaultMessage: 'Sign in with {provider}',
	},
	signInAnotherWay: {
		id: 'auth.reauthenticate.sign-in-another-way',
		defaultMessage: 'Sign in another way',
	},
	continueWithPasskey: {
		id: 'auth.reauthenticate.continue-with-passkey',
		defaultMessage: 'Continue with passkey',
	},
	twoFactorCodeLabel: {
		id: 'auth.reauthenticate.2fa.label',
		defaultMessage: 'Two-factor authentication',
	},
	twoFactorCodeDescription: {
		id: 'auth.reauthenticate.2fa.description',
		defaultMessage:
			'Enter the 6-digit code from your authenticator app, or one of your backup codes.',
	},
	pageTitle: {
		id: 'auth.reauthenticate.page-title',
		defaultMessage: 'Reauthenticate',
	},
})

useAuthPageTitle(() => formatMessage(messages.pageTitle))

const signedIn = await useAuth()
const accountId = computed(
	() => props.accountId || authQueryString(route.query.account) || signedIn.value.user?.id || '',
)
const account = computed(() => {
	const stored = storedAccounts.value.find((item) => item.id === accountId.value)
	if (stored) {
		return stored
	}
	const user = signedIn.value.user
	if (!user || user.id !== accountId.value) {
		return null
	}
	return {
		id: user.id,
		username: user.username,
		avatarUrl: user.avatar_url,
		token: signedIn.value.token,
		authMethod: undefined,
	}
})
const redirectTarget = computed(
	() =>
		props.redirect ||
		authQueryString(route.query.redirect) ||
		(route.path !== '/auth/reauthenticate' ? route.fullPath : '') ||
		(account.value ? `/user/${account.value.username}` : ''),
)
const loginIdentifier = computed(() => account.value?.username || '')
const oauthProvider = computed(() =>
	oauthProviders.find((provider) => provider.id === account.value?.authMethod),
)

const signInAnotherWayRoute = computed(() => ({
	path: '/auth/sign-in',
	query: {
		redirect: redirectTarget.value,
	},
}))

function signInAnotherWay() {
	void go(signInAnotherWayRoute.value)
}

const password = ref('')
const captchaToken = ref('')
const twoFactorCode = ref('')
const twoFactorPending = ref(false)
const twoFactorError = ref(false)
const twoFactorInput = ref<InstanceType<typeof TwoFactorAuthCodeInput>>()
const flow = ref('')
const captcha = ref<{ reset?: () => void } | null>(null)

const setCaptchaRef = (captchaRef: unknown) => {
	captcha.value = (captchaRef as { reset?: () => void } | null) ?? null
}

const { data: globals } = useGlobals()

onMounted(() => {
	hydrateStoredAccounts()
	if (!accountId.value || !account.value) {
		void go({
			path: '/auth/sign-in',
			query: { redirect: redirectTarget.value },
		})
	}
})

const { openingProviderName, beginProviderHandoff, cancelProviderOpening } = useProviderOpening()

const oauthCodeChallenge = useOAuthCodeChallenge()

function providerAuthUrl(provider: string) {
	const challenge = oauthCodeChallenge.value
	if (!challenge) {
		return undefined
	}
	return getAuthUrl(provider, redirectTarget.value, false, challenge)
}

function onOAuthProviderClick(provider: OAuthProviderId, event: MouseEvent) {
	const url = providerAuthUrl(provider)
	if (!url) {
		event.preventDefault()
		return
	}
	beginProviderHandoff(provider, event, url, {
		skip: Boolean(route.query.launcher),
	})
}

async function completeSignIn(
	sessionToken: string,
	authMethod: StoredAccountAuthMethod,
	created?: string,
) {
	if (created) {
		rememberSessionCreated(sessionToken, created)
	}
	await useAuth(sessionToken)
	await useUser()
	await queryClient.resetQueries()

	const signedIn = await useAuth()
	if (signedIn.value.user && signedIn.value.token) {
		rememberStoredAccount(signedIn.value.user, signedIn.value.token, { authMethod })
	}

	promotePendingSignInOAuthProvider()
	await finishAuth(redirectTarget.value, true)
}

function notifyError(error: unknown) {
	addNotification({
		title: formatMessage(commonMessages.errorNotificationTitle),
		text: getAuthErrorMessage(error),
		type: 'error',
	})
	captcha.value?.reset?.()
}

async function beginPasswordSignIn() {
	setPendingAuthMethod(null)
	startLoading()
	try {
		const res = await client.labrinth.auth_v2.login({
			username: loginIdentifier.value,
			password: password.value,
			challenge: captchaToken.value,
		})

		if (res.flow) {
			flow.value = res.flow
		} else if (res.session) {
			await completeSignIn(res.session, 'password', res.created)
		}
	} catch (err) {
		notifyError(err)
	}
	stopLoading()
}

async function begin2FASignIn(code: string) {
	if (twoFactorPending.value) {
		return
	}
	twoFactorPending.value = true
	twoFactorError.value = false
	startLoading()
	try {
		const res = await client.labrinth.auth_v2.login2FA({
			flow: flow.value,
			code,
		})
		await completeSignIn(res.session, 'password', res.created)
	} catch {
		twoFactorCode.value = ''
		twoFactorError.value = true
	} finally {
		twoFactorPending.value = false
		stopLoading()
		if (twoFactorError.value) {
			await nextTick()
			twoFactorInput.value?.focus()
		}
	}
}

async function beginPasskeySignIn() {
	startLoading()
	try {
		const start = await client.labrinth.auth_v2.authenticatePasskeyStart()
		const credential = await getPasskeyCredential(start.options.publicKey)
		const result = await client.labrinth.auth_v2.authenticatePasskeyFinish({
			flow: start.flow,
			credential,
		})
		setPendingAuthMethod('passkey')
		await completeSignIn(result.session, 'passkey', result.created)
	} catch (err) {
		notifyError(err)
	}
	stopLoading()
}
</script>
