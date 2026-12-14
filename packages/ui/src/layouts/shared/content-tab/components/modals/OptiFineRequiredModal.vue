<template>
	<NewModal
		ref="modal"
		:header="formatMessage(shader ? messages.header : messages.addHeader)"
		max-width="560px"
		scrollable
	>
		<div class="flex flex-col gap-6">
			<Admonition type="info" :header="formatMessage(messages.admonitionHeader)">
				{{ formatMessage(messages.admonitionBody) }}
			</Admonition>

			<div v-if="shader" class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{
					formatMessage(messages.installingLabel)
				}}</span>
				<div class="rounded-xl border border-solid border-surface-5 !bg-surface-2 p-4">
					<ContentItemSummary
						:project="shader.project"
						:project-type="shader.projectType"
						:project-link="shader.projectLink"
						:version="shader.version"
						:version-link="shader.versionLink"
						:owner="shader.owner"
					/>
				</div>
			</div>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{ formatMessage(messages.fileLabel) }}</span>
				<p class="m-0 leading-6 text-primary">
					<IntlFormatted :message-id="messages.fileDescription" :values="{ gameVersion }">
						<template #link="{ children }">
							<a
								:href="OPTIFINE_DOWNLOADS_URL"
								target="_blank"
								rel="noopener noreferrer"
								class="font-medium text-link hover:underline"
							>
								<component :is="() => children" />
							</a>
						</template>
					</IntlFormatted>
				</p>

				<template v-if="checkingFile || acceptedFile">
					<div
						class="flex h-10 min-w-0 items-center gap-2 rounded-[14px] border border-solid border-surface-5 bg-surface-4 px-4"
					>
						<SpinnerIcon
							v-if="checkingFile"
							class="size-5 shrink-0 animate-spin text-primary"
							aria-hidden="true"
						/>
						<FileIcon v-else class="size-5 shrink-0 text-primary" aria-hidden="true" />
						<span class="min-w-0 flex-1 truncate font-semibold text-contrast" :title="fileName">
							{{ fileName }}
						</span>
						<IconButton
							v-if="acceptedFile"
							type="quiet"
							size="sm"
							:label="formatMessage(messages.removeFile, { filename: fileName })"
							@click="clearFile"
						>
							<XIcon aria-hidden="true" />
						</IconButton>
					</div>
					<span
						v-if="acceptedFile"
						class="flex items-center gap-1.5 text-sm font-medium text-green"
						role="status"
					>
						<CheckCircleIcon class="size-4 shrink-0" aria-hidden="true" />
						{{ formatMessage(messages.fileValid, { edition: acceptedFile.edition, gameVersion }) }}
					</span>
					<span v-else class="text-sm text-secondary" role="status">
						{{ formatMessage(messages.checkingFile) }}
					</span>
				</template>
				<template v-else>
					<DropzoneFileInput
						size="small"
						accept=".jar"
						:multiple="false"
						local-files
						:primary-prompt="null"
						:secondary-prompt="formatMessage(messages.uploadPrompt)"
						class="!rounded-[20px] !border-[1.5px] !border-surface-4 !bg-surface-2 hover:brightness-110 focus-within:outline focus-within:outline-2 focus-within:outline-brand data-[highlighted]:!border-brand data-[highlighted]:!bg-brand-highlight"
						@change="checkFile($event[0])"
						@local-change="checkFile($event[0])"
					/>
					<span
						v-if="rejectionMessage"
						class="flex items-center gap-1.5 text-sm font-medium text-red"
						role="alert"
					>
						<TriangleAlertIcon class="size-4 shrink-0" aria-hidden="true" />
						{{ rejectionMessage }}
					</span>
				</template>
			</div>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="hide">
					<XIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="!!checkingFile || !acceptedFile"
					@click="confirm"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(shader ? messages.installShaderButton : messages.addOptifineButton) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import {
	CheckCircleIcon,
	DownloadIcon,
	FileIcon,
	SpinnerIcon,
	TriangleAlertIcon,
	XIcon,
} from '@modrinth/assets'
import { computed, ref } from 'vue'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button, IconButton } from '#ui/components/base/buttons'
import DropzoneFileInput from '#ui/components/base/DropzoneFileInput.vue'
import IntlFormatted from '#ui/components/base/IntlFormatted.vue'
import NewModal from '#ui/components/modal/NewModal.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

import type { ContentCardTableItem, OptiFineFile, OptiFineFileCheck } from '../../types'
import ContentItemSummary from '../ContentItemSummary.vue'

