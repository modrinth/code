<script setup>
import { TrashIcon, UploadIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	ConfirmModal,
	FileButton,
	injectNotificationManager,
	Input,
	SettingsOptionCard,
	Textarea,
	UnsavedChangesPopup,
	useGlobals,
	useSavable,
} from '@modrinth/ui'

import { injectOrganizationContext } from '~/providers/organization-context.ts'

const { data: globals } = useGlobals()

const { addNotification } = injectNotificationManager()
const {
	organization,
	refresh: refreshOrganization,
	hasPermission,
	deleteIcon,
	patchIcon,
	patchOrganization,
} = injectOrganizationContext()

// Icon state (separate from useSavable, like collection page)
const icon = ref(null)
const deletedIcon = ref(false)
const previewImage = ref(null)

const {
	saved,
	current,
	saving,
	hasChanges: hasFieldChanges,
	reset: resetFields,
} = useSavable(
	() => ({
		name: organization.value.name,
		slug: organization.value.slug,
		summary: organization.value.description,
	}),
	async ({ name, slug, summary }) => {
		await patchOrganization({
			...(name !== undefined && { name }),
			...(slug !== undefined && { slug }),
			...(summary !== undefined && { description: summary }),
		})
	},
)

// Combined state for UnsavedChangesPopup
const originalState = computed(() => ({
	...saved.value,
	iconChanged: false,
}))

const modifiedState = computed(() => ({
	...current.value,
	iconChanged: !!(deletedIcon.value || icon.value),
}))

const reset = () => {
	resetFields()
	icon.value = null
	deletedIcon.value = false
	previewImage.value = null
}

const markIconForDeletion = () => {
	deletedIcon.value = true
	icon.value = null
	previewImage.value = null
}

const showPreviewImage = (files) => {
	const reader = new FileReader()

	icon.value = files[0]
	deletedIcon.value = false

	reader.readAsDataURL(icon.value)
	reader.onload = (event) => {
		previewImage.value = event.target.result
	}
}

const orgId = useRouteId('organization')

const save = async () => {
	// Save field changes via useSavable
	if (hasFieldChanges.value) {
		await patchOrganization({
			...(current.value.name !== organization.value.name && { name: current.value.name }),
			...(current.value.slug !== organization.value.slug && { slug: current.value.slug }),
			...(current.value.summary !== organization.value.description && {
				description: current.value.summary,
			}),
		})
	}

	// Handle icon deletion / upload separately
	if (deletedIcon.value) {
		await deleteIcon()
		deletedIcon.value = false
	} else if (icon.value) {
		await patchIcon(icon.value)
		icon.value = null
	}

	// Always refresh after any change
	await refreshOrganization()

	addNotification({
		title: 'Organization updated',
		text: 'Your organization has been updated.',
		type: 'success',
	})
}

const onDeleteOrganization = useClientTry(async () => {
	await useBaseFetch(`organization/${orgId}`, {
		method: 'DELETE',
		apiVersion: 3,
	})

	addNotification({
		title: 'Organization deleted',
		text: 'Your organization has been deleted.',
		type: 'success',
	})

	await navigateTo('/dashboard/organizations')
})
</script>

<template>
	<div class="normal-page__content">
		<ConfirmModal
			ref="modal_deletion"
			:title="`Are you sure you want to delete ${organization.name}?`"
			description="This will delete this organization forever (like *forever* ever)."
			:has-to-type="true"
			proceed-label="Delete"
			:confirmation-text="organization.name"
			@proceed="onDeleteOrganization"
		/>
		<div class="universal-card">
			<div class="label">
				<h3>
					<span class="label__title size-card-header">Organization information</span>
				</h3>
			</div>
			<label for="project-icon">
				<span class="label__title">Icon</span>
			</label>
			<div class="input-group">
				<Avatar
					:src="deletedIcon ? null : previewImage ? previewImage : organization.icon_url"
					:alt="organization.name"
					size="md"
					class="project__icon"
				/>
				<div class="flex flex-col gap-2">
					<FileButton
						id="project-icon"
						:max-size="globals?.max_organization_icon_size"
						accept="image/png,image/jpeg,image/gif,image/webp"
						class="button-like"
						prompt="Upload icon"
						:disabled="!globals?.max_organization_icon_size || !hasPermission"
						@change="showPreviewImage"
					>
						<UploadIcon />
					</FileButton>
					<Button
						v-if="!deletedIcon && (previewImage || organization.icon_url)"
						:disabled="!hasPermission"
						@click="markIconForDeletion"
					>
						<TrashIcon />
						Remove icon
					</Button>
				</div>
			</div>

			<label for="project-name">
				<span class="label__title">Name</span>
			</label>
			<Input
				id="project-name"
				v-model="current.name"
				:maxlength="2048"
				:disabled="!hasPermission"
			/>

			<label for="project-slug">
				<span class="label__title">URL</span>
			</label>
			<Input
				id="project-slug"
				v-model="current.slug"
				:maxlength="64"
				class="w-full"
				type="text"
				autocomplete="off"
				:disabled="!hasPermission"
			>
				<template #prefix>https://modrinth.com/organization/</template>
			</Input>

			<label for="project-summary">
				<span class="label__title">Summary</span>
			</label>
			<Textarea
				id="project-summary"
				v-model="current.summary"
				:maxlength="256"
				:disabled="!hasPermission"
				resize="vertical"
			/>
		</div>
		<div class="mt-6 flex flex-col gap-4">
			<h2 class="m-0 text-2xl font-semibold">Danger zone</h2>
			<SettingsOptionCard title="Delete organization">
				<p>
					Deleting your organization will transfer all of its projects to the organization owner.
					This action cannot be undone.
				</p>
				<template #actions>
					<Button type="colored" color="red" @click="() => $refs.modal_deletion.show()">
						<TrashIcon aria-hidden="true" />
						Delete organization
					</Button>
				</template>
			</SettingsOptionCard>
		</div>
		<UnsavedChangesPopup
			:original="originalState"
			:modified="modifiedState"
			:saving="saving"
			@reset="reset"
			@save="save"
		/>
	</div>
</template>
