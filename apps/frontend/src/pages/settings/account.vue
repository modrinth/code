<template>
	<div>
		<ConfirmModal
			ref="modal_confirm"
			:title="formatMessage(messages.deleteAccountConfirmTitle)"
			:description="formatMessage(messages.deleteAccountConfirmDescription)"
			:proceed-label="formatMessage(messages.deleteAccountConfirmProceed)"
			:confirmation-text="auth.user.username"
			:has-to-type="true"
			@proceed="deleteAccount"
		/>
		<NewModal
			ref="changeEmailModal"
			width="500px"
			:header="`${auth.user.email ? formatMessage(messages.changeEmailHeaderChange) : formatMessage(messages.changeEmailHeaderAdd)}`"
		>
			<div class="flex flex-col gap-6">
				<Admonition class="shadow-none" type="info">
					{{ formatMessage(messages.emailNotPublicNotice) }}
				</Admonition>
				<div class="flex flex-col gap-2.5">
					<label for="email-input">
						<span class="text-md font-semibold text-contrast">{{
							formatMessage(messages.emailAddressLabel)
						}}</span>
					</label>
					<Input
						id="email-input"
						v-model="email"
						:maxlength="2048"
						type="email"
						:placeholder="formatMessage(messages.emailAddressPlaceholder)"
						@keyup.enter="saveEmail()"
					/>
				</div>
				<div class="flex justify-end gap-2.5">
					<Button @click="$refs.changeEmailModal.hide()">
						<XIcon />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button type="colored" color="brand" :disabled="!email" @click="saveEmail()">
						<SaveIcon />
						{{ formatMessage(messages.saveEmailButton) }}
					</Button>
				</div>
			</div>
		</NewModal>
		<NewModal
			ref="managePasswordModal"
			width="600px"
			:header="`${
				removePasswordMode
					? formatMessage(messages.passwordHeaderRemove)
					: auth.user.has_password
						? formatMessage(messages.passwordHeaderChange)
						: formatMessage(messages.passwordHeaderAdd)
			}`"
		>
			<div class="flex flex-col gap-6">
				<div v-if="auth.user.has_password" class="flex flex-col gap-2.5">
					<label v-if="removePasswordMode" for="old-password">
						<span class="text-md font-semibold text-contrast">{{
							formatMessage(messages.confirmPasswordLabel)
						}}</span>
					</label>
					<label v-else for="old-password">
						<span class="text-md font-semibold text-contrast">{{
							formatMessage(messages.oldPasswordLabel)
						}}</span>
					</label>
					<Input
						id="old-password"
						v-model="oldPassword"
						:maxlength="2048"
						type="password"
						autocomplete="current-password"
						:placeholder="
							removePasswordMode
								? formatMessage(messages.confirmPasswordPlaceholder)
								: formatMessage(messages.oldPasswordPlaceholder)
						"
					/>
					<span v-if="removePasswordMode" class="label__description">{{
						formatMessage(messages.confirmPasswordDescription)
					}}</span>
				</div>

				<template v-if="!removePasswordMode">
					<div class="flex flex-col gap-2.5">
						<label for="new-password"
							><span class="text-md font-semibold text-contrast">{{
								formatMessage(messages.newPasswordLabel)
							}}</span></label
						>
						<Input
							id="new-password"
							v-model="newPassword"
							:maxlength="2048"
							type="password"
							autocomplete="new-password"
							:placeholder="formatMessage(messages.newPasswordPlaceholder)"
						/>
					</div>

					<div class="flex flex-col gap-2.5">
						<label for="confirm-new-password">
							<span class="text-md font-semibold text-contrast">{{
								formatMessage(messages.confirmNewPasswordLabel)
							}}</span>
						</label>
						<Input
							id="confirm-new-password"
							v-model="confirmNewPassword"
							:maxlength="2048"
							type="password"
							autocomplete="new-password"
							:placeholder="formatMessage(messages.confirmNewPasswordPlaceholder)"
						/>
						<div
							v-if="newPassword !== confirmNewPassword && confirmNewPassword.length > 0"
							class="min-h-0 text-red"
						>
							{{ formatMessage(messages.passwordsDoNotMatchError) }}
						</div>
					</div>
				</template>
				<div class="flex justify-end gap-2.5">
					<Button @click="$refs.managePasswordModal.hide()">
						<XIcon />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<template v-if="removePasswordMode">
						<Button type="colored" color="red" :disabled="!oldPassword" @click="savePassword">
							<TrashIcon />
							{{ formatMessage(messages.removePasswordButton) }}
						</Button>
					</template>
					<template v-else>
						<Button
							v-if="auth.user.has_password && auth.user.auth_providers.length > 0"
							type="colored"
							color="red"
							@click="removePasswordMode = true"
						>
							<TrashIcon />
							{{ formatMessage(messages.removePasswordButton) }}
						</Button>
						<Button
							type="colored"
							color="brand"
							:disabled="
								newPassword.length == 0 ||
								(auth.user.has_password && oldPassword.length == 0) ||
								newPassword !== confirmNewPassword
							"
							@click="savePassword"
						>
							<SaveIcon />
							{{ formatMessage(messages.savePasswordButton) }}
						</Button>
					</template>
				</div>
			</div>
		</NewModal>
		<NewModal
			ref="manageTwoFactorModal"
			width="500px"
			:header="
				formatMessage(
					auth.user.has_totp && twoFactorStep === 0
						? messages.twoFactorRemoveModalHeader
						: messages.twoFactorSetupModalHeader,
				)
			"
		>
			<div class="flex flex-col gap-6">
				<template v-if="auth.user.has_totp && twoFactorStep === 0">
					<div class="flex flex-col gap-2.5">
						<label
							id="remove-two-factor-label"
							for="two-factor-code"
							class="text-md text-center font-semibold text-contrast"
						>
							{{ formatMessage(messages.twoFactorEnterCodeLabel) }}
						</label>
						<TwoFactorAuthCodeInput
							id="two-factor-code"
							ref="removeTwoFactorCodeInput"
							v-model="twoFactorCode"
							class="mx-auto"
							allow-backup-code
							:error="twoFactorIncorrect"
							:readonly="twoFactorSubmitting"
							aria-labelledby="remove-two-factor-label"
							:aria-describedby="
								twoFactorIncorrect
									? 'remove-two-factor-description remove-two-factor-error'
									: 'remove-two-factor-description'
							"
							@update:model-value="twoFactorIncorrect = false"
							@keydown.enter.prevent="removeTwoFactor()"
						/>
						<span id="remove-two-factor-description" class="label__description text-center">
							{{ formatMessage(messages.twoFactorEnterCodeDescription) }}
						</span>
						<p
							v-if="twoFactorIncorrect"
							id="remove-two-factor-error"
							role="alert"
							class="m-0 min-h-0 text-center text-red"
						>
							{{ formatMessage(messages.twoFactorIncorrectError) }}
						</p>
					</div>
					<div class="flex justify-end gap-2.5">
						<Button @click="$refs.manageTwoFactorModal.hide()">
							<XIcon />
							{{ formatMessage(commonMessages.cancelButton) }}
						</Button>
						<Button
							type="colored"
							color="red"
							:disabled="twoFactorSubmitting || !twoFactorCode"
							@click="removeTwoFactor"
						>
							<TrashIcon />
							{{ formatMessage(messages.twoFactorRemoveButton) }}
						</Button>
					</div>
				</template>
				<template v-else>
					<template v-if="twoFactorStep === 0">
						<p class="m-0">{{ formatMessage(messages.twoFactorSetupIntro) }}</p>
						<p class="m-0">
							<IntlFormatted :message-id="messages.twoFactorSetupScan">
								<template #authy-link="{ children }">
									<a class="underline" href="https://authy.com/" target="_blank" rel="noreferrer">
										<component :is="() => children" />
									</a>
								</template>
								<template #microsoft-authenticator-link="{ children }">
									<a
										class="underline"
										href="https://www.microsoft.com/en-us/security/mobile-authenticator-app"
										target="_blank"
										rel="noreferrer"
									>
										<component :is="() => children" />
									</a>
								</template>
							</IntlFormatted>
						</p>
						<qrcode-vue
							v-if="twoFactorSecret"
							:value="`otpauth://totp/${encodeURIComponent(
								auth.user.email,
							)}?secret=${twoFactorSecret}&issuer=Modrinth`"
							:size="250"
							:margin="2"
							level="H"
						/>
						<p class="m-0">
							{{ formatMessage(messages.twoFactorManualSecretPrefix) }}
							<strong>{{ twoFactorSecret }}</strong>
						</p>
					</template>
					<template v-if="twoFactorStep === 1">
						<div class="flex flex-col gap-2.5">
							<label
								id="verify-two-factor-label"
								for="verify-code"
								class="text-md font-semibold text-contrast"
							>
								{{ formatMessage(messages.twoFactorVerifyCodeLabel) }}
							</label>
							<TwoFactorAuthCodeInput
								id="verify-code"
								ref="twoFactorCodeInput"
								v-model="twoFactorCode"
								:error="twoFactorIncorrect"
								:readonly="twoFactorSubmitting"
								aria-labelledby="verify-two-factor-label"
								:aria-describedby="
									twoFactorIncorrect
										? 'verify-two-factor-description verify-two-factor-error'
										: 'verify-two-factor-description'
								"
								@update:model-value="twoFactorIncorrect = false"
								@keydown.enter.prevent="verifyTwoFactorCode()"
							/>
							<span id="verify-two-factor-description" class="label__description">{{
								formatMessage(messages.twoFactorVerifyCodeDescription)
							}}</span>
							<p
								v-if="twoFactorIncorrect"
								id="verify-two-factor-error"
								role="alert"
								class="m-0 min-h-0 text-red"
							>
								{{ formatMessage(messages.twoFactorIncorrectError) }}
							</p>
						</div>
					</template>
					<template v-if="twoFactorStep === 2">
						<p class="m-0">{{ formatMessage(messages.twoFactorBackupCodesIntro) }}</p>
						<p class="m-0">{{ formatMessage(messages.twoFactorBackupCodesSingleUse) }}</p>
						<ul>
							<li v-for="code in backupCodes" :key="code">{{ code }}</li>
						</ul>
					</template>
					<div class="flex justify-end gap-2.5">
						<Button
							v-if="twoFactorStep === 1"
							:disabled="twoFactorSubmitting"
							@click="twoFactorStep = 0"
						>
							<LeftArrowIcon />
							{{ formatMessage(commonMessages.backButton) }}
						</Button>
						<Button v-if="twoFactorStep !== 2" @click="$refs.manageTwoFactorModal.hide()">
							<XIcon />
							{{ formatMessage(commonMessages.cancelButton) }}
						</Button>
						<Button
							v-if="twoFactorStep <= 1"
							:disabled="twoFactorSubmitting || (twoFactorStep === 1 && twoFactorCode.length !== 6)"
							type="colored"
							color="brand"
							@click="twoFactorStep === 1 ? verifyTwoFactorCode() : (twoFactorStep = 1)"
						>
							<RightArrowIcon />
							{{ formatMessage(commonMessages.continueButton) }}
						</Button>
						<Button
							v-if="twoFactorStep === 2"
							type="colored"
							color="brand"
							@click="$refs.manageTwoFactorModal.hide()"
						>
							<CheckIcon />
							{{ formatMessage(messages.completeSetupButton) }}
						</Button>
					</div>
				</template>
			</div>
		</NewModal>
		<NewModal
			ref="manageProvidersModal"
			width="500px"
			:header="formatMessage(messages.manageProvidersModalHeader)"
		>
			<div class="flex flex-col gap-4">
				<Table
					class="shadow-none"
					:columns="manageProvidersColumns"
					:data="authProviders"
					row-key="id"
				>
					<template #cell-provider="{ row }">
						<span class="inline-flex items-center gap-1.5">
							<component :is="row.icon" class="size-5" />
							{{ row.display }}
						</span>
					</template>
					<template #cell-actions="{ row }">
						<Button
							v-if="auth.user.auth_providers.includes(row.id)"
							class="!w-full"
							@click="handleRemoveAuthProvider(row.id)"
						>
							<TrashIcon /> {{ formatMessage(commonMessages.removeButton) }}
						</Button>
						<ButtonLink
							v-else
							:href="`${getAuthUrl(row.id, '/settings/account')}&token=${auth.token}`"
							@click.prevent="linkProvider(row.id)"
						>
							<ExternalIcon /> {{ formatMessage(messages.providerAddButton) }}
						</ButtonLink>
					</template>
				</Table>
				<div class="self-end">
					<Button @click="$refs.manageProvidersModal.hide()">
						<XIcon />
						{{ formatMessage(commonMessages.closeButton) }}
					</Button>
				</div>
			</div>
		</NewModal>
		<section id="account-standing" class="universal-card">
			<h2 class="text-2xl">{{ formatMessage(messages.accountStandingTitle) }}</h2>
			<Admonition
				v-if="removedScopes.length > 0"
				type="warning"
				:header="formatMessage(messages.accountStandingRestrictedHeader)"
			>
				<div class="flex flex-col gap-2">
					<span>{{ formatMessage(messages.accountStandingRestrictedDescription) }}</span>
					<ul class="m-0 pl-5">
						<li v-for="scope in removedScopes" :key="scope.id">
							{{ formatMessage(scope.label) }}
						</li>
					</ul>
					<span v-if="auth.user.restriction?.reason">
						<span class="font-semibold">{{
							formatMessage(messages.accountStandingReasonLabel)
						}}</span>
						{{ auth.user.restriction.reason }}
					</span>
				</div>
			</Admonition>
			<p v-else class="m-0">{{ formatMessage(messages.accountStandingGood) }}</p>
		</section>
		<section class="universal-card">
			<h2 class="text-2xl">{{ formatMessage(messages.accountSecurityTitle) }}</h2>

			<div class="adjacent-input">
				<label for="theme-selector">
					<span class="label__title">{{ formatMessage(messages.emailFieldTitle) }}</span>
					<span class="label__description">{{
						formatMessage(messages.emailFieldDescription)
					}}</span>
				</label>
				<div>
					<Button @click="openChangeEmail">
						<template v-if="auth.user.email">
							<EditIcon />
							{{ formatMessage(messages.changeEmailButton) }}
						</template>
						<template v-else>
							<PlusIcon />
							{{ formatMessage(messages.addEmailButton) }}
						</template>
					</Button>
				</div>
			</div>
			<div class="adjacent-input">
				<label for="theme-selector">
					<span class="label__title">{{ formatMessage(messages.passwordFieldTitle) }}</span>
					<span v-if="auth.user.has_password" class="label__description">
						{{
							auth.user.auth_providers.length > 0
								? formatMessage(messages.passwordDescriptionChangeOrRemove)
								: formatMessage(messages.passwordDescriptionChange)
						}}
					</span>
					<span v-else class="label__description">
						{{ formatMessage(messages.passwordDescriptionSet) }}
					</span>
				</label>
				<div>
					<Button @click="openPasswordModal">
						<KeyIcon />
						<template v-if="auth.user.has_password">{{
							formatMessage(messages.changePasswordButton)
						}}</template>
						<template v-else> {{ formatMessage(messages.addPasswordButton) }} </template>
					</Button>
				</div>
			</div>
			<div class="adjacent-input">
				<label for="theme-selector">
					<span class="label__title">{{ formatMessage(messages.twoFactorFieldTitle) }}</span>
					<span class="label__description">{{
						formatMessage(messages.twoFactorFieldDescription)
					}}</span>
				</label>
				<div>
					<Button @click="showTwoFactorModal">
						<template v-if="auth.user.has_totp">
							<TrashIcon /> {{ formatMessage(messages.twoFactorRemoveButton) }}
						</template>
						<template v-else>
							<PlusIcon /> {{ formatMessage(messages.twoFactorSetupButton) }}
						</template>
					</Button>
				</div>
			</div>
			<div class="adjacent-input">
				<label for="theme-selector">
					<span class="label__title">{{ formatMessage(messages.manageProvidersFieldTitle) }}</span>
					<span class="label__description">{{
						formatMessage(messages.manageProvidersFieldDescription)
					}}</span>
				</label>
				<div>
					<Button @click="openManageProviders">
						<SettingsIcon /> {{ formatMessage(messages.manageProvidersButton) }}
					</Button>
				</div>
			</div>
			<PasskeySettings />
		</section>

		<section id="data-export" class="universal-card">
			<h2>{{ formatMessage(messages.dataExportTitle) }}</h2>
			<p>{{ formatMessage(messages.dataExportDescription) }}</p>
			<ButtonLink v-if="generated" :href="generated" download="export.json">
				<DownloadIcon />
				{{ formatMessage(messages.downloadExportButton) }}
			</ButtonLink>
			<Button v-else :disabled="generatingExport" @click="exportData">
				<template v-if="generatingExport">
					<UpdatedIcon /> {{ formatMessage(messages.generatingExportButton) }}
				</template>
				<template v-else>
					<UpdatedIcon /> {{ formatMessage(messages.generateExportButton) }}
				</template>
			</Button>
		</section>

		<Toggle
			v-model="authenticationForManualUploads"
			@update:model-value="() => updatePreferences({ security: { require_reauth_for_manual_uploads: authenticationForManualUploads.value }})"
		/>

		<section id="delete-account" class="universal-card">
			<h2>{{ formatMessage(messages.deleteAccountSectionTitle) }}</h2>
			<p>{{ formatMessage(messages.deleteAccountSectionDescription) }}</p>
			<Button type="colored" color="red" native-type="button" @click="openDeleteAccount">
				<TrashIcon />
				{{ formatMessage(messages.deleteAccountButton) }}
			</Button>
		</section>
	</div>
</template>

<script setup>
import { getApiErrorMessage } from '@modrinth/api-client'
import {
	CheckIcon,
	DownloadIcon,
	EditIcon,
	ExternalIcon,
	LeftArrowIcon,
	PlusIcon,
	RightArrowIcon,
	SaveIcon,
	SettingsIcon,
	TrashIcon,
	UpdatedIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	ButtonLink,
	commonMessages,
	ConfirmModal,
	defineMessages,
	getRemovedScopes,
	injectNotificationManager, injectUserPreferences,
	Input,
	IntlFormatted,
	NewModal,
	Table, Toggle,
	useVIntl,
} from '@modrinth/ui'
import KeyIcon from 'assets/icons/auth/key.svg'
import DiscordIcon from 'assets/icons/auth/sso-discord.svg'
import GithubIcon from 'assets/icons/auth/sso-github.svg'
import GitLabIcon from 'assets/icons/auth/sso-gitlab.svg'
import GoogleIcon from 'assets/icons/auth/sso-google.svg'
import MicrosoftIcon from 'assets/icons/auth/sso-microsoft.svg'
import SteamIcon from 'assets/icons/auth/sso-steam.svg'
import QrcodeVue from 'qrcode.vue'
import { computed, nextTick, watch } from 'vue'

import PasskeySettings from '~/components/ui/auth/PasskeySettings.vue'
import TwoFactorAuthCodeInput from '~/components/ui/auth/TwoFactorAuthCodeInput.vue'
import { forgetStoredAccount, isSessionYoung } from '~/composables/accounts.ts'
import { getAuthUrl, removeAuthProvider } from '~/composables/auth.ts'
import { useAuthCookie } from '~/composables/auth-cookie.ts'
import {
	ensurePrivileged,
	isReauthCancelled,
	requestReauth,
	runPrivileged,
} from '~/composables/reauth.ts'
import {saveFeatureFlags} from "~/composables/featureFlags.ts";

definePageMeta({
	middleware: 'auth',
})

const { addNotification } = injectNotificationManager()
const { preferences, isLoading, updatePreferences } = injectUserPreferences()
const auth = await useAuth()

const { formatMessage } = useVIntl()

const removedScopes = computed(() => getRemovedScopes(auth.value.user?.restriction?.removed_perms))

const messages = defineMessages({
	accountStandingTitle: {
		id: 'settings.account.standing.title',
		defaultMessage: 'Account standing',
	},
	accountStandingGood: {
		id: 'settings.account.standing.good',
		defaultMessage: 'Your account is in good standing.',
	},
	accountStandingRestrictedHeader: {
		id: 'settings.account.standing.restricted.header',
		defaultMessage: 'Your account has been restricted',
	},
	accountStandingRestrictedDescription: {
		id: 'settings.account.standing.restricted.description',
		defaultMessage: 'A moderator has removed the following permissions from your account:',
	},
	accountStandingReasonLabel: {
		id: 'settings.account.standing.reason-label',
		defaultMessage: 'Reason:',
	},
	deleteAccountConfirmTitle: {
		id: 'settings.account.delete.confirm.title',
		defaultMessage: 'Are you sure you want to delete your account?',
	},
	deleteAccountConfirmDescription: {
		id: 'settings.account.delete.confirm.description',
		defaultMessage:
			'This will **immediately delete all of your user data and follows**. This will not delete your projects. Deleting your account cannot be reversed.<br><br>If you need help with your account, get support on the [Modrinth Discord](https://discord.modrinth.com).',
	},
	deleteAccountConfirmProceed: {
		id: 'settings.account.delete.confirm.proceed',
		defaultMessage: 'Delete this account',
	},
	changeEmailHeaderChange: {
		id: 'settings.account.email.modal.header.change',
		defaultMessage: 'Change email',
	},
	changeEmailHeaderAdd: {
		id: 'settings.account.email.modal.header.add',
		defaultMessage: 'Add email',
	},
	emailNotPublicNotice: {
		id: 'settings.account.email.modal.notice',
		defaultMessage: 'Your account information is not displayed publicly.',
	},
	emailAddressLabel: {
		id: 'settings.account.email.field.label',
		defaultMessage: 'Email address',
	},
	emailAddressPlaceholder: {
		id: 'settings.account.email.field.placeholder',
		defaultMessage: 'Enter your email address...',
	},
	emailConfirmationSentTitle: {
		id: 'settings.account.email.confirmation-sent.title',
		defaultMessage: 'Check your inbox',
	},
	emailConfirmationSentText: {
		id: 'settings.account.email.confirmation-sent.text',
		defaultMessage:
			'We sent a confirmation link to {email}. Your account email will change once you open it.',
	},
	saveEmailButton: {
		id: 'settings.account.email.action.save',
		defaultMessage: 'Save email',
	},
	passwordHeaderRemove: {
		id: 'settings.account.password.modal.header.remove',
		defaultMessage: 'Remove password',
	},
	passwordHeaderChange: {
		id: 'settings.account.password.modal.header.change',
		defaultMessage: 'Change password',
	},
	passwordHeaderAdd: {
		id: 'settings.account.password.modal.header.add',
		defaultMessage: 'Add password',
	},
	passwordsDoNotMatchError: {
		id: 'settings.account.password.error.mismatch',
		defaultMessage: 'Input passwords do not match!',
	},
	confirmPasswordLabel: {
		id: 'settings.account.password.field.confirm-current.label',
		defaultMessage: 'Confirm password',
	},
	confirmPasswordDescription: {
		id: 'settings.account.password.field.confirm-current.description',
		defaultMessage: 'Please enter your password to proceed.',
	},
	oldPasswordLabel: {
		id: 'settings.account.password.field.old.label',
		defaultMessage: 'Old password',
	},
	confirmPasswordPlaceholder: {
		id: 'settings.account.password.field.confirm-current.placeholder',
		defaultMessage: 'Confirm password',
	},
	oldPasswordPlaceholder: {
		id: 'settings.account.password.field.old.placeholder',
		defaultMessage: 'Old password',
	},
	newPasswordLabel: {
		id: 'settings.account.password.field.new.label',
		defaultMessage: 'New password',
	},
	newPasswordPlaceholder: {
		id: 'settings.account.password.field.new.placeholder',
		defaultMessage: 'New password',
	},
	confirmNewPasswordLabel: {
		id: 'settings.account.password.field.confirm-new.label',
		defaultMessage: 'Confirm new password',
	},
	confirmNewPasswordPlaceholder: {
		id: 'settings.account.password.field.confirm-new.placeholder',
		defaultMessage: 'Confirm new password',
	},
	removePasswordButton: {
		id: 'settings.account.password.action.remove',
		defaultMessage: 'Remove password',
	},
	savePasswordButton: {
		id: 'settings.account.password.action.save',
		defaultMessage: 'Save password',
	},
	accountSecurityTitle: {
		id: 'settings.account.security.title',
		defaultMessage: 'Account security',
	},
	emailFieldTitle: {
		id: 'settings.account.security.email.title',
		defaultMessage: 'Email',
	},
	emailFieldDescription: {
		id: 'settings.account.security.email.description',
		defaultMessage: 'Changes the email associated with your account.',
	},
	changeEmailButton: {
		id: 'settings.account.security.email.action.change',
		defaultMessage: 'Change email',
	},
	addEmailButton: {
		id: 'settings.account.security.email.action.add',
		defaultMessage: 'Add email',
	},
	passwordFieldTitle: {
		id: 'settings.account.security.password.title',
		defaultMessage: 'Password',
	},
	passwordDescriptionChange: {
		id: 'settings.account.security.password.description.change',
		defaultMessage: 'Change the password used to login to your account.',
	},
	passwordDescriptionChangeOrRemove: {
		id: 'settings.account.security.password.description.change-or-remove',
		defaultMessage: 'Change or remove the password used to login to your account.',
	},
	passwordDescriptionSet: {
		id: 'settings.account.security.password.description.set',
		defaultMessage: 'Set a permanent password to login to your account.',
	},
	changePasswordButton: {
		id: 'settings.account.security.password.action.change',
		defaultMessage: 'Change password',
	},
	addPasswordButton: {
		id: 'settings.account.security.password.action.add',
		defaultMessage: 'Add password',
	},
	twoFactorFieldTitle: {
		id: 'settings.account.security.two-factor.title',
		defaultMessage: 'Two-factor authentication',
	},
	twoFactorFieldDescription: {
		id: 'settings.account.security.two-factor.description',
		defaultMessage: 'Add an additional layer of security to your account during login.',
	},
	twoFactorSetupButton: {
		id: 'settings.account.security.two-factor.action.setup',
		defaultMessage: 'Setup 2FA',
	},
	twoFactorSetupModalHeader: {
		id: 'settings.account.security.two-factor.modal.setup.header',
		defaultMessage: 'Setup 2FA',
	},
	twoFactorEnterCodeLabel: {
		id: 'settings.account.two-factor.field.code.label',
		defaultMessage: 'Enter two-factor code',
	},
	twoFactorEnterCodeDescription: {
		id: 'settings.account.two-factor.field.code.description',
		defaultMessage: 'Enter a code from your authenticator app, or use one of your backup codes.',
	},
	twoFactorIncorrectError: {
		id: 'settings.account.two-factor.error.incorrect-code',
		defaultMessage: 'The code entered is incorrect!',
	},
	twoFactorRemoveButton: {
		id: 'settings.account.security.two-factor.action.remove',
		defaultMessage: 'Remove 2FA',
	},
	twoFactorRemoveModalHeader: {
		id: 'settings.account.security.two-factor.modal.remove.header',
		defaultMessage: 'Remove 2FA',
	},
	twoFactorSetupIntro: {
		id: 'settings.account.two-factor.setup.intro',
		defaultMessage:
			'Two-factor authentication keeps your account secure by requiring access to a second device in order to sign in.',
	},
	twoFactorSetupScan: {
		id: 'settings.account.two-factor.setup.scan',
		defaultMessage:
			'Scan the QR code with <authy-link>Authy</authy-link>, <microsoft-authenticator-link>Microsoft Authenticator</microsoft-authenticator-link>, or any other 2FA app to begin.',
	},
	twoFactorManualSecretPrefix: {
		id: 'settings.account.two-factor.setup.manual-secret',
		defaultMessage: 'If the QR code does not scan, you can manually enter the secret:',
	},
	twoFactorVerifyCodeLabel: {
		id: 'settings.account.two-factor.verify.label',
		defaultMessage: 'Verify code',
	},
	twoFactorVerifyCodeDescription: {
		id: 'settings.account.two-factor.verify.description',
		defaultMessage: 'Enter the one-time code from authenticator to verify access.',
	},
	twoFactorBackupCodesIntro: {
		id: 'settings.account.two-factor.backup.intro',
		defaultMessage:
			'Download and save these back-up codes in a safe place. You can use these in-place of a 2FA code if you ever lose access to your device! You should protect these codes like your password.',
	},
	twoFactorBackupCodesSingleUse: {
		id: 'settings.account.two-factor.backup.single-use',
		defaultMessage: 'Backup codes can only be used once.',
	},
	completeSetupButton: {
		id: 'settings.account.button.complete-setup',
		defaultMessage: 'Complete setup',
	},
	manageProvidersModalHeader: {
		id: 'settings.account.providers.modal.header',
		defaultMessage: 'Authentication providers',
	},
	providersTableProvider: {
		id: 'settings.account.providers.table.provider',
		defaultMessage: 'Provider',
	},
	providersTableActions: {
		id: 'settings.account.providers.table.actions',
		defaultMessage: 'Actions',
	},
	providerAddButton: {
		id: 'settings.account.providers.action.add',
		defaultMessage: 'Add',
	},
	manageProvidersFieldTitle: {
		id: 'settings.account.security.providers.title',
		defaultMessage: 'Manage authentication providers',
	},
	manageProvidersFieldDescription: {
		id: 'settings.account.security.providers.description',
		defaultMessage:
			'Add or remove sign-on methods from your account, including GitHub, GitLab, Microsoft, Discord, Steam, and Google.',
	},
	manageProvidersButton: {
		id: 'settings.account.security.providers.action.manage',
		defaultMessage: 'Manage providers',
	},
	dataExportTitle: {
		id: 'settings.account.data-export.title',
		defaultMessage: 'Data export',
	},
	dataExportDescription: {
		id: 'settings.account.data-export.description',
		defaultMessage:
			'Request a copy of all your personal data you have uploaded to Modrinth. This may take several minutes to complete.',
	},
	downloadExportButton: {
		id: 'settings.account.data-export.action.download',
		defaultMessage: 'Download export',
	},
	generatingExportButton: {
		id: 'settings.account.data-export.action.generating',
		defaultMessage: 'Generating export...',
	},
	generateExportButton: {
		id: 'settings.account.data-export.action.generate',
		defaultMessage: 'Generate export',
	},
	deleteAccountSectionTitle: {
		id: 'settings.account.delete.section.title',
		defaultMessage: 'Delete account',
	},
	deleteAccountSectionDescription: {
		id: 'settings.account.delete.section.description',
		defaultMessage:
			'Once you delete your account, there is no going back. Deleting your account will remove all attached data, excluding projects, from our servers.',
	},
	deleteAccountButton: {
		id: 'settings.account.delete.section.action',
		defaultMessage: 'Delete account',
	},
})

const changeEmailModal = ref()
const manageProvidersModal = ref()
const modal_confirm = ref()
const email = ref(auth.value.user.email)
const authenticationForManualUploads = ref(false)

async function openChangeEmail() {
	if (!(await ensurePrivileged())) return
	changeEmailModal.value.show()
}

async function openManageProviders() {
	if (!(await ensurePrivileged())) return
	manageProvidersModal.value.show()
}

async function openDeleteAccount() {
	if (!(await ensurePrivileged())) return
	modal_confirm.value.show()
}

async function saveEmail() {
	if (!email.value) {
		return
	}

	startLoading()
	try {
		await runPrivileged(async () => {
			await useBaseFetch(`auth/email`, {
				method: 'PATCH',
				body: {
					email: email.value,
				},
			})
		})
		changeEmailModal.value.hide()
		addNotification({
			title: formatMessage(messages.emailConfirmationSentTitle),
			text: formatMessage(messages.emailConfirmationSentText, { email: email.value }),
			type: 'success',
		})
	} catch (err) {
		if (!isReauthCancelled(err)) {
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: getApiErrorMessage(err),
				type: 'error',
			})
		}
	}
	stopLoading()
}

async function linkProvider(provider) {
	const url = getAuthUrl(provider, '/settings/account')
	if (isSessionYoung(auth.value.token) !== true) {
		try {
			await requestReauth()
		} catch (error) {
			if (isReauthCancelled(error)) {
				return
			}
			throw error
		}
	}
	window.location.href = `${url}&token=${auth.value.token}`
}

async function handleRemoveAuthProvider(provider) {
	try {
		await removeAuthProvider(provider)
	} catch (error) {
		if (isReauthCancelled(error)) {
			return
		}
		handleError(error)
	}
}

const managePasswordModal = ref()
const removePasswordMode = ref(false)
const oldPassword = ref('')
const newPassword = ref('')
const confirmNewPassword = ref('')

async function openPasswordModal() {
	if (!(await ensurePrivileged())) return
	oldPassword.value = ''
	newPassword.value = ''
	confirmNewPassword.value = ''
	removePasswordMode.value = false
	managePasswordModal.value.show()
}

async function savePassword() {
	if (newPassword.value !== confirmNewPassword.value) {
		return
	}

	startLoading()
	try {
		await runPrivileged(async () => {
			await useBaseFetch(`auth/password`, {
				method: 'PATCH',
				body: {
					old_password: auth.value.user.has_password ? oldPassword.value : null,
					new_password: removePasswordMode.value ? null : newPassword.value,
				},
			})
		})
		managePasswordModal.value.hide()
		await useAuth(auth.value.token)
	} catch (err) {
		if (!isReauthCancelled(err)) {
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: getApiErrorMessage(err),
				type: 'error',
			})
		}
	}
	stopLoading()
}

const manageTwoFactorModal = ref()
const twoFactorSecret = ref(null)
const twoFactorFlow = ref(null)
const twoFactorStep = ref(0)
const twoFactorCodeInput = ref()
const removeTwoFactorCodeInput = ref()
const twoFactorSubmitting = ref(false)
async function showTwoFactorModal() {
	if (!(await ensurePrivileged())) return
	twoFactorStep.value = 0
	twoFactorCode.value = ''
	twoFactorIncorrect.value = false
	if (auth.value.user.has_totp) {
		await nextTick()
		removeTwoFactorCodeInput.value?.clear()
		manageTwoFactorModal.value.show()
		return
	}

	twoFactorSecret.value = null
	twoFactorFlow.value = null
	backupCodes.value = []

	startLoading()
	try {
		await runPrivileged(async () => {
			const res = await useBaseFetch('auth/2fa/get_secret', {
				method: 'POST',
			})

			twoFactorSecret.value = res.secret
			twoFactorFlow.value = res.flow
		})
	} catch (err) {
		stopLoading()
		if (isReauthCancelled(err)) {
			return
		}
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: getApiErrorMessage(err),
			type: 'error',
		})
	}
	stopLoading()
	manageTwoFactorModal.value.show()
}

const twoFactorIncorrect = ref(false)
const twoFactorCode = ref('')
const backupCodes = ref([])

watch(twoFactorStep, async (step) => {
	twoFactorCode.value = ''
	twoFactorIncorrect.value = false
	if (step !== 1) {
		return
	}

	await nextTick()
	twoFactorCodeInput.value?.focus()
})

async function verifyTwoFactorCode() {
	if (twoFactorSubmitting.value || !/^\d{6}$/.test(twoFactorCode.value)) return
	twoFactorSubmitting.value = true
	twoFactorIncorrect.value = false
	startLoading()
	try {
		await runPrivileged(async () => {
			const res = await useBaseFetch('auth/2fa', {
				method: 'POST',
				body: {
					code: twoFactorCode.value ? twoFactorCode.value : '',
					flow: twoFactorFlow.value,
				},
			})

			backupCodes.value = res.backup_codes
			twoFactorStep.value = 2
		})
		await useAuth(auth.value.token)
	} catch (err) {
		if (!isReauthCancelled(err)) {
			twoFactorIncorrect.value = true
		}
	} finally {
		twoFactorSubmitting.value = false
		stopLoading()
	}
}

async function removeTwoFactor() {
	if (twoFactorSubmitting.value || !twoFactorCode.value) return
	twoFactorSubmitting.value = true
	twoFactorIncorrect.value = false
	startLoading()
	try {
		await runPrivileged(async () => {
			await useBaseFetch('auth/2fa', {
				method: 'DELETE',
				body: {
					code: twoFactorCode.value ? twoFactorCode.value.toString() : '',
				},
			})
		})
		manageTwoFactorModal.value.hide()
		await useAuth(auth.value.token)
	} catch (err) {
		if (!isReauthCancelled(err)) {
			twoFactorIncorrect.value = true
		}
	} finally {
		twoFactorSubmitting.value = false
		stopLoading()
	}
}

const authProviders = [
	{
		id: 'github',
		display: 'GitHub',
		icon: GithubIcon,
	},
	{
		id: 'gitlab',
		display: 'GitLab',
		icon: GitLabIcon,
	},
	{
		id: 'steam',
		display: 'Steam',
		icon: SteamIcon,
	},
	{
		id: 'discord',
		display: 'Discord',
		icon: DiscordIcon,
	},
	{
		id: 'microsoft',
		display: 'Microsoft',
		icon: MicrosoftIcon,
	},
	{
		id: 'google',
		display: 'Google',
		icon: GoogleIcon,
	},
]
const manageProvidersColumns = computed(() => [
	{
		key: 'provider',
		label: formatMessage(messages.providersTableProvider),
	},
	{
		key: 'actions',
		label: formatMessage(messages.providersTableActions),
		align: 'right',
		width: '10rem',
	},
])

async function deleteAccount() {
	startLoading()
	try {
		await runPrivileged(async () => {
			await useBaseFetch(`user/${auth.value.user.id}`, {
				method: 'DELETE',
			})
		})
	} catch (err) {
		if (isReauthCancelled(err)) {
			stopLoading()
			return
		}
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: getApiErrorMessage(err),
			type: 'error',
		})
	}

	forgetStoredAccount(auth.value.user.id)
	useAuthCookie().value = null
	window.location.href = '/'

	stopLoading()
}

const generatingExport = ref(false)
const generated = ref()
async function exportData() {
	startLoading()
	generatingExport.value = true
	try {
		const res = await useBaseFetch('gdpr/export', {
			method: 'POST',
			internal: true,
		})

		const jsonString = JSON.stringify(res, null, 2)

		const blob = new Blob([jsonString], { type: 'application/json' })
		generated.value = URL.createObjectURL(blob)
	} catch (err) {
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: getApiErrorMessage(err),
			type: 'error',
		})
	}

	generatingExport.value = false
	stopLoading()
}
</script>
<style scoped>
canvas {
	margin: 0 auto;
	border-radius: var(--size-rounded-card);
}
</style>
