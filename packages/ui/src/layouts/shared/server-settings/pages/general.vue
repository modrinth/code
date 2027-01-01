<template>
	<div class="relative h-full w-full">
		<div v-if="data" class="flex h-full w-full flex-col">
			<div class="flex flex-col gap-6">
				<div class="flex flex-col-reverse justify-start gap-6 sm:flex-row sm:gap-16">
					<div class="flex min-w-0 max-w-[500px] grow flex-col gap-6">
						<!-- Server name -->
						<div class="flex flex-col gap-2.5">
							<label for="server-name-field" class="flex flex-col gap-2 self-start">
								<span class="text-lg font-semibold text-contrast">Server name</span>
							</label>
							<div class="flex flex-col gap-2.5">
								<Input
									id="server-name-field"
									v-model="serverName"
									v-tooltip="advancedActionTooltip"
									wrapper-class="w-full"
									:maxlength="48"
									:disabled="!canUseAdvancedSettings"
									@keyup.enter="!serverName && saveGeneral"
								/>
								<span>This name is only visible on Modrinth.</span>
								<div class="text-red font-medium">
									<span v-if="!isValidServerName"> Server name cannot be empty. </span>
								</div>
							</div>
						</div>

						<!-- Hostname -->
						<div class="flex flex-col gap-2.5">
							<label for="server-subdomain" class="flex flex-col gap-2 self-start">
								<span class="text-lg font-semibold text-contrast">Hostname</span>
							</label>
							<Input
								id="server-subdomain"
								v-model="serverSubdomain"
								v-tooltip="advancedActionTooltip"
								placeholder="my-server"
								:maxlength="32"
								:disabled="!canUseAdvancedSettings"
								:error="showSubdomainErrors || subdomainAvailability === 'taken'"
								wrapper-class="w-full"
								autocomplete="off"
								autocapitalize="none"
								autocorrect="off"
								:spellcheck="false"
								@input="onSubdomainInput"
								@blur="subdomainTouched = true"
								@keyup.enter="saveGeneral"
							>
								<template #suffix>.modrinth.gg</template>
							</Input>
							<span>Your friends can connect to your server using this address.</span>
							<div v-if="showSubdomainErrors" class="text-red font-medium">
								<span v-if="!isValidLengthSubdomain">
									Subdomain must be at least 5 characters long.
								</span>
								<span v-if="!isValidCharsSubdomain">
									Subdomain can only contain alphanumeric characters and dashes.
								</span>
							</div>
							<span v-else-if="subdomainAvailability === 'checking'" class="text-secondary">
								Checking availability...
							</span>
							<span
								v-else-if="subdomainAvailability === 'available'"
								class="text-green font-medium"
							>
								This subdomain is available.
							</span>
							<span v-else-if="subdomainAvailability === 'taken'" class="text-red font-medium">
								This subdomain is already in use.
							</span>
						</div>
					</div>

					<EditServerIcon
						v-if="!data.is_medal"
						:can-edit="canSetup"
						:permission-denied-message="permissionDeniedMessage"
					/>
				</div>

				<div class="flex flex-col gap-2.5">
					<span class="text-lg font-semibold text-contrast">
						{{ formatMessage(messages.updateChannel) }}
					</span>
					<SegmentedControl
						v-model="updateChannel"
						:items="updateChannelOptions"
						:format-label="formatUpdateChannelLabel"
						:disabled-items="canSetup ? [] : updateChannelOptions"
						:disabled-tooltip="permissionDeniedMessage"
						:aria-label="formatMessage(messages.selectUpdateChannelAriaLabel)"
					/>
					<span>{{ formatUpdateChannelDescription(updateChannel) }}</span>
				</div>

				<div class="flex items-center justify-between gap-2">
					<label for="auto-restart-on-crash" class="flex flex-col gap-1">
						<span class="text-lg font-semibold text-contrast">
							{{ formatMessage(messages.autoRestartOnCrashTitle) }}
						</span>
						<span>{{ formatMessage(messages.autoRestartOnCrashDescription) }}</span>
					</label>
					<div v-tooltip="canUsePowerActions ? undefined : permissionDeniedMessage">
						<Toggle
							id="auto-restart-on-crash"
							v-model="autoRestartOnCrash"
							class="flex-none"
							:disabled="!canUsePowerActions"
						/>
					</div>
				</div>

				<!-- preferences -->
				<div
					v-for="(prefConfig, key) in preferences"
					:key="key"
					class="flex items-center justify-between gap-2"
				>
					<label :for="`pref-${key}`" class="flex flex-col gap-1">
						<div class="flex flex-row items-center gap-2">
							<span class="text-lg font-semibold text-contrast">{{ prefConfig.displayName }}</span>
							<div
								v-if="!prefConfig.implemented"
								class="hidden items-center gap-1 rounded-full bg-surface-2 p-1 px-1.5 text-xs font-semibold sm:flex"
							>
								Coming Soon
							</div>
						</div>
						<span>{{ prefConfig.description }}</span>
					</label>
					<div v-tooltip="getPreferenceTooltip(key)">
						<Toggle
							:id="`pref-${key}`"
							:model-value="getPreferenceValue(key)"
							class="flex-none"
							:disabled="!prefConfig.implemented || isPreferenceForcedByFeatureFlag(key)"
							@update:model-value="(value) => setPreferenceValue(key, !!value)"
						/>
					</div>
				</div>

				<!-- Info -->
				<div class="flex flex-col gap-2.5 pb-10">
					<div class="text-lg m-0 font-semibold text-contrast">Info</div>
					<div
						class="card-surface flex flex-col gap-2.5 rounded-[20px] border-surface-5 p-4"
						:class="{ 'bg-surface-2': !isApp, 'shadow-none': isApp }"
					>
						<div
							v-for="property in visibleInfoProperties"
							:key="property.name"
							class="flex flex-col gap-1.5 sm:flex-row sm:items-start sm:justify-between sm:gap-4"
						>
							<span class="sm:mt-1">{{ property.name }}</span>
							<CopyCode v-if="property.type === 'copy'" :text="property.value" />
							<div
								v-else-if="property.type === 'specs'"
								class="flex flex-col text-sm leading-5 break-words sm:items-end sm:text-right"
							>
								<span v-for="line in property.lines" :key="line">{{ line }}</span>
							</div>
							<span v-else class="text-sm break-words sm:text-right">{{ property.value }}</span>
						</div>
					</div>
				</div>
			</div>
		</div>
		<div v-else />
		<SaveBanner
			:is-visible="(!!hasUnsavedChanges && !!isValidServerName) || isUpdating"
			:server-id="serverId"
			:is-updating="isUpdating || busyReasons.length > 0"
			:save="saveGeneral"
			:reset="resetGeneral"
		/>
	</div>
