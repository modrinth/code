<template>
	<div class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<label for="featured-collections-search" class="sr-only">Search titles</label>
			<Input
				id="featured-collections-search"
				v-model="titleQuery"
				:icon="SearchIcon"
				type="search"
				autocomplete="off"
				placeholder="Search collections..."
				clearable
				wrapper-class="min-w-[16rem] flex-1"
			/>
			<div class="flex flex-wrap gap-2">
				<Button type="outlined" :disabled="!collections" @click="createModal?.openPotw($event)">
					<CalendarPlusIcon />
					New POTW
				</Button>
				<Button type="colored" color="brand" @click="createModal?.open($event)">
					<PlusIcon />
					Create new collection
				</Button>
			</div>
		</div>

		<p v-if="isPending" class="m-0 text-secondary" role="status">Loading collections...</p>
		<EmptyState
			v-else-if="isError"
			type="error"
			heading="Failed to load collections"
			:description="collectionErrorMessage(error)"
		>
			<template #actions>
				<Button @click="refetch()">Try again</Button>
			</template>
		</EmptyState>
		<div v-else class="flex flex-col gap-4">
			<Accordion
				v-for="section in sections"
				:key="section.id"
				:open-by-default="isSectionOpen(section.id)"
				overflow-visible
				button-class="m-0 w-full cursor-pointer border-none bg-transparent p-0 text-left"
				content-class="pt-3"
				@on-open="setSectionOpen(section.id, true)"
				@on-close="setSectionOpen(section.id, false)"
			>
				<template #button="{ open }">
					<span class="flex w-full items-center gap-2 py-1 text-contrast">
						<span class="text-lg font-semibold">{{ section.label }}</span>
						<span
							class="rounded-full bg-surface-5 px-2 py-0.5 text-xs font-semibold text-secondary"
						>
							{{ section.rows.length.toLocaleString('en-US') }}
						</span>
						<DropdownIcon
							class="ml-auto size-5 shrink-0 text-secondary transition-transform"
							:class="{ 'rotate-180': open }"
						/>
					</span>
				</template>
				<Table
					v-model:selected-ids="selectedIds[section.id]"
					v-model:sort-column="sortState[section.id].column"
					v-model:sort-direction="sortState[section.id].direction"
					:columns="columns"
					:data="section.rows"
					row-key="id"
					show-selection
					table-layout="fixed"
					table-min-width="72rem"
				>
					<template #cell-created="{ row }">
						{{ formatDate(row.created) }}
					</template>
					<template #cell-updated="{ row }">
						{{ formatDate(row.updated) }}
					</template>
					<template #cell-projectCount="{ row }">
						<div class="flex h-full items-center justify-end">
							<CollectionProjectsMenu
								v-if="row.projectIds.length > 0"
								:collection-id="row.id"
								:project-ids="row.projectIds"
								@loaded="onProjectsLoaded(row.id, $event)"
							/>
							<span
								v-else
								class="inline-flex min-w-12 items-center justify-end rounded-lg px-2 py-1"
							>
								{{ formatCount(row.projectCount) }}
							</span>
						</div>
					</template>
					<template #cell-name="{ row }">
						<div class="flex min-w-0 items-center gap-2">
							<NuxtLink
								:to="`/collection/${row.id}`"
								class="flex min-w-0 items-center gap-3 text-contrast hover:underline"
							>
								<Avatar :src="row.iconUrl" alt="" size="32px" no-shadow />
								<span class="truncate font-semibold">{{ row.name }}</span>
							</NuxtLink>
							<span
								v-if="row.missingCumulativeCount > 0"
								v-tooltip="missingCumulativeLabel(row.missingCumulativeCount)"
								class="inline-flex shrink-0 text-orange"
								:aria-label="missingCumulativeLabel(row.missingCumulativeCount)"
							>
								<StarOffIcon aria-hidden="true" class="size-5" />
							</span>
							<span
								v-if="row.onlyInCumulativeCount > 0"
								v-tooltip="onlyInCumulativeLabel(row.onlyInCumulativeCount)"
								class="inline-flex shrink-0 text-orange"
								:aria-label="onlyInCumulativeLabel(row.onlyInCumulativeCount)"
							>
								<IssuesIcon aria-hidden="true" class="size-5" />
							</span>
						</div>
					</template>
					<template #cell-visibility="{ row }">
						<span class="inline-flex items-center gap-1.5 font-semibold">
							<component
								:is="visibilityIcon(row.visibility)"
								aria-hidden="true"
								class="size-4 shrink-0"
							/>
							{{ visibilityLabel(row.visibility) }}
						</span>
					</template>
					<template #cell-actions="{ row }">
						<div class="flex items-center justify-end gap-1">
							<IconButton
								v-if="row.section === 'unfeatured'"
								v-tooltip="'New POTW'"
								label="New POTW"
								:disabled="!collections"
								@click="createModal?.openPotw($event, row)"
							>
								<CalendarPlusIcon />
							</IconButton>
							<IconButton v-tooltip="'Edit'" label="Edit" @click="openEdit(row.id, $event)">
								<EditIcon />
							</IconButton>
							<TeleportOverflowMenu
								v-if="rowMenuOptions(row).length > 0"
								label="More actions"
								tooltip="More actions"
								:options="rowMenuOptions(row)"
							>
								<MoreVerticalIcon />
							</TeleportOverflowMenu>
						</div>
					</template>
					<template #empty-state>
						<div class="flex h-24 items-center justify-center text-secondary">No collections</div>
					</template>
				</Table>
			</Accordion>
		</div>

		<StaffCollectionCreateModal ref="createModal" :collections="collections" />
		<StaffCollectionPublishModal
			ref="publishModal"
			:collections="collections"
			:publishing="addContents.isPending.value"
			@confirm="confirmAddContents"
		/>

		<NewModal ref="bulkModal" header="Edit selected collections">
			<form class="flex w-[32rem] max-w-full flex-col gap-4" @submit.prevent="submitBulk">
				<p class="m-0 text-sm text-secondary">
					{{ selectionLabel(selectedCollections.length) }}. Keep leaves a field unchanged.
				</p>
				<div class="flex flex-col gap-2">
					<span class="font-semibold text-contrast">Icon</span>
					<Chips
						v-model="bulkIconMode"
						aria-label="Icon"
						:items="iconModes"
						:format-label="iconModeLabel"
						:capitalize="false"
						:disabled-items="bulkEdit.isPending.value ? [...iconModes] : []"
					/>
					<div v-if="bulkIconMode === 'replace'" class="flex items-center gap-4">
						<Avatar :src="bulkIconPreview" alt="Replacement icon" size="108px" no-shadow />
						<div class="flex flex-col items-start gap-2">
							<FileButton
								:disabled="!globals?.max_collection_icon_size || bulkEdit.isPending.value"
								:max-size="globals?.max_collection_icon_size"
								accept="image/png,image/jpeg,image/gif,image/webp"
								prompt="Upload icon"
								aria-label="Upload icon"
								@change="showBulkIcon"
							>
								<UploadIcon />
							</FileButton>
							<Button
								type="outlined"
								:disabled="bulkEdit.isPending.value || bulkIconLoading"
								@click="useBulkFeaturedIcon"
							>
								Use featured icon
							</Button>
							<Button
								v-if="bulkIconPreview"
								:disabled="bulkEdit.isPending.value"
								@click="clearBulkIcon"
							>
								<TrashIcon />
								Clear icon
							</Button>
						</div>
					</div>
					<p v-else-if="bulkIconMode === 'remove'" class="m-0 text-sm text-secondary">
						Icons will be removed from the selected collections.
					</p>
				</div>
				<div class="flex flex-col gap-2">
					<span class="font-semibold text-contrast">Visibility</span>
					<Chips
						v-model="bulkVisibilityMode"
						aria-label="Visibility"
						:items="visibilityModes"
						:format-label="bulkVisibilityLabel"
						:capitalize="false"
						:disabled-items="bulkEdit.isPending.value ? [...visibilityModes] : []"
					/>
				</div>
				<div v-if="COLLECTION_FLAGS" class="flex flex-col gap-2">
					<span class="font-semibold text-contrast">Flags</span>
					<Chips
						v-model="bulkFlagMode"
						aria-label="Flags"
						:items="flagModes"
						:format-label="flagModeLabel"
						:capitalize="false"
						:disabled-items="bulkEdit.isPending.value ? [...flagModes] : []"
					/>
				</div>
				<div class="flex justify-end gap-2">
					<Button type="outlined" :disabled="bulkEdit.isPending.value" @click="bulkModal?.hide()">
						<XIcon />
						Cancel
					</Button>
					<Button type="colored" color="brand" native-type="submit" :disabled="!canApplyBulk">
						<EditIcon />
						{{ bulkEdit.isPending.value ? 'Updating...' : 'Apply' }}
					</Button>
				</div>
			</form>
		</NewModal>

		<CollectionEditModal ref="editModal" @saved="onCollectionSaved" />

		<FloatingActionBar
			:shown="selectedCollections.length > 0"
			aria-label="Selected collections"
			hide-when-modal-open
		>
			<div class="flex items-center gap-0.5">
				<div
					class="relative h-8 shrink-0"
					:style="{ width: `${selectedIconStackWidth}px` }"
					aria-hidden="true"
				>
					<div
						v-for="(collection, index) in visibleSelectedCollections"
						:key="collection.id"
						v-tooltip="collection.name"
						class="absolute top-0 flex h-8 w-8 items-center justify-center overflow-hidden rounded-lg border-[1.5px] border-solid border-surface-3 bg-surface-4"
						:style="{
							left: `${index * SELECTED_ICON_STACK_OFFSET}px`,
							zIndex: visibleSelectedCollections.length - index,
						}"
					>
						<img
							v-if="collection.icon_url"
							:src="collection.icon_url"
							alt=""
							class="h-full w-full rounded-lg object-cover"
						/>
						<BoxIcon v-else class="h-full w-full text-primary" />
					</div>
					<div
						v-if="selectedIconOverflowCount > 0"
						class="absolute top-0 flex h-8 w-8 items-center justify-center rounded-lg border-[1.5px] border-solid border-surface-3 bg-surface-4 text-xs font-bold text-contrast"
						:style="{
							left: `${visibleSelectedCollections.length * SELECTED_ICON_STACK_OFFSET}px`,
							zIndex: 0,
						}"
					>
						+{{ selectedIconOverflowCount }}
					</div>
				</div>
				<span class="px-3 py-2 text-base font-semibold tabular-nums text-contrast">
					{{ selectionLabel(selectedCollections.length) }}
				</span>
				<div class="mx-0.5 h-6 w-px bg-surface-5" />
				<Button
					v-tooltip="'Clear'"
					type="quiet"
					class="!text-primary"
					:disabled="bulkEdit.isPending.value"
					@click="clearSelection"
				>
					<XIcon class="cq-show-icon hidden" />
					<span class="bar-label">Clear</span>
				</Button>
			</div>
			<div class="ml-auto flex items-center gap-0.5">
				<Button
					v-tooltip="'Edit selected'"
					type="colored"
					color="brand"
					:disabled="bulkEdit.isPending.value"
					@click="openBulkEdit"
				>
					<EditIcon />
					<span class="bar-label">Edit selected</span>
				</Button>
			</div>
		</FloatingActionBar>
	</div>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	BoxIcon,
	BracesIcon,
	CalendarIcon,
	CalendarPlusIcon,
	DropdownIcon,
	EditIcon,
	EyeOffIcon,
	GlassesIcon,
	GlobeIcon,
	IssuesIcon,
	LinkIcon,
	LockIcon,
	MoreVerticalIcon,
	PackageOpenIcon,
	PaintbrushIcon,
	PlugIcon,
	PlusIcon,
	SearchIcon,
	StarIcon,
	StarOffIcon,
	TrashIcon,
	UnknownIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Accordion,
	Avatar,
	Button,
	type ButtonMenuOption,
	Chips,
	EmptyState,
	FileButton,
	FloatingActionBar,
	IconButton,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	NewModal,
	Table,
	type TableColumn,
	TeleportOverflowMenu,
	useGlobals,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'

