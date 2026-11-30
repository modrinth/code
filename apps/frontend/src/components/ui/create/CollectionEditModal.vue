<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.editCollection)"
		max-width="550px"
		width="550px"
	>
		<form class="flex w-full flex-col gap-6" @submit.prevent="submit">
			<div class="flex flex-col gap-2.5">
				<span class="text-md font-semibold text-contrast">
					{{ formatMessage(messages.iconLabel) }}
				</span>
				<div class="flex items-center gap-4">
					<Avatar :src="iconSrc" :alt="name" size="108px" no-shadow />
					<div class="flex flex-col items-start gap-2">
						<FileButton
							:id="`${fieldId}-icon`"
							:disabled="!globals?.max_collection_icon_size"
							:max-size="globals?.max_collection_icon_size"
							accept="image/png,image/jpeg,image/gif,image/webp"
							:prompt="formatMessage(messages.uploadIconAriaLabel)"
							:aria-label="formatMessage(messages.uploadIconAriaLabel)"
							@change="showIcon"
						>
							<UploadIcon aria-hidden="true" />
						</FileButton>
						<Button v-if="iconSrc" @click="removeIcon">
							<TrashIcon aria-hidden="true" />
							{{ formatMessage(messages.removeIconButton) }}
						</Button>
					</div>
				</div>
			</div>
			<div class="flex flex-col gap-2.5">
				<label class="text-md font-semibold text-contrast" :for="`${fieldId}-name`">
					{{ formatMessage(commonMessages.titleLabel) }}
				</label>
				<Input
					:id="`${fieldId}-name`"
					v-model="name"
					:maxlength="64"
					:placeholder="formatMessage(messages.namePlaceholder)"
					autocomplete="off"
				/>
				<p v-if="nameError" class="m-0 text-sm text-red">{{ nameError }}</p>
			</div>
			<div class="flex flex-col gap-2.5">
				<label class="text-md font-semibold text-contrast" :for="`${fieldId}-description`">
					{{ formatMessage(commonMessages.descriptionLabel) }}
				</label>
				<Textarea
					:id="`${fieldId}-description`"
					v-model="description"
					:maxlength="255"
					:placeholder="formatMessage(messages.descriptionPlaceholder)"
				/>
				<p v-if="descriptionError" class="m-0 text-sm text-red">{{ descriptionError }}</p>
			</div>
			<div class="flex flex-col gap-2.5">
				<label :for="`${fieldId}-visibility`" class="text-md font-semibold text-contrast">
					{{ formatMessage(commonMessages.visibilityLabel) }}
				</label>
				<Chips
					:id="`${fieldId}-visibility`"
					v-model="status"
					:aria-label="formatMessage(commonMessages.visibilityLabel)"
					:items="visibilityOptions"
					:format-label="visibilityLabel"
					:capitalize="false"
				/>
			</div>
			<div class="flex justify-end gap-2.5">
				<Button type="outlined" @click="modal?.hide()">
					<XIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="brand" native-type="submit" :disabled="!canSave">
					<SpinnerIcon v-if="saving" class="animate-spin" aria-hidden="true" />
					<SaveIcon v-else aria-hidden="true" />
					{{
						saving
							? formatMessage(commonMessages.savingButton)
							: formatMessage(commonMessages.saveButton)
					}}
				</Button>
			</div>
		</form>
	</NewModal>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { SaveIcon, SpinnerIcon, TrashIcon, UploadIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Chips,
	commonMessages,
	defineMessages,
	FileButton,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	NewModal,
	Textarea,
	useGlobals,
	useVIntl,
} from '@modrinth/ui'

export type EditableCollection = {
	id: string
	name: string
	description: string | null
	status: Labrinth.Collections.CollectionStatus
	icon_url: string | null
}

const emit = defineEmits<{
	saved: [name: string]
}>()

const visibilityOptions = ['listed', 'unlisted', 'private'] as const
type CollectionVisibility = (typeof visibilityOptions)[number]

const messages = defineMessages({
	editCollection: {
		id: 'collection.edit',
		defaultMessage: 'Edit collection',
	},
	iconLabel: {
		id: 'collection.icon-label',
		defaultMessage: 'Icon',
	},
	uploadIconAriaLabel: {
		id: 'collection.aria-label.upload-icon',
		defaultMessage: 'Upload icon',
	},
	removeIconButton: {
		id: 'collection.button.remove-icon',
		defaultMessage: 'Remove icon',
	},
	namePlaceholder: {
		id: 'collection.name-placeholder',
		defaultMessage: 'Enter collection name...',
	},
	descriptionPlaceholder: {
		id: 'collection.description-placeholder',
		defaultMessage: 'This is a collection of...',
	},
	nameTooShort: {
		id: 'collection.error.name-too-short',
		defaultMessage: 'Name must be at least 3 characters.',
	},
	descriptionTooShort: {
		id: 'collection.error.description-too-short',
		defaultMessage: 'Description must be at least 3 characters.',
	},
	invalidFileType: {
		id: 'collection.error.invalid-icon-type',
		defaultMessage: 'Invalid file type',
	},
})

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const { handleError } = injectNotificationManager()
const { data: globals } = useGlobals()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const fieldId = useId()