</template>

<script setup lang="ts">
import type { Archon, Labrinth } from '@modrinth/api-client'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { refDebounced } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

import { CopyCode, Input, Toggle } from '#ui/components'
import SegmentedControl from '#ui/components/base/tabs/SegmentedControl.vue'
import EditServerIcon from '#ui/components/servers/edit-server-icon/EditServerIcon.vue'
import SaveBanner from '#ui/components/servers/SaveBanner.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { useServerPermissions } from '#ui/composables/server-permissions'
import { useServerPreferences } from '#ui/composables/server-preferences'
import { injectServerSettings } from '#ui/layouts/shared/server-settings/providers/server-settings'
import {
	injectModrinthClient,
	injectModrinthServerContext,
	injectNotificationManager,
	injectPageContext,
} from '#ui/providers'

const { addNotification } = injectNotificationManager()
const client = injectModrinthClient()
const { server: data, serverId, worldId, serverFull, busyReasons } = injectModrinthServerContext()
const { isApp } = injectServerSettings()
const { featureFlags } = injectPageContext()
const queryClient = useQueryClient()
const { canUseAdvancedSettings, canSetup, canUsePowerActions, permissionDeniedMessage } =
	useServerPermissions()
const advancedActionTooltip = computed(() =>
	canUseAdvancedSettings.value ? undefined : permissionDeniedMessage.value,
)

const serverName = ref(data.value?.name)
const serverSubdomain = ref(data.value?.net?.domain ?? '')

watch(data, (newData) => {
	if (newData) {
		serverName.value = newData.name
		serverSubdomain.value = newData.net?.domain ?? ''
	}
})
const isValidLengthSubdomain = computed(() => serverSubdomain.value.length >= 5)
const isValidCharsSubdomain = computed(
	() => !serverSubdomain.value || /^[a-zA-Z0-9-]+$/.test(serverSubdomain.value),
)
const isValidSubdomain = computed(() => isValidLengthSubdomain.value && isValidCharsSubdomain.value)
const subdomainTouched = ref(false)
const showSubdomainErrors = computed(
	() => !isValidSubdomain.value && (subdomainTouched.value || !isValidCharsSubdomain.value),
)