type Rejection = Exclude<OptiFineFileCheck, { status: 'valid' }> | { status: 'unreadable' }

const OPTIFINE_DOWNLOADS_URL = 'https://optifine.net/downloads'

const props = defineProps<{
	gameVersion: string
	validateFile: (file: OptiFineFile) => Promise<OptiFineFileCheck>
	shader?: ContentCardTableItem
}>()

const emit = defineEmits<{
	(e: 'confirm', file: OptiFineFile): void
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'content.optifine-required.header',
		defaultMessage: 'OptiFine required',
	},
	addHeader: {
		id: 'content.optifine-required.add-header',
		defaultMessage: 'Add OptiFine',
	},
	admonitionHeader: {
		id: 'content.optifine-required.admonition-header',
		defaultMessage: 'This instance needs OptiFine for shaders',
	},
	admonitionBody: {
		id: 'content.optifine-required.admonition-body',
		defaultMessage:
			'This version of Minecraft needs OptiFine to load shaders. Modrinth App can’t download OptiFine for you.',
	},
	installingLabel: {
		id: 'content.optifine-required.installing-label',
		defaultMessage: 'Installing',
	},
	fileLabel: {
		id: 'content.optifine-required.file-label',
		defaultMessage: 'OptiFine file',
	},
	fileDescription: {
		id: 'content.optifine-required.file-description',
		defaultMessage:
			'Download OptiFine for Minecraft {gameVersion} from <link>optifine.net</link> and then drop the file here.',
	},
	uploadPrompt: {
		id: 'content.optifine-required.upload-prompt',
		defaultMessage: 'Drag and drop file or click to browse',
	},
	checkingFile: {
		id: 'content.optifine-required.checking-file',
		defaultMessage: 'Checking file...',
	},
	removeFile: {
		id: 'content.optifine-required.remove-file',
		defaultMessage: 'Remove {filename}',
	},
	fileValid: {
		id: 'content.optifine-required.file-valid',
		defaultMessage: 'OptiFine {edition} for Minecraft {gameVersion}',
	},
	fileWrongVersion: {
		id: 'content.optifine-required.file-wrong-version',
		defaultMessage:
			'This is OptiFine for Minecraft {fileVersion}. This instance needs {gameVersion}.',
	},
	fileNotOptifine: {
		id: 'content.optifine-required.file-not-optifine',
		defaultMessage: 'This file isn’t OptiFine. Download the .jar from optifine.net.',
	},
	fileUnreadable: {
		id: 'content.optifine-required.file-unreadable',
		defaultMessage: 'Modrinth App couldn’t read this file. Try adding it again.',
	},
	installShaderButton: {
		id: 'content.optifine-required.install-shader-button',
		defaultMessage: 'Install shader',
	},
	addOptifineButton: {
		id: 'content.optifine-required.add-optifine-button',
		defaultMessage: 'Add OptiFine',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()
const checkingFile = ref<OptiFineFile | null>(null)
const acceptedFile = ref<{ file: OptiFineFile; edition: string } | null>(null)
const rejection = ref<Rejection | null>(null)

const fileName = computed(() => (checkingFile.value ?? acceptedFile.value?.file)?.name ?? '')

const rejectionMessage = computed(() => {
	const current = rejection.value
	switch (current?.status) {
		case 'wrong-version':
			return formatMessage(messages.fileWrongVersion, {
				fileVersion: current.gameVersion,
				gameVersion: props.gameVersion,
			})
		case 'not-optifine':
			return formatMessage(messages.fileNotOptifine)
		case 'unreadable':
			return formatMessage(messages.fileUnreadable)
		default:
			return null
	}
})

async function checkFile(file: OptiFineFile | undefined) {
	if (!file) return
	rejection.value = null
	checkingFile.value = file
	try {
		const result = await props.validateFile(file)
		if (checkingFile.value !== file) return
		if (result.status === 'valid') {
			acceptedFile.value = { file, edition: result.edition }
		} else {
			rejection.value = result
		}
	} catch {
		if (checkingFile.value === file) rejection.value = { status: 'unreadable' }
	} finally {
		if (checkingFile.value === file) checkingFile.value = null
	}
}

function clearFile() {
	acceptedFile.value = null
	rejection.value = null
}

function show() {
	checkingFile.value = null
	clearFile()
	modal.value?.show()
}

function hide() {
	modal.value?.hide()
}

function confirm() {
	if (checkingFile.value || !acceptedFile.value) return
	modal.value?.hide()
	emit('confirm', acceptedFile.value.file)
}

defineExpose({
	show,
	hide,
})
</script>