import CollectionEditModal from '~/components/ui/create/CollectionEditModal.vue'
import CollectionProjectsMenu from '~/components/ui/moderation/CollectionProjectsMenu.vue'
import StaffCollectionCreateModal from '~/components/ui/moderation/StaffCollectionCreateModal.vue'
import StaffCollectionPublishModal from '~/components/ui/moderation/StaffCollectionPublishModal.vue'
import {
	addProjectsToCollection,
	COLLECTION_FLAGS,
	collectionErrorMessage,
	CUMULATIVE_FEATURED_COLLECTION_ID,
	FEATURED_COLLECTION_SECTIONS as SECTIONS,
	type FeaturedCollectionSectionId as SectionId,
	featureFlagTitle,
	flagsForBulkMode,
	flagsWithFeatured,
	flagsWithoutFeature,
	flagsWithPotw,
	groupFeaturedCollections,
	imageExtension,
	useCollectionIconFile,
	useFeaturedCollectionSections,
} from '~/composables/featured-collections'
import {
	modrinthCollectionsQueryKey,
	modrinthCollectionsQueryOptions,
} from '~/composables/queries/collections'

useHead({ title: 'Featured collections - Modrinth' })

const { isSectionOpen, setSectionOpen } = useFeaturedCollectionSections()
const iconModes = ['keep', 'replace', 'remove'] as const
type BulkIconMode = (typeof iconModes)[number]
const visibilityModes = ['keep', 'listed', 'unlisted', 'private'] as const
type BulkVisibilityMode = (typeof visibilityModes)[number]
const flagModes = ['keep', 'unfeatured', 'featured', 'potw'] as const
type BulkFlagMode = (typeof flagModes)[number]
type BulkEditInput = {
	ids: string[]
	iconMode: BulkIconMode
	iconFile: File | null
	visibility: BulkVisibilityMode
	flags: BulkFlagMode
}