function onSubdomainInput(event: Event) {
	const target = event.target as HTMLInputElement
	const sanitized = target.value.toLowerCase().replace(/[^a-z0-9-]/g, '')
	if (sanitized === target.value) return
	const caret = Math.max(
		0,
		(target.selectionStart ?? target.value.length) - (target.value.length - sanitized.length),
	)
	target.value = sanitized
	target.setSelectionRange(caret, caret)
	serverSubdomain.value = sanitized
}

const debouncedSubdomain = refDebounced(serverSubdomain, 400)
const isSubdomainChanged = computed(() => serverSubdomain.value !== data.value?.net?.domain)
const subdomainAvailabilityQuery = useQuery({
	queryKey: computed(() => ['servers', 'subdomain', 'availability', debouncedSubdomain.value]),
	queryFn: () => client.archon.servers_v0.checkSubdomainAvailability(debouncedSubdomain.value),
	enabled: computed(
		() =>
			isValidSubdomain.value &&
			isSubdomainChanged.value &&
			debouncedSubdomain.value === serverSubdomain.value,
	),
})
const subdomainAvailability = computed<'checking' | 'available' | 'taken' | null>(() => {
	if (!isValidSubdomain.value || !isSubdomainChanged.value) return null
	if (debouncedSubdomain.value !== serverSubdomain.value) return 'checking'
	const result = subdomainAvailabilityQuery.data.value
	if (result) return result.available ? 'available' : 'taken'
	return subdomainAvailabilityQuery.isFetching.value ? 'checking' : null
})

type UpdateChannel = Archon.Servers.v1.ReleaseChannel
const updateChannelOptions: UpdateChannel[] = ['release', 'beta', 'alpha']

const worldUpdateChannel = computed<UpdateChannel>(
	() =>
		serverFull.value?.worlds.find((world) => world.id === worldId.value)?.update_channel ??
		'release',
)
const updateChannel = ref<UpdateChannel>(worldUpdateChannel.value)

watch(worldUpdateChannel, (channel) => {
	updateChannel.value = channel
})

const serverAutoRestartOnCrash = computed(() => serverFull.value?.auto_restart_on_crash ?? false)
const autoRestartOnCrash = ref(serverAutoRestartOnCrash.value)

watch(serverAutoRestartOnCrash, (enabled) => {
	autoRestartOnCrash.value = enabled
})

function formatUpdateChannelLabel(channel: UpdateChannel) {
	switch (channel) {
		case 'release':
			return formatMessage(messages.updateChannelRelease)
		case 'beta':
			return formatMessage(messages.updateChannelBeta)
		case 'alpha':
			return formatMessage(messages.updateChannelAlpha)
	}
}

function formatUpdateChannelDescription(channel: UpdateChannel) {
	switch (channel) {
		case 'release':
			return formatMessage(messages.updateChannelReleaseDescription)
		case 'beta':
			return formatMessage(messages.updateChannelBetaDescription)
		case 'alpha':
			return formatMessage(messages.updateChannelAlphaDescription)
	}
}

const isUpdating = ref(false)
const isValidServerName = computed(() => (serverName.value?.length ?? 0) > 0)

// Preferences
const { formatMessage } = useVIntl()
const messages = defineMessages({
	updateChannel: {
		id: 'hosting.settings.update-channel',
		defaultMessage: 'Update channel',
	},
	updateChannelRelease: {
		id: 'hosting.settings.update-channel.release',
		defaultMessage: 'Release',
	},
	updateChannelBeta: {
		id: 'hosting.settings.update-channel.beta',
		defaultMessage: 'Beta',
	},
	updateChannelAlpha: {
		id: 'hosting.settings.update-channel.alpha',
		defaultMessage: 'Alpha',
	},
	updateChannelReleaseDescription: {
		id: 'hosting.settings.update-channel.release.description',
		defaultMessage: 'Only release versions will be shown as available updates.',
	},
	updateChannelBetaDescription: {
		id: 'hosting.settings.update-channel.beta.description',
		defaultMessage: 'Release and beta versions will be shown as available updates.',
	},
	updateChannelAlphaDescription: {
		id: 'hosting.settings.update-channel.alpha.description',
		defaultMessage: 'Release, beta, and alpha versions will be shown as available updates.',
	},
	selectUpdateChannelAriaLabel: {
		id: 'hosting.settings.update-channel.select',
		defaultMessage: 'Select update channel',
	},
	autoRestartOnCrashTitle: {
		id: 'hosting.settings.auto-restart-on-crash.title',
		defaultMessage: 'Restart on crash',
	},
	autoRestartOnCrashDescription: {
		id: 'hosting.settings.auto-restart-on-crash.description',
		defaultMessage: 'Automatically restart your server when it crashes after starting.',
	},
	environmentChangesTitle: {
		id: 'hosting.settings.warn-environment-changes.title',
		defaultMessage: 'Warn about incompatible or required content',
	},
	environmentChangesDescription: {
		id: 'hosting.settings.warn-environment-changes.description',
		defaultMessage:
			'Ask for confirmation before enabling content on an unsupported side or disabling it on a required side.',
	},
})
const preferences = computed(() => ({
	warnOnIncompatibleContent: {
		displayName: formatMessage(messages.environmentChangesTitle),
		description: formatMessage(messages.environmentChangesDescription),
		implemented: true,
	},
	hideSubdomainLabel: {
		displayName: 'Hide subdomain label',
		description: 'When enabled, the subdomain label will be hidden from the server header.',
		implemented: true,
	},
	ramAsNumber: {
		displayName: 'RAM as bytes',
		description: 'Show RAM usage in bytes instead of a percentage.',
		implemented: true,
	},
}))

