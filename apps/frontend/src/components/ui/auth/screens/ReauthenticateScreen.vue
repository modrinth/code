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
					<p v-if="lastUsedMethod" class="m-0 text-primary">
						{{ formatMessage(messages.lastSignedInWith, { method: lastUsedMethod }) }}
					</p>
				</div>
			</div>

			<template v-if="oauthProvider">
				<div class="flex flex-col gap-2.5">
					<ButtonLink
						class="relative !w-full !justify-center overflow-visible"
						:class="{ '!border !border-[var(--color-green)]': lastUsedMethod === oauthProvider.id }"
						:disabled="!oauthCodeChallenge"
						:href="providerAuthUrl(oauthProvider.id)"
						:aria-label="
							formatMessage(messages.signInWithProvider, { provider: oauthProvider.name })
						"
						@click="onOAuthProviderClick(oauthProvider.id, $event)"
					>
						<component :is="oauthProvider.icon" />
						{{ formatMessage(messages.signInWithProvider, { provider: oauthProvider.name }) }}
						<LastUsedBadge v-if="lastUsedMethod === oauthProvider.id" />
					</ButtonLink>
					<Button v-if="embedded" class="!w-full !justify-center" @click="signInAnotherWay">
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink v-else class="!w-full !justify-center" :to="signInAnotherWayRoute">
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</div>
			</template>

			<template v-else-if="preferredAuthMethod === 'passkey'">
				<div class="flex flex-col gap-2.5">
					<Button
						type="colored"
						color="brand"
						class="relative !w-full !justify-center overflow-visible"
						:class="{ '!border !border-[var(--color-green)]': lastUsedMethod === 'passkey' }"
						@click="beginPasskeySignIn"
					>
						<UserKeyIcon />
						{{ formatMessage(messages.continueWithPasskey) }}
						<LastUsedBadge v-if="lastUsedMethod === 'passkey'" />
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
					v-if="preferredAuthMethod !== 'password'"
					class="grid grid-cols-1 gap-2.5 sm:grid-cols-2"
				>
					<ButtonLink
						v-for="provider in availableOAuthProviders"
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
					<Button
						class="w-full !justify-center sm:col-span-2"
						:class="{
							'overflow-visible !border !border-[var(--color-green)]': lastUsedMethod === 'passkey',
						}"
						@click="beginPasskeySignIn"
					>
						<UserKeyIcon />
						{{ formatMessage(messages.continueWithPasskey) }}
						<LastUsedBadge v-if="lastUsedMethod === 'passkey'" />
					</Button>
				</section>

				<div
					v-if="canUsePassword && preferredAuthMethod !== 'password'"
					class="h-px w-full bg-surface-5"
				/>

				<section v-if="canUsePassword" class="flex w-full flex-col gap-2.5">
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
						class="relative !w-full overflow-visible"
						:class="{ '!border !border-[var(--color-green)]': lastUsedMethod === 'password' }"
						:disabled="globals.captcha_enabled ? !captchaToken : false"
						@click="beginPasswordSignIn"
					>
						{{ formatMessage(commonMessages.signInButton) }}
						<RightArrowIcon />
						<LastUsedBadge v-if="lastUsedMethod === 'password'" />
					</Button>
					<Button
						v-if="embedded && showAlternativeSignIn"
						class="!w-full !justify-center"
						@click="signInAnotherWay"
					>
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink
						v-else-if="showAlternativeSignIn"
						class="!w-full !justify-center"
						:to="signInAnotherWayRoute"
					>
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</section>
				<template v-else>
					<Button v-if="embedded" class="!w-full !justify-center" @click="signInAnotherWay">
						{{ formatMessage(messages.signInAnotherWay) }}
					</Button>
					<ButtonLink v-else class="!w-full !justify-center" :to="signInAnotherWayRoute">
						{{ formatMessage(messages.signInAnotherWay) }}
					</ButtonLink>
				</template>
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
	LastUsedBadge,
	useGlobals,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'

import AuthCard from '@/components/ui/auth/AuthCard.vue'
import OpeningAuthProvider from '@/components/ui/auth/OpeningAuthProvider.vue'
import Turnstile from '@/components/ui/auth/Turnstile.vue'
import TwoFactorAuthCodeInput from '@/components/ui/auth/TwoFactorAuthCodeInput.vue'
import {
	availableAuthMethod,
	confirmedAuthMethod,
	type StoredAccountAuthMethod,
} from '@/composables/account-auth-method.ts'
import {
	hydrateStoredAccounts,
	rememberLastSignInAuthMethod,
	rememberSessionCreated,
	rememberStoredAccount,
	useStoredAccounts,
} from '@/composables/accounts.ts'
import { getAuthUrl } from '@/composables/auth.ts'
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
import { clearPendingOAuthSignIn } from '@/composables/oauth-sign-in.ts'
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
const activeUser = computed(() => {
	const user = signedIn.value.user
	return user?.id === accountId.value ? user : null
})
const account = computed(() => {
	const stored = storedAccounts.value.find((item) => item.id === accountId.value)
	if (stored) {
		return stored
	}
	const user = activeUser.value
	if (!user) {
		return null
	}
	return {
		id: user.id,
		username: user.username,
		avatarUrl: user.avatar_url,
		token: signedIn.value.token,
		authMethod: undefined,
		authMethodConfirmed: undefined,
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
const canUsePassword = computed(() => activeUser.value?.has_password !== false)
const linkedProviders = computed(() => activeUser.value?.auth_providers)
const preferredAuthMethod = computed(() =>
	linkedProviders.value == null
		? undefined
		: availableAuthMethod(account.value?.authMethod, activeUser.value),
)
const lastUsedMethod = computed(() => confirmedAuthMethod(account.value, activeUser.value))
const availableOAuthProviders = computed(() => {
	const linked = linkedProviders.value
	return linked == null ? oauthProviders : oauthProviders.filter(({ id }) => linked.includes(id))
})
const oauthProvider = computed(() =>
	availableOAuthProviders.value.find((provider) => provider.id === preferredAuthMethod.value),
)
const showAlternativeSignIn = computed(
	() => preferredAuthMethod.value === 'password' || linkedProviders.value == null,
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

function providerAuthUrl(provider: string, attemptId?: string) {
	const challenge = oauthCodeChallenge.value
	if (!challenge) {
		return undefined
	}
	return getAuthUrl(provider, redirectTarget.value, false, challenge, attemptId)
}

function onOAuthProviderClick(provider: OAuthProviderId, event: MouseEvent) {
	beginProviderHandoff(provider, event, (attemptId) => providerAuthUrl(provider, attemptId), {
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
	if (signedIn.value.user && signedIn.value.token === sessionToken) {
		rememberStoredAccount(signedIn.value.user, sessionToken, { authMethod })
	}

	rememberLastSignInAuthMethod(authMethod)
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
	clearPendingOAuthSignIn()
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
	clearPendingOAuthSignIn()
	startLoading()
	try {
		const start = await client.labrinth.auth_v2.authenticatePasskeyStart()
		const credential = await getPasskeyCredential(start.options.publicKey)
		const result = await client.labrinth.auth_v2.authenticatePasskeyFinish({
			flow: start.flow,
			credential,
		})
		await completeSignIn(result.session, 'passkey', result.created)
	} catch (err) {
		notifyError(err)
	}
	stopLoading()
}
</script>
