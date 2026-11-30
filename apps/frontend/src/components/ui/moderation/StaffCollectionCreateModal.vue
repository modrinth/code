<template>
	<NewModal ref="modal" header="Create new collection">
		<form
			class="flex max-w-full flex-col gap-3"
			:class="potwSourceId ? 'w-[52rem]' : 'w-[32rem]'"
			@submit.prevent="submitCreate"
		>
			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">Icon</span>
				<div class="flex items-center gap-4">
					<Avatar :src="iconPreview" :alt="name || 'Collection icon'" size="108px" no-shadow />
					<div class="flex flex-col items-start gap-2">
						<FileButton
							:disabled="!globals?.max_collection_icon_size || createCollection.isPending.value"
							:max-size="globals?.max_collection_icon_size"
							accept="image/png,image/jpeg,image/gif,image/webp"
							prompt="Upload icon"
							aria-label="Upload icon"
							@change="showIcon"
						>
							<UploadIcon />
						</FileButton>
						<Button
							v-if="iconPreview"
							:disabled="createCollection.isPending.value"
							@click="clearIcon"
						>
							<TrashIcon />
							Remove icon
						</Button>
					</div>
				</div>
			</div>
			<div class="flex flex-col gap-1">
				<label for="featured-collection-name" class="font-semibold text-contrast">Name</label>
				<Input
					id="featured-collection-name"
					v-model="name"
					:maxlength="64"
					autocomplete="off"
					placeholder="Collection name"
				/>
				<p v-if="nameError" class="m-0 text-sm text-red">{{ nameError }}</p>
			</div>
			<div class="flex flex-col gap-1">
				<div class="flex items-center justify-between gap-2">
					<label for="featured-collection-summary" class="font-semibold text-contrast">
						Summary
					</label>
					<Button
						type="outlined"
						size="sm"
						:disabled="createCollection.isPending.value"
						@click="prefillPotwSummary"
					>
						Prefill POTW
					</Button>
				</div>
				<Textarea
					id="featured-collection-summary"
					v-model="description"
					:maxlength="255"
					placeholder="Optional summary"
				/>
				<p v-if="descriptionError" class="m-0 text-sm text-red">{{ descriptionError }}</p>
			</div>
			<div class="flex flex-col gap-1">
				<label for="featured-collection-visibility" class="font-semibold text-contrast">
					Visibility
				</label>
				<Chips
					id="featured-collection-visibility"
					v-model="visibility"
					aria-label="Visibility"
					:items="visibilityOptions"
					:format-label="visibilityLabel"
					:capitalize="false"
				/>
			</div>
			<div v-if="COLLECTION_FLAGS" class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">Flags</span>
				<Checkbox
					:model-value="createFeatured"
					label="Featured"
					:disabled="createPotw || createCollection.isPending.value"
					@update:model-value="setCreateFeatured"
				/>
				<Checkbox
					:model-value="createPotw"
					label="Project of the week"
					:disabled="createCollection.isPending.value"
					@update:model-value="setCreatePotw"
				/>
			</div>
			<div v-if="potwSourceId" class="flex flex-col gap-2">
				<div class="flex items-baseline justify-between gap-3">
					<span class="font-semibold text-contrast">Projects</span>
					<span class="truncate text-sm text-secondary">From {{ potwSourceName }}</span>
				</div>
				<p class="m-0 text-sm text-secondary">
					Keep leaves a project in this collection. Include adds it to the new collection, and to
					the cumulative featured collection when the new collection is public. Remove takes it out
					of this collection.
				</p>
				<p v-if="potwProjectsLoading" class="m-0 text-sm text-secondary" role="status">
					Loading projects...
				</p>
				<p v-else-if="potwProjectsError" class="m-0 text-sm text-red">{{ potwProjectsError }}</p>
				<p v-else-if="potwProjects.length === 0" class="m-0 text-sm text-secondary">
					This collection has no projects.
				</p>
				<div
					v-else
					class="max-h-96 overflow-y-auto rounded-xl border border-solid border-surface-5"
				>
					<div
						class="sticky top-0 z-10 grid grid-cols-[minmax(0,1fr)_4.25rem_4.75rem_4.75rem] items-center gap-x-2 border-0 border-b border-solid border-surface-5 bg-bg-raised px-3 py-2 text-xs font-semibold text-secondary"
					>
						<span>Project</span>
						<span class="text-center">Keep</span>
						<span class="text-center">Include</span>
						<span class="text-center">Remove</span>
					</div>
					<section v-for="group in potwProjectGroups" :key="group.id" class="flex flex-col">
						<h3
							class="m-0 border-0 border-b border-solid border-surface-5 bg-surface-4 px-3 py-2 text-sm font-semibold text-contrast"
						>
							{{ group.label }}
						</h3>
						<div
							v-for="project in group.projects"
							:key="project.id"
							class="grid grid-cols-[minmax(0,1fr)_4.25rem_4.75rem_4.75rem] items-center gap-x-2 border-0 border-b border-solid border-surface-5 px-3 py-1.5 last:border-b-0"
							:class="{
								'bg-bg-green': potwChoice(project.id) === 'include',
								'bg-bg-red': potwChoice(project.id) === 'remove',
							}"
							role="radiogroup"
							:aria-label="project.name"
						>
							<div class="flex min-w-0 items-center gap-2">
								<Avatar :src="project.iconUrl" alt="" size="32px" no-shadow />
								<span class="truncate font-semibold text-contrast">{{ project.name }}</span>
							</div>
							<button
								v-for="choice in POTW_CHOICES"
								:key="choice"
								type="button"
								role="radio"
								class="group flex justify-center rounded-full border-0 bg-transparent p-1 text-secondary"
								:aria-checked="potwChoice(project.id) === choice"
								:aria-label="potwChoiceLabel(choice)"
								:disabled="createCollection.isPending.value"
								@click="setPotwChoice(project.id, choice)"
							>
								<RadioButtonCheckedIcon
									v-if="potwChoice(project.id) === choice"
									aria-hidden="true"
									class="size-5 group-hover:text-contrast"
									:class="{
										'text-brand': potwChoice(project.id) === 'include',
										'text-red': potwChoice(project.id) === 'remove',
									}"
								/>
								<RadioButtonIcon
									v-else
									aria-hidden="true"
									class="size-5 group-hover:text-contrast"
								/>
							</button>
						</div>
					</section>
				</div>
			</div>
			<p class="m-0 text-sm text-secondary">The collection is created on the Modrinth account.</p>
			<p v-if="createCollection.isError.value" class="m-0 text-sm text-red">
				{{ collectionErrorMessage(createCollection.error.value) }}
			</p>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="modal?.hide()">
					<XIcon />
					Cancel
				</Button>
				<Button type="colored" color="brand" native-type="submit" :disabled="!canSubmit">
					<PlusIcon />
					{{ createButtonLabel }}
				</Button>
			</div>
		</form>
	</NewModal>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	PlusIcon,
	RadioButtonCheckedIcon,
	RadioButtonIcon,
	TrashIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	Checkbox,
	Chips,
	FileButton,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	NewModal,
	Textarea,
	useGlobals,
} from '@modrinth/ui'
import { MODRINTH_USER_ID } from '@modrinth/utils'
import { useMutation, useQueryClient } from '@tanstack/vue-query'