type PreferenceKeys = keyof typeof preferences.value
const preferenceKeys = Object.keys(preferences.value) as PreferenceKeys[]

type UserPreferences = {
	[K in PreferenceKeys]: boolean
}

const userPreferences = useServerPreferences(serverId)

const newUserPreferences = ref<UserPreferences>(JSON.parse(JSON.stringify(userPreferences.value)))

const isRamAsBytesForcedByFeatureFlag = computed(
	() => featureFlags?.serverRamAsBytesAlwaysOn?.value ?? false,
)

const isPreferenceForcedByFeatureFlag = (key: string) =>
	key === 'ramAsNumber' && isRamAsBytesForcedByFeatureFlag.value

const getPreferenceTooltip = (key: string) =>
	isPreferenceForcedByFeatureFlag(key)
		? 'Feature flag enabled to always show RAM as bytes.'
		: undefined

const getPreferenceValue = (key: string) =>
	isPreferenceForcedByFeatureFlag(key) ? true : newUserPreferences.value[key as PreferenceKeys]

const setPreferenceValue = (key: string, value: boolean) => {
	if (isPreferenceForcedByFeatureFlag(key)) {
		return
	}
	newUserPreferences.value[key as PreferenceKeys] = value
}

const { data: subscriptions } = useQuery({
	queryKey: ['billing', 'subscriptions'],
	queryFn: () => client.labrinth.billing_internal.getSubscriptions(),
})

const { data: products } = useQuery({
	queryKey: ['billing', 'products'],
	queryFn: () => client.labrinth.billing_internal.getProducts(),
})

const serverSubscription = computed(() =>
	subscriptions.value?.find(
		(subscription) =>
			subscription.metadata?.type === 'pyro' && subscription.metadata.id === serverId,
	),
)

const serverProduct = computed(() =>
	products.value?.find((product) =>
		product.prices.some((price) => price.id === serverSubscription.value?.price_id),
	),
)

const formatSpecNumber = (value: number) =>
	Number.isInteger(value) ? String(value) : value.toFixed(1)

const getServerSpecs = (product?: Labrinth.Billing.Internal.Product | null) => {
	const metadata = product?.metadata
	if (!metadata || (metadata.type !== 'pyro' && metadata.type !== 'medal')) {
		return null
	}

	const sharedCpus = formatSpecNumber(metadata.cpu / 2)
	const burstCpus = formatSpecNumber(metadata.cpu)
	const ramGb = formatSpecNumber(metadata.ram / 1024)
	const swapGb = formatSpecNumber(metadata.swap / 1024)
	const storageGb = formatSpecNumber(metadata.storage / 1024)

	return {
		sharedCpus,
		burstCpus,
		ramGb,
		swapGb,
		storageGb,
	}
}

const serverHostname = computed(() =>
	serverSubdomain.value ? `${serverSubdomain.value}.modrinth.gg` : 'Unknown',
)

const serverSpecs = computed(() => getServerSpecs(serverProduct.value))

type InfoProperty =
	| {
			name: string
			value: string
			type: 'copy'
	  }
	| {
			name: string
			value: string
			type: 'text'
	  }
	| {
			name: string
			value: string
			type: 'specs'
			lines: string[]
	  }