type SortColumn = 'created' | 'updated' | 'projectCount' | 'name' | 'visibility'
type ColumnKey = SortColumn | 'actions'
type SortDirection = 'asc' | 'desc'

type CollectionRow = {
	id: string
	name: string
	iconUrl: string | null
	created: string
	updated: string
	projectCount: number
	projectIds: string[]
	missingCumulativeCount: number
	onlyInCumulativeCount: number
	flags: number
	visibility: Labrinth.Collections.CollectionStatus
	section: SectionId
}

const DISCOVERY_PROJECT_TYPES = [
	{ id: 'mods', projectType: 'mod', label: 'View mods', icon: BoxIcon },
	{
		id: 'resourcepacks',
		projectType: 'resourcepack',
		label: 'View resource packs',
		icon: PaintbrushIcon,
	},
	{ id: 'datapacks', projectType: 'datapack', label: 'View data packs', icon: BracesIcon },
	{ id: 'shaders', projectType: 'shader', label: 'View shaders', icon: GlassesIcon },
	{ id: 'modpacks', projectType: 'modpack', label: 'View modpacks', icon: PackageOpenIcon },
	{ id: 'plugins', projectType: 'plugin', label: 'View plugins', icon: PlugIcon },
] as const

const knownProjectTypes = reactive(new Map<string, Set<Labrinth.Projects.v3.ProjectType>>())

