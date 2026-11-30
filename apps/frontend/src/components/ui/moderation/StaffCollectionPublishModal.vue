<template>
	<NewModal ref="modal" header="Add contents">
		<form class="flex w-[32rem] max-w-full flex-col gap-3" @submit.prevent="submit">
			<div class="flex flex-col gap-1">
				<label for="add-contents-destination" class="font-semibold text-contrast">Add to</label>
				<Combobox
					id="add-contents-destination"
					:model-value="destinationId"
					:options="destinationOptions"
					:disabled="publishing || destinationOptions.length === 0"
					searchable
					search-placeholder="Search collections..."
					placeholder="Choose a collection"
					@update:model-value="onDestination"
				/>
			</div>
			<p v-if="destinationId" class="m-0 text-sm text-secondary">
				Choose which projects from {{ sourceName }} to add to {{ destinationName }}.
			</p>
			<p v-else class="m-0 text-sm text-secondary">
				Choose another collection to add projects from {{ sourceName }} to.
			</p>
			<p v-if="loading" class="m-0 text-sm text-secondary" role="status">Loading projects...</p>
			<p v-else-if="loadError" class="m-0 text-sm text-red">{{ loadError }}</p>
			<p v-else-if="destinationId && projects.length === 0" class="m-0 text-sm text-secondary">
				Every project from {{ sourceName }} is already in {{ destinationName }}.
			</p>
			<div v-else-if="projects.length > 0" class="flex flex-col gap-2">
				<div class="flex items-center justify-between gap-3">
					<Checkbox
						:model-value="allSelected"
						:indeterminate="someSelected"
						label="All"
						:disabled="publishing"
						@update:model-value="setAll"
					/>
					<span class="text-sm text-secondary">{{ selectionLabel }}</span>
				</div>
				<div class="max-h-96 overflow-y-auto rounded-xl border border-solid border-surface-5">
					<ul class="m-0 flex list-none flex-col p-0">
						<li
							v-for="project in projects"
							:key="project.id"
							class="flex items-center gap-2 border-0 border-b border-solid border-surface-5 px-3 py-1.5 last:border-b-0"
						>
							<Checkbox
								:model-value="isSelected(project.id)"
								:description="project.name"
								:disabled="publishing"
								@update:model-value="setSelected(project.id, $event)"
							/>
							<Avatar :src="project.iconUrl" alt="" size="32px" no-shadow />
							<NuxtLink
								v-if="project.to"
								:to="project.to"
								target="_blank"
								rel="noopener noreferrer"
								class="min-w-0 flex-1 truncate font-semibold text-contrast hover:underline"
							>
								{{ project.name }}
							</NuxtLink>
							<span v-else class="min-w-0 flex-1 truncate font-semibold text-contrast">
								{{ project.name }}
							</span>
						</li>
					</ul>
				</div>
			</div>
			<div class="flex justify-end gap-2">
				<Button type="outlined" :disabled="publishing" @click="modal?.hide()">
					<XIcon />
					Cancel
				</Button>
				<Button type="colored" color="orange" native-type="submit" :disabled="!canPublish">
					<StarIcon />
					{{ publishing ? 'Adding...' : addLabel }}
				</Button>
			</div>
		</form>
	</NewModal>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { StarIcon, XIcon } from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import {
	Avatar,
	Button,
	Checkbox,
	Combobox,
	type ComboboxOption,
	getProjectPagePath,
	injectModrinthClient,
	NewModal,
} from '@modrinth/ui'

import {
	collectionErrorMessage,
	CUMULATIVE_FEATURED_COLLECTION_ID,
	fetchCollectionProjects,
} from '~/composables/featured-collections'
import { useModerationSettings } from '~/composables/moderation'

const props = defineProps<{
	collections?: Labrinth.Collections.Collection[]
	publishing?: boolean
}>()

const emit = defineEmits<{
	confirm: [
		input: {
			sourceId: string
			sourceName: string
			destinationId: string
			destinationName: string
			projectIds: string[]
		},
	]
}>()

type PublishProject = {
	id: string
	name: string
	iconUrl: string | null
	to: string | null
}

const lastTargetSetting = moderationSettings.General.FeaturedCollectionsLastAddTarget

const client = injectModrinthClient()
const settings = useModerationSettings()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const sourceId = ref('')
const sourceName = ref('')
const sourceProjectIds = ref<string[]>([])
const destinationId = ref('')
const projects = ref<PublishProject[]>([])
const selectedIds = ref<string[]>([])
const loading = ref(false)
const loadError = ref('')
let loadRequest = 0

