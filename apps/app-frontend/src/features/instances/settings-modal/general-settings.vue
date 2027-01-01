<script setup lang="ts">
import type { IconConfig } from '@modrinth/api-client'
import { CopyIcon, SpinnerIcon, TrashIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	injectFilePicker,
	injectNotificationManager,
	Input,
	InstanceIconPicker,
	SegmentedControl,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, type Ref, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import IconEditorModal from '@/components/ui/instance_settings/InstanceIconEditorModal.vue'
import ConfirmDeleteInstanceModal from '@/components/ui/modal/ConfirmDeleteInstanceModal.vue'
import { injectInstanceActions } from '@/features/instances/instance-actions/context'
import { edit, edit_icon, getInstanceIconUrl, remove } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'

import { injectInstanceSettings } from './instance-settings-context'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const filePicker = injectFilePicker()
const router = useRouter()
const queryClient = useQueryClient()
const { duplicateInstance: openDuplicateModal } = injectInstanceActions()

const deleteConfirmModal = ref()
const iconEditorModal = ref<InstanceType<typeof IconEditorModal> | null>(null)

const { instance, closeModal } = injectInstanceSettings()
type ReleaseChannel = GameInstance['update_channel']
const releaseChannelOptions: ReleaseChannel[] = ['release', 'beta', 'alpha']

const title = ref(instance.value.name)
const icon: Ref<string | undefined> = ref(instance.value.icon_path)
const iconConfig = ref<IconConfig | null>(instance.value.icon_config ?? null)
const randomizingIcon = ref(false)
const savingReleaseChannel = ref(false)
const selectedReleaseChannel = ref<ReleaseChannel>(instance.value.update_channel)
const releaseChannelDisabledItems = computed<ReleaseChannel[]>(() =>
	savingReleaseChannel.value ? [...releaseChannelOptions] : [],
)

const installing = computed(() => instance.value.install_stage !== 'installed')
const duplicateDisabledTooltip = computed(() => {
	if (instance.value.quarantined) return formatMessage(messages.duplicateButtonTooltipLocked)
	return installing.value ? formatMessage(messages.duplicateButtonTooltipInstalling) : null
})

watch(
	() => [instance.value.id, instance.value.icon_path, instance.value.icon_config] as const,
	() => {
		icon.value = instance.value.icon_path
		iconConfig.value = instance.value.icon_config ?? null
	},
)

function duplicateInstance() {
	openDuplicateModal(instance.value)
}

function formatReleaseChannelLabel(channel: ReleaseChannel) {
	switch (channel) {
		case 'release':
			return formatMessage(messages.updateChannelRelease)
		case 'beta':
			return formatMessage(messages.updateChannelBeta)
		case 'alpha':
			return formatMessage(messages.updateChannelAlpha)
	}
}

function formatReleaseChannelDescription(channel: ReleaseChannel) {
	switch (channel) {
		case 'release':
			return formatMessage(messages.updateChannelReleaseDescription)
		case 'beta':
			return formatMessage(messages.updateChannelBetaDescription)
		case 'alpha':
			return formatMessage(messages.updateChannelAlphaDescription)
	}
}

watch(
	() => [instance.value.id, instance.value.update_channel] as const,
	() => {
		if (!savingReleaseChannel.value) {
			selectedReleaseChannel.value = instance.value.update_channel
		}
	},
)

watch(selectedReleaseChannel, async (channel, previousChannel) => {
	const previousReleaseChannel = previousChannel ?? instance.value.update_channel
	if (channel === instance.value.update_channel) return

	savingReleaseChannel.value = true
	const instanceId = instance.value.id
	await edit(instanceId, { update_channel: channel })
		.then(() => queryClient.invalidateQueries({ queryKey: ['linkedModpackInfo', instanceId] }))
		.catch((error) => {
			selectedReleaseChannel.value = previousReleaseChannel
			handleError(error)
		})
	savingReleaseChannel.value = false
})

async function resetIcon() {
	try {
		await edit_icon(instance.value.id, null)
		icon.value = undefined
		iconConfig.value = null
	} catch (error) {
		handleError(error)
	}
}

async function setIcon() {
	const picked = await filePicker.pickImage()
	if (!picked?.path) return

	try {
		await edit_icon(instance.value.id, picked.path)
		icon.value = picked.path
		iconConfig.value = null
	} catch (error) {
		handleError(error)
	}
}

async function randomizeIcon() {
	if (randomizingIcon.value) return
	randomizingIcon.value = true
	try {
		const generated = await iconEditorModal.value?.randomizeAndSave()
		if (!generated) return
		icon.value = generated.iconPath
		iconConfig.value = generated.config
	} catch (error) {
		handleError(error)
	} finally {
		randomizingIcon.value = false
	}
}

function openIconEditor() {
	iconEditorModal.value?.show()
}

function onGeneratedIconSaved(iconPath: string, config: IconConfig) {
	icon.value = iconPath
	iconConfig.value = config
}

const editInstanceObject = computed(() => ({
	name: title.value.trim().substring(0, 80) ?? 'Instance',
}))

watch(
	title,
	async () => {
		if (removing.value) return
		await edit(instance.value.id, editInstanceObject.value).catch(handleError)
	},
	{ deep: true },
)

const removing = ref(false)
async function removeInstance() {
	if (removing.value) return
	removing.value = true
	const id = instance.value.id

	try {
		await router.push({ path: '/' })
		await remove(id)
		closeModal?.()
	} catch (error) {
		handleError(error)
	} finally {
		removing.value = false
	}
}

const messages = defineMessages({
	name: {
		id: 'instance.settings.tabs.general.name',
		defaultMessage: 'Name',
	},
	duplicateInstance: {
		id: 'instance.settings.tabs.general.duplicate-instance',
		defaultMessage: 'Duplicate',
	},
	duplicateInstanceDescription: {
		id: 'instance.settings.tabs.general.duplicate-instance.description',
		defaultMessage: 'Creates a copy of this instance, including worlds, configs, mods, etc.',
	},
	duplicateButtonTooltipInstalling: {
		id: 'instance.settings.tabs.general.duplicate-button.tooltip.installing',
		defaultMessage: 'Cannot duplicate while installing.',
	},
	duplicateButtonTooltipLocked: {
		id: 'instance.settings.tabs.general.duplicate-button.tooltip.locked',
		defaultMessage: 'Locked instances cannot be duplicated.',
	},
	duplicateButton: {
		id: 'instance.settings.tabs.general.duplicate-button',
		defaultMessage: 'Duplicate',
	},
	updateChannel: {
		id: 'instance.settings.tabs.general.update-channel',
		defaultMessage: 'Update channel',
	},
	updateChannelReleaseDescription: {
		id: 'instance.settings.tabs.general.update-channel.release.description',
		defaultMessage: 'Only release versions will be shown as available updates.',
	},
	updateChannelBetaDescription: {
		id: 'instance.settings.tabs.general.update-channel.beta.description',
		defaultMessage: 'Release and beta versions will be shown as available updates.',
	},
	updateChannelAlphaDescription: {
		id: 'instance.settings.tabs.general.update-channel.alpha.description',
		defaultMessage: 'Release, beta, and alpha versions will be shown as available updates.',
	},
	updateChannelRelease: {
		id: 'instance.settings.tabs.general.update-channel.release',
		defaultMessage: 'Release',
	},
	updateChannelBeta: {
		id: 'instance.settings.tabs.general.update-channel.beta',
		defaultMessage: 'Beta',
	},
	updateChannelAlpha: {
		id: 'instance.settings.tabs.general.update-channel.alpha',
		defaultMessage: 'Alpha',
	},
	selectUpdateChannelAriaLabel: {
		id: 'instance.settings.tabs.general.update-channel.select',
		defaultMessage: 'Select update channel',
	},
	deleteInstance: {
		id: 'instance.settings.tabs.general.delete',
		defaultMessage: 'Delete instance',
	},
	deleteInstanceDescription: {
		id: 'instance.settings.tabs.general.delete.description',
		defaultMessage:
			'Permanently deletes an instance from your device, including your worlds, configs, and all installed content. Be careful, as once you delete a instance there is no way to recover it.',
	},
	deleteInstanceButton: {
		id: 'instance.settings.tabs.general.delete.button',
		defaultMessage: 'Delete instance',
	},
	deletingInstanceButton: {
		id: 'instance.settings.tabs.general.deleting.button',
		defaultMessage: 'Deleting...',
	},
})
</script>

<template>
	<ConfirmDeleteInstanceModal
		ref="deleteConfirmModal"
		:instances="[instance]"
		@delete="removeInstance"
	/>
	<IconEditorModal
		ref="iconEditorModal"
		:instance-id="instance.id"
		:config="iconConfig"
		@saved="onGeneratedIconSaved"
	/>
	<div class="block">
		<div class="float-end ml-10 w-fit">
			<InstanceIconPicker
				:src="getInstanceIconUrl(icon)"
				:randomizing="randomizingIcon"
				@upload="setIcon"
				@remove="resetIcon"
				@randomize="randomizeIcon"
				@customize="openIconEditor"
			/>
		</div>
		<label for="instance-name" class="m-0 text-lg font-semibold text-contrast block">
			{{ formatMessage(messages.name) }}
		</label>
		<div class="flex">
			<Input
				id="instance-name"
				v-model="title"
				autocomplete="off"
				:maxlength="80"
				wrapper-class="w-full max-w-md"
			/>
		</div>
		<template v-if="instance.install_stage == 'installed'">
			<div class="mt-6 flex flex-col gap-2.5">
				<h2 id="duplicate-instance-label" class="m-0 text-lg font-semibold text-contrast block">
					{{ formatMessage(messages.duplicateInstance) }}
				</h2>
				<Button
					v-tooltip="duplicateDisabledTooltip"
					aria-labelledby="duplicate-instance-label"
					:disabled="installing || instance.quarantined"
					class="w-max"
					@click="duplicateInstance"
				>
					<CopyIcon /> {{ formatMessage(messages.duplicateButton) }}
				</Button>
				<p class="m-0">
					{{ formatMessage(messages.duplicateInstanceDescription) }}
				</p>
			</div>
		</template>
		<div class="mt-6 flex flex-col gap-2.5">
			<h2 class="m-0 text-lg font-semibold text-contrast block">
				{{ formatMessage(messages.updateChannel) }}
			</h2>
			<SegmentedControl
				v-model="selectedReleaseChannel"
				:items="releaseChannelOptions"
				:format-label="formatReleaseChannelLabel"
				:disabled-items="releaseChannelDisabledItems"
				:aria-label="formatMessage(messages.selectUpdateChannelAriaLabel)"
			/>
			<p class="m-0">
				{{ formatReleaseChannelDescription(selectedReleaseChannel) }}
			</p>
		</div>

		<div class="mt-6 flex flex-col gap-2.5">
			<h2 id="delete-instance-label" class="m-0 text-lg font-semibold text-contrast block">
				{{ formatMessage(messages.deleteInstance) }}
			</h2>
			<Button
				type="colored"
				color="red"
				aria-labelledby="delete-instance-label"
				:disabled="removing"
				class="w-fit"
				@click="deleteConfirmModal.show()"
			>
				<SpinnerIcon v-if="removing" class="animate-spin" />
				<TrashIcon v-else />
				{{
					removing
						? formatMessage(messages.deletingInstanceButton)
						: formatMessage(messages.deleteInstanceButton)
				}}
			</Button>
			<p class="m-0">
				{{ formatMessage(messages.deleteInstanceDescription) }}
			</p>
		</div>
	</div>
</template>