function onProjectsLoaded(id: string, projects: Labrinth.Projects.v3.Project[]) {
	const collection = collections.value?.find((item) => item.id === id)
	if (!collection) return
	const found = new Set(projects.map((project) => project.id))
	if (collection.projects.some((projectId) => !found.has(projectId))) return
	const types = new Set<Labrinth.Projects.v3.ProjectType>()
	for (const project of projects) {
		for (const type of project.project_types) types.add(type)
	}
	knownProjectTypes.set(id, types)
}

const columns: TableColumn<ColumnKey>[] = [
	{
		key: 'name',
		label: 'Collection',
		enableSorting: true,
	},
	{
		key: 'projectCount',
		label: 'Projects',
		align: 'right',
		enableSorting: true,
		width: '8rem',
		cellClass: 'tabular-nums',
	},
	{
		key: 'visibility',
		label: 'Visibility',
		enableSorting: true,
		width: '9rem',
		headerClass: 'pl-8',
		cellClass: 'pl-8',
	},
	{
		key: 'updated',
		label: 'Date updated',
		enableSorting: true,
		defaultSortDirection: 'desc',
		width: '14rem',
		headerClass: 'pl-8',
		cellClass: 'pl-8 tabular-nums',
	},
	{
		key: 'created',
		label: 'Date created',
		enableSorting: true,
		defaultSortDirection: 'desc',
		width: '12rem',
		cellClass: 'tabular-nums',
	},
	{
		key: 'actions',
		width: '9.5rem',
		align: 'right',
	},
]

const dateFormatter = new Intl.DateTimeFormat('en-US', {
	dateStyle: 'medium',
	timeStyle: 'short',
})

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const { data: globals } = useGlobals()
const createModal = useTemplateRef<InstanceType<typeof StaffCollectionCreateModal>>('createModal')
const publishModal =
	useTemplateRef<InstanceType<typeof StaffCollectionPublishModal>>('publishModal')
const bulkModal = useTemplateRef<InstanceType<typeof NewModal>>('bulkModal')
const editModal = useTemplateRef<InstanceType<typeof CollectionEditModal>>('editModal')

const titleQuery = ref('')
const bulkIconMode = ref<BulkIconMode>('keep')
const bulkVisibilityMode = ref<BulkVisibilityMode>('keep')
const bulkFlagMode = ref<BulkFlagMode>('keep')
const {
	file: bulkIconFile,
	preview: bulkIconPreview,
	loading: bulkIconLoading,
	clear: clearBulkIcon,
	setFromFileList: showBulkIcon,
	setFeaturedIcon: setBulkFeaturedIcon,
} = useCollectionIconFile()