// Info properties
const infoProperties = computed<InfoProperty[]>(() => [
	{ name: 'Server ID', value: serverId ?? 'Unknown', type: 'copy' },
	{ name: 'Node', value: data.value?.node?.instance ?? 'Unknown', type: 'copy' },
	{ name: 'Hostname', value: serverHostname.value, type: 'copy' },
	{
		name: 'Server specs',
		value: serverSpecs.value ? 'Available' : 'Unknown',
		type: 'specs',
		lines: serverSpecs.value
			? [
					`${serverSpecs.value.sharedCpus} Shared CPU${Number(serverSpecs.value.sharedCpus) > 1 ? 's' : ''} (Bursts up to ${serverSpecs.value.burstCpus} CPUs)`,
					`${serverSpecs.value.ramGb} GB RAM`,
					`${serverSpecs.value.swapGb} GB Swap`,
					`${serverSpecs.value.storageGb} GB SSD`,
				]
			: [],
	},
])

const visibleInfoProperties = computed(() =>
	infoProperties.value.filter((property) => property.value !== 'Unknown'),
)

// Unsaved changes tracking (API fields + preferences)
const hasServerSettingsChanges = computed(
	() =>
		(serverName.value && serverName.value !== data.value?.name) ||
		serverSubdomain.value !== data.value?.net?.domain,
)
const hasPreferenceChanges = computed(() =>
	preferenceKeys.some((key) => newUserPreferences.value[key] !== userPreferences.value[key]),
)
const hasUpdateChannelChanges = computed(() => updateChannel.value !== worldUpdateChannel.value)
const hasAutoRestartOnCrashChanges = computed(
	() => autoRestartOnCrash.value !== serverAutoRestartOnCrash.value,
)
const hasUnsavedChanges = computed(
	() =>
		hasServerSettingsChanges.value ||
		hasPreferenceChanges.value ||
		hasUpdateChannelChanges.value ||
		hasAutoRestartOnCrashChanges.value,
)

const saveGeneral = async () => {
	subdomainTouched.value = true
	if (!isValidServerName.value || !isValidSubdomain.value) return
	if (hasServerSettingsChanges.value && !canUseAdvancedSettings.value) return
	if (hasUpdateChannelChanges.value && !canSetup.value) return
	if (hasAutoRestartOnCrashChanges.value && !canUsePowerActions.value) return

	try {
		isUpdating.value = true
		if (serverName.value !== data.value?.name) {
			await client.archon.servers_v0.updateName(serverId, serverName.value ?? '')
		}
		if (serverSubdomain.value !== data.value?.net?.domain) {
			try {
				const result = await client.archon.servers_v0.checkSubdomainAvailability(
					serverSubdomain.value,
				)
				const available = result.available

				if (!available) {
					addNotification({
						type: 'error',
						title: 'Subdomain not available',
						text: 'The subdomain you entered is already in use.',
					})
					return
				}

				await client.archon.servers_v0.changeSubdomain(serverId, serverSubdomain.value)
			} catch (error) {
				console.error('Error checking subdomain availability:', error)
				addNotification({
					type: 'error',
					title: 'Error checking availability',
					text: 'Failed to verify if the subdomain is available.',
				})
				return
			}
		}

		if (hasUpdateChannelChanges.value && worldId.value) {
			await client.archon.servers_v1.patchWorld(serverId, worldId.value, {
				update_channel: updateChannel.value,
			})
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: ['servers', 'v1', 'detail', serverId] }),
				queryClient.invalidateQueries({ queryKey: ['content', 'list', 'v1', serverId] }),
			])
		}

		if (hasAutoRestartOnCrashChanges.value) {
			await client.archon.servers_v1.patchServer(serverId, {
				auto_restart_on_crash: autoRestartOnCrash.value,
			})
			await queryClient.invalidateQueries({ queryKey: ['servers', 'v1', 'detail', serverId] })
		}

		// Save preferences to localStorage
		for (const key of preferenceKeys) userPreferences.value[key] = newUserPreferences.value[key]

		await queryClient.invalidateQueries({
			queryKey: ['servers', 'detail', serverId],
		})
		addNotification({
			type: 'success',
			title: 'Server settings updated',
			text: 'Your server settings were successfully changed.',
		})
	} catch (error) {
		console.error(error)
		addNotification({
			type: 'error',
			title: 'Failed to update server settings',
			text: 'An error occurred while attempting to update your server settings.',
		})
	} finally {
		isUpdating.value = false
	}
}

const resetGeneral = () => {
	serverName.value = data.value?.name || ''
	serverSubdomain.value = data.value?.net?.domain ?? ''
	subdomainTouched.value = false
	newUserPreferences.value = { ...userPreferences.value }
	updateChannel.value = worldUpdateChannel.value
	autoRestartOnCrash.value = serverAutoRestartOnCrash.value
}
</script>