import {
	addProjectsToCollection,
	COLLECTION_FLAGS,
	collectionErrorMessage,
	CUMULATIVE_FEATURED_COLLECTION_ID,
	fetchCollectionProjects,
	flagsForSelection,
	imageExtension,
	potwVolume,
	removeProjectsFromCollection,
	useCollectionIconFile,
} from '~/composables/featured-collections'
import { modrinthCollectionsQueryKey } from '~/composables/queries/collections'

export type PotwSource = {
	id: string
	name: string
	projectIds: string[]
}

const props = defineProps<{
	collections?: Labrinth.Collections.Collection[]
}>()

const visibilityOptions = ['listed', 'unlisted', 'private'] as const
type CollectionVisibility = (typeof visibilityOptions)[number]
const POTW_CHOICES = ['keep', 'include', 'remove'] as const
type PotwChoice = (typeof POTW_CHOICES)[number]
type PotwProject = {
	id: string
	name: string
	iconUrl: string | null
	approved: string | null
}

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const { data: globals } = useGlobals()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')

const name = ref('')
const description = ref('')
const visibility = ref<CollectionVisibility>('listed')
const createFeatured = ref(false)
const createPotw = ref(false)
const {
	file: iconFile,
	preview: iconPreview,
	loading: iconLoading,
	clear: clearIcon,
	setFromFileList: showIcon,
	setFeaturedIcon,
} = useCollectionIconFile()