const SORT_STORAGE_KEY = 'moderation:featured-collections:sort'
const SECTION_IDS = SECTIONS.map((section) => section.id)
const selectedIds = reactive<Record<SectionId, string[]>>({
	unfeatured: [],
	potw: [],
	featured: [],
})
const SORT_COLUMNS: SortColumn[] = ['name', 'visibility', 'projectCount', 'updated', 'created']

type SectionSort = { column: SortColumn; direction: SortDirection }
type SortState = Record<SectionId, SectionSort>

function defaultSortState(): SortState {
	return {
		unfeatured: { column: 'updated', direction: 'desc' },
		potw: { column: 'updated', direction: 'desc' },
		featured: { column: 'updated', direction: 'desc' },
	}
}

function readSortState(): SortState {
	const state = defaultSortState()
	if (!import.meta.client) return state
	try {
		const parsed: unknown = JSON.parse(localStorage.getItem(SORT_STORAGE_KEY) ?? 'null')
		if (!parsed || typeof parsed !== 'object') return state
		for (const id of SECTION_IDS) {
			const entry = (parsed as Record<string, unknown>)[id]
			if (!entry || typeof entry !== 'object') continue
			const column = (entry as { column?: unknown }).column
			const direction = (entry as { direction?: unknown }).direction
			if (SORT_COLUMNS.includes(column as SortColumn)) state[id].column = column as SortColumn
			if (direction === 'asc' || direction === 'desc') state[id].direction = direction
		}
	} catch {
		return state
	}
	return state
}

const sortState = reactive(defaultSortState())
const sortReady = ref(false)

onMounted(() => {
	const saved = readSortState()
	for (const id of SECTION_IDS) {
		sortState[id].column = saved[id].column
		sortState[id].direction = saved[id].direction
	}
	sortReady.value = true
})

watch(
	sortState,
	(value) => {
		if (!sortReady.value) return
		localStorage.setItem(SORT_STORAGE_KEY, JSON.stringify(value))
	},
	{ deep: true },
)

const {
	data: collections,
	isPending,
	isError,
	error,
	refetch,
} = useQuery(modrinthCollectionsQueryOptions(client))

const cumulativeProjectIds = computed(() => {
	const collection = collections.value?.find(
		(item) => item.id === CUMULATIVE_FEATURED_COLLECTION_ID,
	)
	return collection ? new Set(collection.projects) : null
})
const projectsInOtherCollections = computed(() => {
	const ids = new Set<string>()
	for (const collection of collections.value ?? []) {
		if (collection.id === CUMULATIVE_FEATURED_COLLECTION_ID) continue
		for (const id of collection.projects ?? []) ids.add(id)
	}
	return ids
})

const SELECTED_ICON_STACK_OFFSET = 24
const selectedCollections = computed(() => {
	const ids = new Set(SECTION_IDS.flatMap((section) => selectedIds[section]))
	return (collections.value ?? []).filter((collection) => ids.has(collection.id))
})
const visibleSelectedCollections = computed(() => selectedCollections.value.slice(0, 3))
const selectedIconOverflowCount = computed(() => Math.max(0, selectedCollections.value.length - 3))
const selectedIconStackWidth = computed(() => {
	if (selectedCollections.value.length === 0) return 0
	return (
		32 +
		(visibleSelectedCollections.value.length - 1 + (selectedIconOverflowCount.value > 0 ? 1 : 0)) *
			SELECTED_ICON_STACK_OFFSET
	)
})

watch(collections, (items) => {
	if (!items) return
	const ids = new Set(items.map((item) => item.id))
	for (const section of SECTION_IDS) {
		const next = selectedIds[section].filter((id) => ids.has(id))
		if (next.length !== selectedIds[section].length) selectedIds[section] = next
	}
})