const selectedSet = computed(() => new Set(selectedIds.value))
const allSelected = computed(
	() => projects.value.length > 0 && selectedIds.value.length === projects.value.length,
)
const someSelected = computed(() => selectedIds.value.length > 0 && !allSelected.value)
const destinationOptions = computed<ComboboxOption<string>[]>(() =>
	(props.collections ?? [])
		.filter((collection) => collection.id !== sourceId.value)
		.map((collection) => ({ value: collection.id, label: collection.name }))
		.sort((a, b) => a.label.localeCompare(b.label, 'en', { sensitivity: 'base' })),
)
const destinationName = computed(
	() =>
		destinationOptions.value.find((option) => option.value === destinationId.value)?.label ??
		'the selected collection',
)
const canPublish = computed(
	() => Boolean(destinationId.value) && selectedIds.value.length > 0 && !props.publishing,
)
const selectionLabel = computed(() => {
	const selected = selectedIds.value.length.toLocaleString('en-US')
	const total = projects.value.length.toLocaleString('en-US')
	return `${selected} of ${total} selected`
})
const addLabel = computed(() => {
	const count = selectedIds.value.length
	if (count === projects.value.length) return `Add all (${count.toLocaleString('en-US')})`
	return count === 1 ? 'Add 1 project' : `Add ${count.toLocaleString('en-US')} projects`
})

function isSelected(id: string) {
	return selectedSet.value.has(id)
}

function setSelected(id: string, selected: boolean) {
	if (selected) {
		if (!selectedSet.value.has(id)) selectedIds.value = [...selectedIds.value, id]
		return
	}
	selectedIds.value = selectedIds.value.filter((item) => item !== id)
}

function setAll(selected: boolean) {
	selectedIds.value = selected ? projects.value.map((project) => project.id) : []
}

function missingIds(collectionId: string) {
	const collection = props.collections?.find((item) => item.id === collectionId)
	const existing = new Set(collection?.projects ?? [])
	return sourceProjectIds.value.filter((id) => !existing.has(id))
}

function rememberedDestination() {
	const saved = settings.value.get(lastTargetSetting)
	const options = destinationOptions.value
	if (saved && options.some((option) => option.value === saved)) return saved
	if (options.some((option) => option.value === CUMULATIVE_FEATURED_COLLECTION_ID)) {
		return CUMULATIVE_FEATURED_COLLECTION_ID
	}
	return options[0]?.value ?? ''
}

function onDestination(collectionId: string) {
	if (collectionId === destinationId.value) return
	applyDestination(collectionId)
}

function applyDestination(collectionId: string) {
	destinationId.value = collectionId
	const ids = collectionId ? missingIds(collectionId) : []
	projects.value = ids.map((id) => projectRow(id))
	selectedIds.value = [...ids]
	loadError.value = ''
	if (ids.length === 0) {
		loadRequest += 1
		loading.value = false
		return
	}
	void loadProjects(ids)
}

function submit() {
	if (!canPublish.value) return
	const chosen = new Set(selectedIds.value)
	settings.value.set(lastTargetSetting, destinationId.value)
	emit('confirm', {
		sourceId: sourceId.value,
		sourceName: sourceName.value,
		destinationId: destinationId.value,
		destinationName: destinationName.value,
		projectIds: projects.value
			.filter((project) => chosen.has(project.id))
			.map((project) => project.id),
	})
}

function projectRow(id: string, project?: Labrinth.Projects.v3.Project): PublishProject {
	if (!project) return { id, name: id, iconUrl: null, to: null }
	return {
		id,
		name: project.name,
		iconUrl: project.icon_url ?? null,
		to: getProjectPagePath(project),
	}
}

async function loadProjects(ids: string[]) {
	const request = ++loadRequest
	loading.value = true
	loadError.value = ''
	try {
		const loaded = await fetchCollectionProjects(client, ids)
		if (request !== loadRequest) return
		const byId = new Map(loaded.map((project) => [project.id, project]))
		projects.value = ids.map((id) => projectRow(id, byId.get(id)))
	} catch (error) {
		if (request !== loadRequest) return
		loadError.value = collectionErrorMessage(error)
	} finally {
		if (request === loadRequest) loading.value = false
	}
}

function open(event: MouseEvent, input: { id: string; name: string; projectIds: string[] }) {
	loadRequest += 1
	sourceId.value = input.id
	sourceName.value = input.name
	sourceProjectIds.value = input.projectIds
	applyDestination(rememberedDestination())
	modal.value?.show(event)
}

function hide() {
	loadRequest += 1
	modal.value?.hide()
}

defineExpose({ open, hide })
</script>