const collectionId = ref<string | null>(null)
const name = ref('')
const description = ref('')
const status = ref<CollectionVisibility>('listed')
const iconUrl = ref<string | null>(null)
const iconFile = ref<File | null>(null)
const deletedIcon = ref(false)
const previewImage = ref<string | null>(null)
const saving = ref(false)

const originalName = ref('')
const originalDescription = ref<string | null>(null)
const originalStatus = ref<CollectionVisibility>('listed')

const trimmedName = computed(() => name.value.trim())
const trimmedDescription = computed(() => description.value.trim())
const nameError = computed(() => {
	if (!trimmedName.value || trimmedName.value.length >= 3) return ''
	return formatMessage(messages.nameTooShort)
})
const descriptionError = computed(() => {
	const value = trimmedDescription.value
	if (!value || value.length >= 3) return ''
	return formatMessage(messages.descriptionTooShort)
})
const iconSrc = computed(() => (deletedIcon.value ? null : (previewImage.value ?? iconUrl.value)))
const canSave = computed(
	() =>
		!!collectionId.value &&
		trimmedName.value.length >= 3 &&
		trimmedName.value.length <= 64 &&
		(trimmedDescription.value.length === 0 || trimmedDescription.value.length >= 3) &&
		!saving.value,
)

function visibilityLabel(value: CollectionVisibility) {
	if (value === 'listed') return formatMessage(commonMessages.publicLabel)
	if (value === 'unlisted') return formatMessage(commonMessages.unlistedLabel)
	return formatMessage(commonMessages.privateLabel)
}

function isVisibility(value: string): value is CollectionVisibility {
	return value === 'listed' || value === 'unlisted' || value === 'private'
}

function show(collection: EditableCollection, event?: MouseEvent) {
	collectionId.value = collection.id
	name.value = collection.name
	description.value = collection.description ?? ''
	status.value = isVisibility(collection.status) ? collection.status : 'listed'
	iconUrl.value = collection.icon_url
	iconFile.value = null
	deletedIcon.value = false
	previewImage.value = null
	originalName.value = collection.name.trim()
	originalDescription.value = collection.description?.trim() || null
	originalStatus.value = status.value
	saving.value = false
	modal.value?.show(event)
}

function removeIcon() {
	deletedIcon.value = true
	iconFile.value = null
	previewImage.value = null
}

function showIcon(files: File[]) {
	const file = files[0]
	if (!file) return
	iconFile.value = file
	deletedIcon.value = false
	const reader = new FileReader()
	reader.onload = () => {
		previewImage.value = typeof reader.result === 'string' ? reader.result : null
	}
	reader.readAsDataURL(file)
}

async function submit() {
	const id = collectionId.value
	if (!canSave.value || !id) return

	const nextName = trimmedName.value
	const nextDescription = trimmedDescription.value || null
	const changes: Labrinth.Collections.EditCollectionRequest = {}
	if (nextName !== originalName.value) changes.name = nextName
	if (nextDescription !== originalDescription.value) changes.description = nextDescription
	if (status.value !== originalStatus.value) changes.status = status.value

	const iconChanged = deletedIcon.value || iconFile.value !== null
	if (!iconChanged && Object.keys(changes).length === 0) {
		modal.value?.hide()
		return
	}

	saving.value = true
	startLoading()
	try {
		if (deletedIcon.value) {
			await client.labrinth.collections.deleteIcon(id)
		} else if (iconFile.value) {
			const ext = iconFile.value.type.split('/').pop()
			if (!ext) throw new Error(formatMessage(messages.invalidFileType))
			await client.labrinth.collections.editIcon(id, iconFile.value, ext)
		}
		if (Object.keys(changes).length > 0) {
			await client.labrinth.collections.edit(id, changes)
		}
		modal.value?.hide()
		emit('saved', nextName)
	} catch (err) {
		handleError(err instanceof Error ? err : new Error(String(err)))
	} finally {
		stopLoading()
		saving.value = false
	}
}

defineExpose({ show })
</script>