const addContents = useMutation({
	mutationFn: async (input: {
		sourceId: string
		sourceName: string
		destinationId: string
		destinationName: string
		projectIds: string[]
	}) => ({
		added: await addProjectsToCollection(client, input.destinationId, input.projectIds),
	}),
	onSuccess: async ({ added }, input) => {
		addNotification({
			title:
				added === 0 ? `Already in ${input.destinationName}` : `Added to ${input.destinationName}`,
			text:
				added === 0
					? input.sourceName
					: added === 1
						? `${input.sourceName}: 1 project added`
						: `${input.sourceName}: ${formatCount(added)} projects added`,
			type: 'success',
		})
		publishModal.value?.hide()
		await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
	onError: (error) => {
		addNotification({
			title: 'Could not add projects',
			text: collectionErrorMessage(error),
			type: 'error',
		})
	},
})

function isAdding(id: string) {
	return addContents.isPending.value && addContents.variables.value?.sourceId === id
}

function openAddContents(row: CollectionRow, event: MouseEvent) {
	if (row.projectIds.length === 0 || isAdding(row.id)) return
	publishModal.value?.open(event, { id: row.id, name: row.name, projectIds: row.projectIds })
}

function confirmAddContents(input: {
	sourceId: string
	sourceName: string
	destinationId: string
	destinationName: string
	projectIds: string[]
}) {
	if (input.projectIds.length === 0 || addContents.isPending.value) return
	addContents.mutate(input)
}

const updateFlags = useMutation({
	mutationFn: (input: { id: string; name: string; flags: number }) =>
		client.labrinth.collections.edit(input.id, { collection_flags: input.flags }),
	onSuccess: async (_result, input) => {
		addNotification({
			title: featureFlagTitle(input.flags),
			text: input.name,
			type: 'success',
		})
		await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
	onError: (error) => {
		addNotification({
			title: 'Could not update collection',
			text: collectionErrorMessage(error),
			type: 'error',
		})
	},
})

const bulkEdit = useMutation({
	mutationFn: (input: BulkEditInput) => applyBulkEdit(input),
	onSuccess: async ({ updated, failures, completedIds }) => {
		const completed = new Set(completedIds)
		for (const section of SECTION_IDS) {
			selectedIds[section] = selectedIds[section].filter((id) => !completed.has(id))
		}
		if (updated === 0 && failures.length === 0) {
			addNotification({
				title: 'No changes',
				text: 'Selected collections already match.',
				type: 'success',
			})
			bulkModal.value?.hide()
		} else if (failures.length === 0) {
			addNotification({
				title: 'Collections updated',
				text: updatedLabel(updated),
				type: 'success',
			})
			bulkModal.value?.hide()
		} else {
			addNotification({
				title: 'Some collections were not updated',
				text: bulkFailureText(failures),
				type: 'error',
			})
			if (updated > 0) {
				addNotification({
					title: 'Collections updated',
					text: updatedLabel(updated),
					type: 'success',
				})
				bulkModal.value?.hide()
			}
		}
		await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
})

const canApplyBulk = computed(
	() =>
		selectedCollections.value.length > 0 &&
		(bulkIconMode.value !== 'keep' ||
			bulkVisibilityMode.value !== 'keep' ||
			(COLLECTION_FLAGS && bulkFlagMode.value !== 'keep')) &&
		(bulkIconMode.value !== 'replace' || (bulkIconFile.value !== null && !bulkIconLoading.value)) &&
		!bulkEdit.isPending.value,
)

const VISIBILITY = {
	listed: { label: 'Public', icon: GlobeIcon, rank: 0 },
	unlisted: { label: 'Unlisted', icon: LinkIcon, rank: 1 },
	private: { label: 'Private', icon: LockIcon, rank: 2 },
	rejected: { label: 'Rejected', icon: XIcon, rank: 3 },
	unknown: { label: 'Unknown', icon: UnknownIcon, rank: 4 },
}

const sections = computed(() => {
	const groups = groupFeaturedCollections(collections.value ?? [], titleQuery.value)
	return SECTIONS.map((section) => {
		const sort = sortState[section.id]
		return {
			...section,
			rows: groups[section.id]
				.map((collection) => toRow(collection, section.id))
				.sort((a, b) => compareRows(a, b, sort.column, sort.direction)),
		}
	})
})

function countMissing(ids: readonly string[], present: Set<string> | null) {
	if (!present) return 0
	let missing = 0
	for (const id of ids) {
		if (!present.has(id)) missing += 1
	}
	return missing
}

function projectsLabel(count: number, detail: string) {
	return `${formatCount(count)} ${count === 1 ? 'project' : 'projects'} ${detail}`
}

function missingCumulativeLabel(count: number) {
	return projectsLabel(count, 'not in cumulative Featured projects collection')
}

function onlyInCumulativeLabel(count: number) {
	return projectsLabel(count, 'not in any other collection')
}

function toRow(collection: Labrinth.Collections.Collection, section: SectionId): CollectionRow {
	const projectIds = collection.projects ?? []
	const cumulative = collection.id === CUMULATIVE_FEATURED_COLLECTION_ID
	return {
		id: collection.id,
		name: collection.name,
		iconUrl: collection.icon_url,
		created: collection.created,
		updated: collection.updated,
		projectCount: projectIds.length,
		projectIds,
		missingCumulativeCount: cumulative ? 0 : countMissing(projectIds, cumulativeProjectIds.value),
		onlyInCumulativeCount: cumulative
			? countMissing(projectIds, projectsInOtherCollections.value)
			: 0,
		flags: collection.collection_flags ?? 0,
		visibility: collection.status,
		section,
	}
}

function isUpdating(id: string) {
	return updateFlags.isPending.value && updateFlags.variables.value?.id === id
}

function updateCollectionFlags(row: CollectionRow, flags: number) {
	if (isUpdating(row.id)) return
	updateFlags.mutate({ id: row.id, name: row.name, flags })
}

function rowMenuOptions(row: CollectionRow): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = []

	if (COLLECTION_FLAGS) {
		const pending = isUpdating(row.id)
		options.push({
			id: row.section === 'unfeatured' ? 'feature' : 'unfeature',
			label: row.section === 'unfeatured' ? 'Feature' : 'Unfeature',
			icon: row.section === 'unfeatured' ? StarIcon : EyeOffIcon,
			disabled: pending,
			action: () =>
				updateCollectionFlags(
					row,
					row.section === 'unfeatured'
						? flagsWithFeatured(row.flags)
						: flagsWithoutFeature(row.flags),
				),
		})

		if (row.section !== 'potw') {
			options.push({
				id: 'potw',
				label: 'Mark as PotW',
				icon: CalendarIcon,
				disabled: pending,
				action: () => updateCollectionFlags(row, flagsWithPotw(row.flags)),
			})
		}
	}

	if (row.projectIds.length > 0) {
		if (options.length > 0) options.push({ type: 'divider' })
		options.push({ type: 'heading', label: 'View in discovery' }, ...discoveryOptions(row), {
			type: 'divider',
		})
		options.push({
			id: 'add-contents',
			label: 'Add contents to...',
			icon: StarIcon,
			tone: 'orange',
			disabled: isAdding(row.id),
			action: (event) => openAddContents(row, event),
		})
	}

	return options
}

function discoveryOptions(row: CollectionRow) {
	const types = knownProjectTypes.get(row.id)
	const pid = row.projectIds.map((id) => `project_id:${id}`)
	return DISCOVERY_PROJECT_TYPES.map((type) => {
		const applies = !types || types.has(type.projectType)
		return {
			id: type.id,
			type: 'link' as const,
			label: type.label,
			icon: type.icon,
			disabled: !applies,
			...(applies ? {} : { tooltip: 'No projects of this type' }),
			to: {
				path: `/discover/${type.id}`,
				query: { pid },
			},
		}
	})
}

function compareRows(
	a: CollectionRow,
	b: CollectionRow,
	column: SortColumn,
	direction: SortDirection,
) {
	const factor = direction === 'asc' ? 1 : -1
	switch (column) {
		case 'name':
			return a.name.localeCompare(b.name, 'en', { numeric: true, sensitivity: 'base' }) * factor
		case 'visibility':
			return (VISIBILITY[a.visibility].rank - VISIBILITY[b.visibility].rank) * factor
		case 'projectCount':
			return (a.projectCount - b.projectCount) * factor
		case 'created':
			return (Date.parse(a.created) - Date.parse(b.created)) * factor
		case 'updated':
			return (Date.parse(a.updated) - Date.parse(b.updated)) * factor
	}
}

function formatDate(value: string) {
	return dateFormatter.format(new Date(value))
}

function formatCount(value: number) {
	return value.toLocaleString('en-US')
}

function openEdit(id: string, event: MouseEvent) {
	const collection = collections.value?.find((item) => item.id === id)
	if (!collection) return
	editModal.value?.show(collection, event)
}

async function onCollectionSaved(collectionName: string) {
	addNotification({
		title: 'Collection updated',
		text: collectionName,
		type: 'success',
	})
	await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
}

function visibilityLabel(value: Labrinth.Collections.CollectionStatus) {
	return VISIBILITY[value].label
}

function visibilityIcon(value: Labrinth.Collections.CollectionStatus) {
	return VISIBILITY[value].icon
}

function selectionLabel(count: number) {
	return count === 1 ? '1 collection selected' : `${formatCount(count)} collections selected`
}

function updatedLabel(count: number) {
	return count === 1 ? '1 collection updated' : `${formatCount(count)} collections updated`
}

function iconModeLabel(value: BulkIconMode) {
	if (value === 'keep') return 'Keep'
	if (value === 'replace') return 'Replace'
	return 'Remove'
}

function bulkVisibilityLabel(value: BulkVisibilityMode) {
	if (value === 'keep') return 'Keep'
	return visibilityLabel(value)
}

function flagModeLabel(value: BulkFlagMode) {
	if (value === 'keep') return 'Keep'
	if (value === 'unfeatured') return 'Unfeatured'
	if (value === 'featured') return 'Featured'
	return 'Project of the week'
}

function bulkFailureText(failures: { name: string; message: string }[]) {
	if (failures.length === 1) return `${failures[0]?.name}: ${failures[0]?.message}`
	const names = failures
		.slice(0, 3)
		.map((failure) => failure.name)
		.join(', ')
	const extra = failures.length > 3 ? `, and ${failures.length - 3} more` : ''
	return `${names}${extra}`
}

function clearSelection() {
	for (const section of SECTION_IDS) selectedIds[section] = []
}

function resetBulkForm() {
	clearBulkIcon()
	bulkIconMode.value = 'keep'
	bulkVisibilityMode.value = 'keep'
	bulkFlagMode.value = 'keep'
}

async function useBulkFeaturedIcon() {
	try {
		await setBulkFeaturedIcon()
	} catch (error) {
		addNotification({
			title: 'Could not load featured icon',
			text: collectionErrorMessage(error),
			type: 'error',
		})
	}
}

async function mapLimit<T>(items: T[], limit: number, task: (item: T) => Promise<void>) {
	if (items.length === 0) return
	let index = 0
	async function worker() {
		while (index < items.length) {
			const current = items[index]
			index += 1
			if (current === undefined) continue
			await task(current)
		}
	}
	await Promise.all(Array.from({ length: Math.min(limit, items.length) }, () => worker()))
}

async function applyBulkEdit(input: BulkEditInput) {
	const byId = new Map((collections.value ?? []).map((collection) => [collection.id, collection]))
	const failures: { id: string; name: string; message: string }[] = []
	const completedIds: string[] = []
	let updated = 0

	await mapLimit(input.ids, 4, async (id) => {
		const collection = byId.get(id)
		if (!collection) {
			completedIds.push(id)
			return
		}
		try {
			const wrote = await applyBulkToCollection(collection, input)
			if (wrote) updated += 1
			completedIds.push(id)
		} catch (error) {
			failures.push({ id, name: collection.name, message: collectionErrorMessage(error) })
		}
	})

	return { updated, failures, completedIds }
}

async function applyBulkToCollection(
	collection: Labrinth.Collections.Collection,
	input: BulkEditInput,
) {
	let wrote = false
	const changes: Labrinth.Collections.EditCollectionRequest = {}
	if (input.visibility !== 'keep' && collection.status !== input.visibility) {
		changes.status = input.visibility
	}
	if (COLLECTION_FLAGS && input.flags !== 'keep') {
		const nextFlags = flagsForBulkMode(collection.collection_flags ?? 0, input.flags)
		if (nextFlags !== (collection.collection_flags ?? 0)) changes.collection_flags = nextFlags
	}
	if (Object.keys(changes).length > 0) {
		await client.labrinth.collections.edit(collection.id, changes)
		wrote = true
	}
	if (input.iconMode === 'remove') {
		if (collection.icon_url || collection.raw_icon_url) {
			await client.labrinth.collections.deleteIcon(collection.id)
			wrote = true
		}
	} else if (input.iconMode === 'replace') {
		if (!input.iconFile) throw new Error('Choose an icon to apply.')
		await client.labrinth.collections.editIcon(
			collection.id,
			input.iconFile,
			imageExtension(input.iconFile),
		)
		wrote = true
	}
	return wrote
}

function openBulkEdit(event: MouseEvent) {
	if (selectedCollections.value.length === 0) return
	resetBulkForm()
	bulkEdit.reset()
	bulkModal.value?.show(event)
}

function submitBulk() {
	if (!canApplyBulk.value) return
	bulkEdit.mutate({
		ids: selectedCollections.value.map((collection) => collection.id),
		iconMode: bulkIconMode.value,
		iconFile: bulkIconFile.value,
		visibility: bulkVisibilityMode.value,
		flags: COLLECTION_FLAGS ? bulkFlagMode.value : 'keep',
	})
}
</script>