const potwSourceId = ref<string | null>(null)
const potwSourceName = ref('')
const potwProjects = ref<PotwProject[]>([])
const potwChoices = ref<Record<string, PotwChoice>>({})
const potwProjectsLoading = ref(false)
const potwProjectsError = ref('')
let potwProjectsRequest = 0

const trimmedName = computed(() => name.value.trim())
const trimmedDescription = computed(() => description.value.trim())
const nameError = computed(() => {
	if (!trimmedName.value || trimmedName.value.length >= 3) return ''
	return 'Name must be at least 3 characters.'
})
const descriptionError = computed(() => {
	const value = trimmedDescription.value
	if (!value || value.length >= 3) return ''
	return 'Summary must be at least 3 characters.'
})

const createCollection = useMutation({
	mutationFn: async (input: {
		name: string
		description?: string
		collection_flags?: number
		status: CollectionVisibility
		icon: File | null
		projects?: string[]
		sourceCollectionId?: string
		removeProjectIds?: string[]
		includeProjectIds?: string[]
	}) => {
		const collection = await client.labrinth.collections.create({
			name: input.name,
			description: input.description,
			user_id: MODRINTH_USER_ID,
			...(input.projects?.length ? { projects: input.projects } : {}),
			...(COLLECTION_FLAGS && input.collection_flags
				? { collection_flags: input.collection_flags }
				: {}),
		})

		const warnings: string[] = []
		const includeIds = input.includeProjectIds ?? []
		if (includeIds.length > 0 && includeIds.some((id) => !collection.projects.includes(id))) {
			try {
				await client.labrinth.collections.edit(collection.id, { new_projects: includeIds })
			} catch (error) {
				warnings.push(
					`Could not add projects to the new collection. ${collectionErrorMessage(error)}`,
				)
			}
		}
		if (input.icon) {
			try {
				await client.labrinth.collections.editIcon(
					collection.id,
					input.icon,
					imageExtension(input.icon),
				)
			} catch (error) {
				warnings.push(`Could not save the icon. ${collectionErrorMessage(error)}`)
			}
		}
		if (input.status !== 'listed') {
			try {
				await client.labrinth.collections.edit(collection.id, { status: input.status })
			} catch (error) {
				warnings.push(`Could not save visibility. ${collectionErrorMessage(error)}`)
			}
		}
		if (includeIds.length > 0 && input.status === 'listed') {
			try {
				await addProjectsToCollection(client, CUMULATIVE_FEATURED_COLLECTION_ID, includeIds)
			} catch (error) {
				warnings.push(
					`Could not add projects to the cumulative featured collection. ${collectionErrorMessage(error)}`,
				)
			}
		}
		const removeIds = input.removeProjectIds ?? []
		if (input.sourceCollectionId && removeIds.length > 0) {
			try {
				await removeProjectsFromCollection(client, input.sourceCollectionId, removeIds)
			} catch (error) {
				warnings.push(
					`Could not remove projects from the source collection. ${collectionErrorMessage(error)}`,
				)
			}
		}
		return { collection, warnings }
	},
	onSuccess: async ({ collection, warnings }) => {
		resetCreateForm()
		modal.value?.hide()
		addNotification({
			title: 'Collection created',
			text: collection.name,
			type: 'success',
		})
		if (warnings.length > 0) {
			addNotification({
				title: 'Collection was created with missing details',
				text: warnings.join(' '),
				type: 'error',
			})
		}
		await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
})

const canSubmit = computed(
	() =>
		trimmedName.value.length >= 3 &&
		trimmedName.value.length <= 64 &&
		(trimmedDescription.value.length === 0 || trimmedDescription.value.length >= 3) &&
		!iconLoading.value &&
		!potwProjectsLoading.value &&
		!createCollection.isPending.value,
)

const includeCount = computed(
	() => potwProjects.value.filter((project) => potwChoice(project.id) === 'include').length,
)

const createButtonLabel = computed(() => {
	if (createCollection.isPending.value) return 'Creating...'
	if (!potwSourceId.value) return 'Create collection'
	const count = includeCount.value.toLocaleString('en-US')
	return `Create collection (${count})`
})

function visibilityLabel(value: CollectionVisibility) {
	if (value === 'listed') return 'Public'
	if (value === 'unlisted') return 'Unlisted'
	return 'Private'
}

function setCreateFeatured(value: boolean) {
	if (createPotw.value) return
	createFeatured.value = value
}

function setCreatePotw(value: boolean) {
	createPotw.value = value
	if (value) createFeatured.value = true
}

function ordinalDay(day: number) {
	const teen = day % 100
	if (teen >= 11 && teen <= 13) return `${day}th`
	switch (day % 10) {
		case 1:
			return `${day}st`
		case 2:
			return `${day}nd`
		case 3:
			return `${day}rd`
		default:
			return `${day}th`
	}
}

function nextOrCurrentMonday(from = new Date()) {
	const date = new Date(from.getFullYear(), from.getMonth(), from.getDate())
	const delta = (8 - date.getDay()) % 7
	date.setDate(date.getDate() + delta)
	return date
}

const potwMonth = new Intl.DateTimeFormat('en-US', { month: 'long' })

function potwSummary(from = new Date()) {
	const monday = nextOrCurrentMonday(from)
	const month = potwMonth.format(monday)
	const day = ordinalDay(monday.getDate())
	return `Featured projects for the week of ${month} ${day}, ${monday.getFullYear()}.`
}

const utcMonth = new Intl.DateTimeFormat('en-US', { month: 'long', timeZone: 'UTC' })
const APPROVAL_WEEK_OFFSET_MS = 12 * 60 * 60 * 1000

function approvalWeekStart(approved: string) {
	const time = Date.parse(approved)
	if (Number.isNaN(time)) return null
	const shifted = new Date(time - APPROVAL_WEEK_OFFSET_MS)
	const daysSinceMonday = (shifted.getUTCDay() + 6) % 7
	return Date.UTC(
		shifted.getUTCFullYear(),
		shifted.getUTCMonth(),
		shifted.getUTCDate() - daysSinceMonday,
	)
}

function weekLabel(start: number) {
	const date = new Date(start)
	const month = utcMonth.format(date)
	return `Since Monday, ${month} ${ordinalDay(date.getUTCDate())}, ${date.getUTCFullYear()}`
}

function comparePotwProjects(a: PotwProject, b: PotwProject) {
	const aTime = a.approved ? Date.parse(a.approved) : 0
	const bTime = b.approved ? Date.parse(b.approved) : 0
	if (aTime !== bTime) return bTime - aTime
	return a.name.localeCompare(b.name)
}

const potwProjectGroups = computed(() => {
	const buckets = new Map<number, PotwProject[]>()
	const unknown: PotwProject[] = []
	for (const project of potwProjects.value) {
		const start = project.approved ? approvalWeekStart(project.approved) : null
		if (start == null) {
			unknown.push(project)
			continue
		}
		const list = buckets.get(start)
		if (list) list.push(project)
		else buckets.set(start, [project])
	}
	const groups = [...buckets.entries()]
		.sort((a, b) => b[0] - a[0])
		.map(([start, projects]) => ({
			id: String(start),
			label: weekLabel(start),
			projects: projects.slice().sort(comparePotwProjects),
		}))
	if (unknown.length > 0) {
		groups.push({
			id: 'unknown',
			label: 'No approval date',
			projects: unknown.slice().sort(comparePotwProjects),
		})
	}
	return groups
})

function potwChoice(id: string): PotwChoice {
	return potwChoices.value[id] ?? 'keep'
}

function setPotwChoice(id: string, choice: PotwChoice) {
	potwChoices.value[id] = choice
}

function potwChoiceLabel(choice: PotwChoice) {
	if (choice === 'keep') return 'Keep'
	if (choice === 'include') return 'Include'
	return 'Remove'
}

function projectsWithChoice(choice: PotwChoice) {
	return potwProjects.value
		.filter((project) => potwChoice(project.id) === choice)
		.map((project) => project.id)
}

async function loadPotwProjects(ids: string[]) {
	const request = ++potwProjectsRequest
	potwProjectsLoading.value = true
	potwProjectsError.value = ''
	potwProjects.value = []
	try {
		const loaded = await fetchCollectionProjects(client, ids)
		if (request !== potwProjectsRequest) return
		const byId = new Map(loaded.map((project) => [project.id, project]))
		const next = ids.map((id) => {
			const project = byId.get(id)
			return {
				id,
				name: project?.name ?? id,
				iconUrl: project?.icon_url ?? null,
				approved: project?.approved ?? null,
			}
		})
		potwChoices.value = Object.fromEntries(next.map((project) => [project.id, 'keep']))
		potwProjects.value = next
	} catch (error) {
		if (request !== potwProjectsRequest) return
		potwProjectsError.value = collectionErrorMessage(error)
	} finally {
		if (request === potwProjectsRequest) potwProjectsLoading.value = false
	}
}

function nextFeaturedVolumeTitle(items: Labrinth.Collections.Collection[]) {
	let volume = 0
	for (const collection of items) {
		const value = potwVolume(collection.name)
		if (value != null && value > volume) volume = value
	}
	return `Featured - Vol. ${volume + 1}`
}

function resetPotwSelection() {
	potwProjectsRequest += 1
	potwSourceId.value = null
	potwSourceName.value = ''
	potwProjects.value = []
	potwProjectsError.value = ''
	potwProjectsLoading.value = false
	potwChoices.value = {}
}

function resetCreateForm() {
	clearIcon()
	resetPotwSelection()
	name.value = ''
	description.value = ''
	visibility.value = 'listed'
	createFeatured.value = false
	createPotw.value = false
}

function prefillPotwSummary() {
	description.value = potwSummary()
}

function open(event: MouseEvent) {
	resetCreateForm()
	createCollection.reset()
	modal.value?.show(event)
}

async function openPotw(event: MouseEvent, source?: PotwSource) {
	const items = props.collections
	if (!items) return
	resetCreateForm()
	name.value = nextFeaturedVolumeTitle(items)
	description.value = potwSummary()
	visibility.value = 'listed'
	if (COLLECTION_FLAGS) {
		createFeatured.value = true
		createPotw.value = true
	}
	if (source) {
		potwSourceId.value = source.id
		potwSourceName.value = source.name
		void loadPotwProjects(source.projectIds)
	}
	createCollection.reset()
	const pendingIcon = setFeaturedIcon()
	modal.value?.show(event)
	try {
		await pendingIcon
	} catch (error) {
		addNotification({
			title: 'Could not load featured icon',
			text: collectionErrorMessage(error),
			type: 'error',
		})
	}
}

function submitCreate() {
	if (!canSubmit.value) return
	const flags = flagsForSelection(createFeatured.value, createPotw.value)
	const includeProjectIds = potwSourceId.value ? projectsWithChoice('include') : undefined
	const removeProjectIds = potwSourceId.value ? projectsWithChoice('remove') : undefined
	createCollection.mutate({
		name: trimmedName.value,
		description: trimmedDescription.value || undefined,
		collection_flags: flags || undefined,
		status: visibility.value,
		icon: iconFile.value,
		projects: includeProjectIds,
		includeProjectIds,
		removeProjectIds,
		sourceCollectionId: potwSourceId.value ?? undefined,
	})
}

defineExpose({ open, openPotw })
</script>
