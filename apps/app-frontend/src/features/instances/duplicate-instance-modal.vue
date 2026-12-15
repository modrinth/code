<script setup lang="ts">
import type { IconConfig } from '@modrinth/api-client'
import {
	CopyIcon,
	PaletteIcon,
	RefreshCwIcon,
	SpinnerIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	commonMessages,
	defineMessages,
	injectFilePicker,
	injectNotificationManager,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { computed, nextTick, ref } from 'vue'

import IconEditorModal from '@/components/ui/instance_settings/InstanceIconEditorModal.vue'
import { toError } from '@/helpers/errors'
import { install_duplicate_instance } from '@/helpers/install'
import { getInstanceIconUrl } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const filePicker = injectFilePicker()

const messages = defineMessages({
	header: {
		id: 'app.instance.duplicate-modal.header',
		defaultMessage: 'Duplicate',
	},
	nameLabel: {
		id: 'app.instance.duplicate-modal.name.label',
		defaultMessage: 'Name',
	},
	uploadIcon: {
		id: 'app.instance.duplicate-modal.icon.upload',
		defaultMessage: 'Upload',
	},
	randomizeIcon: {
		id: 'app.instance.duplicate-modal.icon.randomize',
		defaultMessage: 'Randomize',
	},
	customizeIcon: {
		id: 'app.instance.duplicate-modal.icon.customize',
		defaultMessage: 'Customize',
	},
	duplicateButton: {
		id: 'app.instance.duplicate-modal.duplicate',
		defaultMessage: 'Duplicate',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()
const iconEditorModal = ref<InstanceType<typeof IconEditorModal>>()
const sourceInstance = ref<GameInstance | null>(null)
const name = ref('')
const iconPath = ref<string | null>(null)
const iconConfig = ref<IconConfig | null>(null)
const randomizing = ref(false)
const submitting = ref(false)

const defaultName = computed(() =>
	sourceInstance.value ? nextDuplicateName(sourceInstance.value.name) : '',
)
const iconUrl = computed(() => getInstanceIconUrl(iconPath.value))

function nextDuplicateName(instanceName: string): string {
	const match = instanceName.match(/^(.*) \((\d+)\)$/)
	if (match) {
		return `${match[1]} (${Number(match[2]) + 1})`
	}
	return `${instanceName} (2)`
}

function reset() {
	sourceInstance.value = null
	name.value = ''
	iconPath.value = null
	iconConfig.value = null
	randomizing.value = false
	submitting.value = false
}

function show(instance: GameInstance) {
	sourceInstance.value = instance
	name.value = nextDuplicateName(instance.name)
	iconPath.value = instance.icon_path ?? null
	iconConfig.value = instance.icon_config ?? null
	modal.value?.show()

	if (instance.icon_config) {
		void recolorEditableIcon(instance.icon_config)
	}
}

async function recolorEditableIcon(config: IconConfig) {
	await nextTick()
	const generated = await iconEditorModal.value?.randomizeBackgroundAndSave(config)
	if (!generated || sourceInstance.value == null) return

	iconPath.value = generated.iconPath
	iconConfig.value = generated.config
}

function hide() {
	modal.value?.hide()
}

async function uploadIcon() {
	const picked = await filePicker.pickImage()
	if (!picked?.path) return
	iconPath.value = picked.path
	iconConfig.value = null
}

function removeIcon() {
	iconPath.value = null
	iconConfig.value = null
}

async function randomizeIcon() {
	if (randomizing.value) return
	randomizing.value = true
	try {
		const generated = await iconEditorModal.value?.randomizeAndSave()
		if (!generated) return
		iconPath.value = generated.iconPath
		iconConfig.value = generated.config
	} finally {
		randomizing.value = false
	}
}

async function openIconEditor() {
	await nextTick()
	iconEditorModal.value?.show()
}

function onIconSaved(path: string, config: IconConfig) {
	iconPath.value = path
	iconConfig.value = config
}

async function duplicate() {
	const instance = sourceInstance.value
	if (!instance || submitting.value) return

	submitting.value = true
	try {
		await install_duplicate_instance({
			sourceInstanceId: instance.id,
			name: name.value.trim() || defaultName.value,
			icon: {
				path: iconPath.value,
				config: iconConfig.value,
			},
		})
		hide()
	} catch (error) {
		handleError(toError(error))
	} finally {
		submitting.value = false
	}
}

defineExpose({ show, hide })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="32rem"
		max-width="32rem"
		:on-hide="reset"
	>
		<div class="flex flex-col gap-6">
			<div class="flex items-center gap-2.5">
				<div class="group relative size-[7.75rem] shrink-0">
					<Avatar
						:src="iconUrl ?? undefined"
						:tint-by="sourceInstance?.id"
						size="100%"
						no-shadow
						pad-transparent-corners
					/>
					<div
						v-if="iconUrl"
						class="pointer-events-none absolute right-1.5 top-1.5 opacity-0 transition-opacity group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100"
					>
						<Button
							size="sm"
							class="!p-2"
							:aria-label="formatMessage(commonMessages.removeImageButton)"
							@click="removeIcon"
						>
							<XIcon />
						</Button>
					</div>
				</div>
				<div class="flex flex-col gap-1.5">
					<Button type="outlined" @click="uploadIcon">
						<UploadIcon />
						{{ formatMessage(messages.uploadIcon) }}
					</Button>
					<Button type="outlined" :disabled="randomizing" @click="randomizeIcon">
						<SpinnerIcon v-if="randomizing" class="animate-spin" />
						<RefreshCwIcon v-else />
						{{ formatMessage(messages.randomizeIcon) }}
					</Button>
					<Button type="outlined" @click="openIconEditor">
						<PaletteIcon />
						{{ formatMessage(messages.customizeIcon) }}
					</Button>
				</div>
			</div>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{ formatMessage(messages.nameLabel) }}</span>
				<Input v-model="name" :placeholder="defaultName" :maxlength="80" autocomplete="off" />
			</div>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" :disabled="submitting" @click="hide">
					<XIcon />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="brand" :disabled="submitting" @click="duplicate">
					<SpinnerIcon v-if="submitting" class="animate-spin" />
					<CopyIcon v-else />
					{{ formatMessage(messages.duplicateButton) }}
				</Button>
			</div>
		</template>
	</NewModal>

	<IconEditorModal ref="iconEditorModal" :config="iconConfig" @saved="onIconSaved" />
</template>
