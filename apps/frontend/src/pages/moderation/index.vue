<template>
	<div class="flex flex-col gap-4">
		<SegmentedControl
			class="self-start"
			:model-value="view"
			:items="views"
			:format-label="(value) => moderationViewLabels[value]"
			aria-label="Moderation queue"
			@update:model-value="switchQueue"
		/>

		<ModerationQueueBanner
			v-if="view === 'in_review'"
			:queue="moderationQueue.currentQueue"
			:hydrated="mounted && moderationQueue.hydrated"
			:busy="startingQueue"
			@choose="queueModal?.show()"
			@clear="clearQueue"
			@resume="resumeQueue"
			@view="viewTable"
			@view-projects="viewProjects"
		/>

		<ModerationQueueModal
			ref="queueModal"
			:filters="filters"
			:queue="queueKind"
			:sort="sort"
			:scheduled-outcomes="scheduledOutcomes"
			:busy="startingQueue"
			:skip-processed-ids="
				!modSettings.get(moderationSettings.General.IncludeNonProcessingProjects)
			"
			@start-ids="startModeratingByIds"
			@view="viewTable"
			@view-projects="viewProjects"
			@start="(selection, temporary) => startFilteredQueue(selection, undefined, temporary)"
		/>
		<CancelScheduledOutcomeModal ref="cancelModal" />
		<ConfettiExplosion v-if="visible" />
		<QueueSummaryModal
			ref="queueSummaryModal"
			:completed-ids="moderationQueue.currentQueue.completed"
			:skipped-ids="moderationQueue.currentQueue.skipped"
			@review-skipped="reviewSkippedQueue"
		/>

		<ModerationRecentlyChangedTable
			v-if="recent"
			v-model:filters="recentFilters"
			v-model:search="search"
		/>
		<div v-else class="flex flex-col gap-2.5">
			<div class="flex flex-wrap items-center gap-2">
				<Input
					v-model="search"
					:icon="SearchIcon"
					type="search"
					autocomplete="off"
					placeholder="Search projects…"
					aria-label="Search projects"
					clearable
					wrapper-class="w-72"
				/>
				<div role="group" aria-label="Sort order" class="flex items-center gap-2">
					<Combobox
						v-model="sortField"
						:options="sortFieldOptions"
						dropdown-min-width="12rem"
						aria-label="Sort by"
						listbox
					>
						<template #prefix>
							<ArrowUpDownIcon class="size-5 shrink-0" aria-hidden="true" />
						</template>
					</Combobox>
					<IconButton
						v-tooltip="sortDirectionLabel"
						:label="`${sortDirectionLabel}. Click to reverse.`"
						:circular="false"
						@click="toggleSortDirection"
					>
						<SortAscIcon v-if="sortDirection === 'asc'" class="!text-contrast" aria-hidden="true" />
						<SortDescIcon v-else class="!text-contrast" aria-hidden="true" />
					</IconButton>
				</div>
				<div role="group" aria-label="Tech review">
					<Combobox
						v-model="techReview"
						:options="[...moderationTechReviewOptions]"
						dropdown-min-width="13rem"
						listbox
					>
						<template #selected>{{ techReviewShortLabel(techReview) }}</template>
					</Combobox>
				</div>
				<DropdownFilterBar
					v-model="toolbarFilters"
					:categories="filterCategories"
					checkbox-position="right"
					add-label="Filters"
					:show-label="false"
					clear-label="Clear"
				/>
				<Button
					v-if="projectFilter.length"
					v-tooltip="'Show every project again'"
					@click="projectFilter = []"
				>
					{{ formatNumber.format(projectFilter.length) }}
					{{ projectFilter.length === 1 ? 'project ID' : 'project IDs' }}
					<XIcon aria-hidden="true" />
				</Button>
			</div>

			<div class="flex flex-wrap items-center justify-between gap-2">
				<div v-if="!isPending && !loadError" class="mt-1 flex items-center gap-3">
					<p class="m-0 text-sm text-secondary" aria-live="polite">
						<template v-if="totalPages > 1">{{ pageRange }}</template>
						<template v-else>
							{{ formatNumber.format(totalProjects) }}
							matching {{ totalProjects === 1 ? 'project' : 'projects' }}
						</template>
					</p>
					<CopyIdsLink :fetch-ids="fetchMatchingIds" :disabled="!totalProjects" />
				</div>
				<Pagination
					v-if="totalPages > 1 && !loadError"
					class="ml-auto"
					role="group"
					aria-label="Pagination above the project table"
					:page="currentPage"
					:count="totalPages"
					@switch-page="currentPage = $event"
				/>
			</div>

			<div v-if="isPending" role="status" class="flex justify-center py-12 text-secondary">
				<LoaderCircleIcon class="size-6 animate-spin" aria-hidden="true" />
				<span class="sr-only">Loading projects…</span>
			</div>
			<Table
				v-else
				:columns="columns"
				:data="tableRows"
				row-key="id"
				table-layout="fixed"
				table-min-width="65rem"
				role="region"
				aria-label="Projects in the moderation queue"
				:aria-busy="isFetching"
				:class="{ 'opacity-60 transition-opacity': isPlaceholderData }"
			>
				<template #cell-name="{ row }">
					<ModerationQueueProjectCell :project="row" :show-external-dependencies="modpacksOnly" />
				</template>
				<template #cell-project_types="{ row }">
					<div v-if="row.project_types.length" class="flex flex-col gap-1 py-2">
						<div
							v-for="type in row.project_types"
							:key="type"
							class="flex items-center gap-1 font-medium text-secondary"
						>
							<component :is="projectTypeIcon(type)" class="size-4 shrink-0" aria-hidden="true" />
							<span>{{ projectTypeLabels[type] ?? 'Project' }}</span>
						</div>
					</div>
					<span v-else>Unknown type</span>
				</template>
				<template #cell-visibility="{ row }">
					<Badge
						class="!font-medium"
						:type="row.visibility === 'public' ? 'approved' : row.visibility"
					/>
				</template>
				<template #cell-outcome="{ row: project }">
					<span
						v-if="project.scheduled_outcome"
						class="inline-flex items-center gap-1 font-medium"
						:style="{ color: `var(--color-${outcomeTags[project.scheduled_outcome].color})` }"
					>
						<component
							:is="outcomeTags[project.scheduled_outcome].icon"
							class="size-4 shrink-0"
							aria-hidden="true"
						/>
						{{ outcomeTags[project.scheduled_outcome].label }}
					</span>
					<span v-else>—</span>
				</template>
				<template #cell-submitted="{ row: project }">
					<time
						v-if="project.queued"
						:datetime="project.queued"
						:title="formatDateTime.format(new Date(project.queued))"
					>
						{{ formatRelativeTime(project.queued) }}
					</time>
					<span v-else>—</span>
				</template>
				<template #cell-date="{ row: project }">
					<time
						v-if="project.date"
						:datetime="project.date"
						:title="formatDateTime.format(new Date(project.date))"
					>
						{{ formatRelativeTime(project.date) }}
					</time>
					<span v-else>—</span>
					<time
						v-if="!scheduled && project.submission === 'Resubmission' && project.initial_queued"
						:datetime="project.initial_queued"
						:title="formatDateTime.format(new Date(project.initial_queued))"
						class="block text-xs"
					>
						First submitted {{ formatRelativeTime(project.initial_queued) }}
					</time>
				</template>
				<template #header-actions><span class="sr-only">Actions</span></template>
				<template #cell-actions="{ row: project }">
					<div class="flex items-center justify-end gap-2">
						<CopyCode v-tooltip="'Copy project ID'" :text="project.id" />
						<CopyLinkButton
							copy-label="Copy project link"
							:url="`https://modrinth.com/project/${project.id}`"
						/>
						<ButtonLink
							v-tooltip="'Open in Modview'"
							:href="modviewLink(project.id)"
							aria-label="Open in Modview"
							:disabled="startingQueue"
							circular
							icon-only
							@click.exact.prevent="startFilteredQueue(selection, project.id)"
						>
							<ScaleIcon aria-hidden="true" />
						</ButtonLink>
						<IconButton
							v-if="scheduled && project.scheduled_outcome"
							v-tooltip="cancelScheduledOutcomeLabel(project.scheduled_outcome)"
							type="colored"
							color="orange"
							:label="cancelScheduledOutcomeLabel(project.scheduled_outcome)"
							:disabled="cancelModal?.pending"
							@click="
								cancelModal?.prompt(
									{
										id: project.id,
										name: project.name,
										icon_url: project.icon_url,
										outcome: project.scheduled_outcome,
										deadline: project.scheduled_for,
									},
									$event,
								)
							"
						>
							<SpinnerIcon
								v-if="cancelModal?.pending && cancelModal?.pendingProjectId === project.id"
								class="animate-spin"
								aria-hidden="true"
							/>
							<TimerOffIcon v-else aria-hidden="true" />
						</IconButton>
					</div>
				</template>
				<template #empty-state>
					<div class="flex h-48 items-center justify-center gap-2 text-secondary">
						<div v-if="loadError" class="flex flex-col items-center gap-2">
							<p class="m-0">Couldn’t load projects.</p>
							<Button @click="refetch()">Retry</Button>
						</div>
						<template v-else-if="projectFilter.length">
							None of these project IDs match this queue and filters.
						</template>
						<template v-else-if="searchQuery">No projects match this search and filters.</template>
						<template v-else>No projects match this queue and filters.</template>
					</div>
				</template>
			</Table>

			<div
				v-if="totalPages > 1 && !loadError"
				class="flex flex-wrap items-center justify-between gap-2"
			>
				<p class="m-0 text-sm text-secondary">
					{{ pageRange }}
				</p>
				<Pagination
					class="ml-auto"
					role="group"
					aria-label="Pagination below the project table"
					:page="currentPage"
					:count="totalPages"
					@switch-page="currentPage = $event"
				/>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ArrowUpDownIcon,
	CheckCircleIcon,
	EyeOffIcon,
	LoaderCircleIcon,
	ScaleIcon,
	SearchIcon,
	ServerIcon,
	SortAscIcon,
	SortDescIcon,
	SpinnerIcon,
	TimerOffIcon,
	XCircleIcon,
	XIcon,
} from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import {
	Badge,
	Button,
	ButtonLink,
	Combobox,
	CopyCode,
	CopyLinkButton,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	getProjectTypeIcon,
	IconButton,
	injectLoadingState,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	Pagination,
	SegmentedControl,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { refDebounced, useLocalStorage } from '@vueuse/core'
import type { Component } from 'vue'
import ConfettiExplosion from 'vue-confetti-explosion'

import { createRelativeTimeFormatter } from '~/components/project-review/format'
import { projectTypeLabels } from '~/components/project-review/project-info/type-labels'
import CancelScheduledOutcomeModal from '~/components/ui/moderation/CancelScheduledOutcomeModal.vue'
import CopyIdsLink from '~/components/ui/moderation/CopyIdsLink.vue'
import ModerationQueueBanner from '~/components/ui/moderation/ModerationQueueBanner.vue'
import ModerationQueueModal from '~/components/ui/moderation/ModerationQueueModal.vue'
import ModerationQueueProjectCell from '~/components/ui/moderation/ModerationQueueProjectCell.vue'
import ModerationRecentlyChangedTable from '~/components/ui/moderation/ModerationRecentlyChangedTable.vue'
import QueueSummaryModal from '~/components/ui/moderation/QueueSummaryModal.vue'
import { usePrefetchCreatorStats } from '~/composables/creator-project-stats'
import { useFetchingLoadingBar } from '~/composables/fetching-loading-bar'
import { useModerationFilterCategories } from '~/composables/moderation-filter-categories'
import {
	cancelScheduledOutcomeLabel,
	type ScheduledOutcome,
} from '~/composables/moderation-outcome-schedule'
import {
	defaultModerationQueueFilters,
	defaultQueueSort,
	defaultQueueSortDirection,
	defaultRecentlyChangedFilters,
	defaultTechReview,
	joinQueueSort,
	moderationChangeSources,
	type ModerationQueueFilters,
	type ModerationQueueKind,
	moderationQueueRequest,
	type ModerationQueueSelection,
	moderationReviewOutcomes,
	moderationTechReviewOptions,
	type ModerationView,
	moderationViewLabels,
	parseModerationQueueFilters,
	parseModerationView,
	parseQueueSort,
	parseRecentlyChangedFilters,
	queueSortDirectionLabel,
	type QueueSortField,
	queueSortFieldOptions,
	type RecentlyChangedFilters,
	recentlyChangedWithinDays,
	scheduledOutcomeOptions,
	splitQueueSort,
	techReviewShortLabel,
	tickedValues,
} from '~/helpers/moderation-queue'
import { useModerationQueue } from '~/services/moderation/queue'
import { findNextEligibleQueueProject } from '~/services/moderation/queue-eligibility'

useHead({ title: 'Project review - Modrinth' })

type QueueSort = Labrinth.Moderation.Internal.QueueSort
type QueueOrder = Labrinth.Moderation.Internal.QueueOrder
type QueuePreferences = {
	/** May hold a view saved before the scheduled queues were merged; read it with {@link parseModerationView}. */
	queue: string
	/** Each queue's sort; a queue without one uses its default. */
	sorts?: Partial<Record<ModerationQueueKind, QueueSort>>
	/** The sort both queues shared before `sorts` replaced it. */
	sort?: unknown
	/** The sort saved before `sort` replaced it. */
	order?: unknown
	filters: ModerationQueueFilters
	scheduled_outcomes: ScheduledOutcome[]
}

const { addNotification } = injectNotificationManager()
const formatRelativeTime = createRelativeTimeFormatter({ style: 'narrow' })
const formatDateTime = new Intl.DateTimeFormat('en', {
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'UTC',
})

const formatNumber = new Intl.NumberFormat('en')
const moderationQueue = useModerationQueue()
const modSettings = useModerationSettings()
const client = injectModrinthClient()
const loadingState = injectLoadingState()
const cancelModal = useTemplateRef('cancelModal')

const queueSummaryModal =
	useTemplateRef<InstanceType<typeof QueueSummaryModal>>('queueSummaryModal')
const queueModal = useTemplateRef<InstanceType<typeof ModerationQueueModal>>('queueModal')
const startingQueue = ref(false)
const mounted = ref(false)
onMounted(() => {
	mounted.value = true
})

const visible = ref(false)
if (import.meta.client && history.state?.confetti) {
	setTimeout(async () => {
		history.state.confetti = false
		visible.value = true
		await nextTick()
		setTimeout(() => {
			visible.value = false
		}, 5000)
	}, 1000)
}

if (import.meta.client && history.state?.queueSummary) {
	setTimeout(async () => {
		history.state.queueSummary = false
		await nextTick()
		queueSummaryModal.value?.show()
	}, 1000)
}

const preferences = useLocalStorage<QueuePreferences>(
	'moderation-project-review',
	{
		queue: 'in_review',
		filters: defaultModerationQueueFilters(),
		scheduled_outcomes: [],
	},
	{ initOnMounted: true, mergeDefaults: true },
)
const views: ModerationView[] = ['in_review', 'scheduled', 'recently_changed']
const route = useRoute()
const router = useRouter()
function linkedValues(key: string) {
	const value = route.query[key]
	return (Array.isArray(value) ? value : [value]).filter(
		(entry): entry is string => typeof entry === 'string' && entry.length > 0,
	)
}
function linkedRecentOrder(): QueueOrder | undefined {
	const order = linkedValues('order')[0]
	return order === 'oldest_first' || order === 'newest_first' ? order : undefined
}

const linkedView = parseModerationView(linkedValues('view')[0])
const search = ref(linkedValues('q')[0] ?? '')
const debouncedSearch = refDebounced(search, 300)
const searchQuery = computed(() => debouncedSearch.value.trim() || undefined)
/** Project IDs or slugs the table is limited to, from a project ID queue. Not saved or linked. */
const projectFilter = ref<string[]>([])

const defaultRecentFilters = defaultRecentlyChangedFilters()
const recentFilters = useLocalStorage<RecentlyChangedFilters>(
	'moderation-recently-reviewed',
	defaultRecentlyChangedFilters(),
	{
		initOnMounted: true,
		serializer: { read: parseRecentlyChangedFilters, write: (value) => JSON.stringify(value) },
	},
)
/** Applies filters from a shared link over the saved ones. */
function applyLinkedState() {
	if (!linkedView) return
	if (linkedView.view === 'recently_changed') {
		preferences.value = { ...preferences.value, queue: linkedView.view }
		recentFilters.value = linkedRecentFilters()
		return
	}
	preferences.value = {
		queue: linkedView.view,
		sorts: {
			...preferences.value.sorts,
			[linkedView.view]: parseQueueSort(
				linkedView.view,
				linkedValues('sort')[0],
				linkedValues('order')[0],
			),
		},
		filters: linkedQueueFilters(),
		scheduled_outcomes:
			linkedView.outcomes ?? tickedValues(scheduledOutcomeOptions, linkedValues('outcome')),
	}
}
applyLinkedState()
onMounted(applyLinkedState)
function linkedQueueFilters() {
	return parseModerationQueueFilters({
		project_types: linkedValues('type'),
		project_flags: linkedValues('flag'),
		submission_kinds: linkedValues('submission'),
		tech_review: linkedValues('tech_review')[0],
	})
}
/** Link parameters for queue filters, the reverse of {@link linkedQueueFilters}. */
function queueFilterLink(queueFilters: ModerationQueueFilters) {
	return {
		type: queueFilters.project_types,
		submission: queueFilters.submission_kinds,
		flag: queueFilters.project_flags,
		tech_review:
			queueFilters.tech_review === defaultTechReview ? undefined : queueFilters.tech_review,
	}
}
function linkedRecentFilters(): RecentlyChangedFilters {
	const outcomes = linkedValues('outcome')
	const sources = linkedValues('source')
	const days = Number(linkedValues('within')[0])
	return {
		...linkedQueueFilters(),
		outcomes: tickedValues(moderationReviewOutcomes, outcomes).slice(0, 1),
		sources: sources.includes('any')
			? []
			: sources.length
				? tickedValues(moderationChangeSources, sources)
				: defaultRecentFilters.sources,
		reviewers: [...new Set(linkedValues('reviewer'))],
		changed_within:
			recentlyChangedWithinDays.find((option) => option === days) ??
			defaultRecentFilters.changed_within,
		order: linkedRecentOrder() ?? defaultRecentFilters.order,
	}
}

const filters = computed(() => parseModerationQueueFilters(preferences.value.filters))
const savedView = computed(() => parseModerationView(preferences.value.queue))
const view = computed<ModerationView>(() => savedView.value?.view ?? 'in_review')
const recent = computed(() => view.value === 'recently_changed')
const queueKind = computed<ModerationQueueKind>(() =>
	view.value === 'recently_changed' ? 'in_review' : view.value,
)
const scheduled = computed(() => queueKind.value === 'scheduled')
/** A view saved before the scheduled queues were merged keeps its outcome until the filter is changed. */
const scheduledOutcomes = computed(() => {
	const saved = tickedValues(scheduledOutcomeOptions, preferences.value.scheduled_outcomes)
	return saved.length ? saved : (savedView.value?.outcomes ?? [])
})
const modpacksOnly = computed(
	() => filters.value.project_types.length === 1 && filters.value.project_types[0] === 'modpack',
)
const sortFieldOptions = computed(() => queueSortFieldOptions(queueKind.value))
const sort = computed({
	get: () =>
		parseQueueSort(
			queueKind.value,
			preferences.value.sorts?.[queueKind.value] ?? preferences.value.sort,
			preferences.value.order,
		),
	set: (sort: QueueSort) => {
		preferences.value = {
			...preferences.value,
			sorts: { ...preferences.value.sorts, [queueKind.value]: sort },
		}
	},
})
const sortField = computed({
	get: () => splitQueueSort(sort.value).field,
	set: (field: QueueSortField) => {
		sort.value = joinQueueSort(field, defaultQueueSortDirection(field))
	},
})
const sortDirection = computed(() => splitQueueSort(sort.value).direction)
const sortDirectionLabel = computed(() => queueSortDirectionLabel(sort.value))

function toggleSortDirection() {
	sort.value = joinQueueSort(sortField.value, sortDirection.value === 'asc' ? 'desc' : 'asc')
}
const toolbarFilters = computed<Record<string, string[]>>({
	get: () => ({
		...(scheduled.value ? { scheduled_outcomes: scheduledOutcomes.value } : {}),
		project_types: filters.value.project_types,
		submission_kinds: filters.value.submission_kinds,
		project_flags: filters.value.project_flags,
	}),
	set: (values) => {
		if (scheduled.value) {
			preferences.value = {
				...preferences.value,
				queue: 'scheduled',
				scheduled_outcomes: tickedValues(scheduledOutcomeOptions, values.scheduled_outcomes),
			}
		}
		applyFilters({
			...parseModerationQueueFilters(values),
			tech_review: filters.value.tech_review,
		})
	},
})
const techReview = computed({
	get: () => filters.value.tech_review,
	set: (tech_review: ModerationQueueFilters['tech_review']) => {
		applyFilters({ ...filters.value, tech_review })
	},
})

const outcomeTags: Record<ScheduledOutcome, { label: string; color: string; icon: Component }> = {
	approved: { label: 'Approved', color: 'green', icon: CheckCircleIcon },
	withheld: { label: 'Withheld', color: 'orange', icon: EyeOffIcon },
	rejected: { label: 'Rejected', color: 'red', icon: XCircleIcon },
}

const queueFilterCategories = useModerationFilterCategories(() => filters.value.project_flags)
const filterCategories = computed<DropdownFilterBarCategory[]>(() => [
	...(scheduled.value
		? [{ key: 'scheduled_outcomes', label: 'Outcome', options: [...scheduledOutcomeOptions] }]
		: []),
	...queueFilterCategories.value,
])

const linkQuery = computed(() => {
	if (recent.value) {
		const { outcomes, sources, reviewers, changed_within, order } = recentFilters.value
		return {
			view: view.value,
			q: searchQuery.value,
			...queueFilterLink(recentFilters.value),
			outcome: outcomes,
			reviewer: reviewers,
			source:
				sources.join() === defaultRecentFilters.sources.join()
					? undefined
					: sources.length
						? sources
						: 'any',
			within:
				changed_within === defaultRecentFilters.changed_within ? undefined : String(changed_within),
			order: order === defaultRecentFilters.order ? undefined : order,
		}
	}
	return {
		view: view.value,
		q: searchQuery.value,
		sort: sort.value === defaultQueueSort(queueKind.value) ? undefined : sort.value,
		outcome: scheduled.value ? scheduledOutcomes.value : undefined,
		...queueFilterLink(filters.value),
	}
})
onMounted(() => {
	watch(linkQuery, (query) => router.replace({ query }), { immediate: true, deep: true })
})

const itemsPerPage = 100
const currentPage = ref(1)
const pageOffset = computed(() => (currentPage.value - 1) * itemsPerPage)
const selection = computed<ModerationQueueSelection>(() => ({
	...filters.value,
	queue_kind: queueKind.value,
	scheduled_outcomes: scheduled.value ? scheduledOutcomes.value : [],
	sort: sort.value,
	query: searchQuery.value,
	project_ids: projectFilter.value.length ? projectFilter.value : undefined,
}))
watch(
	selection,
	() => {
		currentPage.value = 1
	},
	{ flush: 'sync' },
)

const pageRequest = computed(() => ({
	...moderationQueueRequest(selection.value),
	limit: itemsPerPage,
	offset: pageOffset.value,
}))
const {
	data,
	isPending,
	isPlaceholderData,
	isFetching,
	error: loadError,
	refetch,
} = useQuery({
	queryKey: computed(() => ['moderation-projects', 'page', pageRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryQueue(queryKey[2], signal),
	enabled: computed(() => !recent.value),
	/** Keeps the previous page while filters change, but not when switching to another tab's projects. */
	placeholderData: (previous, previousQuery) => {
		const previousKind = previousQuery?.queryKey[2].queue?.kind
		return previousKind && (previousKind === 'scheduled') === scheduled.value ? previous : undefined
	},
})
const projects = computed(() => data.value?.projects ?? [])

/** Fetches every matching ID, refetching the table when its total has gone stale. */
async function fetchMatchingIds() {
	const { ids, total } = await client.labrinth.moderation_internal.queryQueueIds({
		...moderationQueueRequest(selection.value),
		limit: 0,
	})
	if (total !== totalProjects.value) void refetch()
	return ids
}

usePrefetchCreatorStats(
	computed(() =>
		projects.value.flatMap(({ ownership }) => (ownership?.kind === 'user' ? [ownership.id] : [])),
	),
)
const totalProjects = computed(() => data.value?.total ?? 0)
const totalPages = computed(() => Math.ceil(totalProjects.value / itemsPerPage))
const pageRange = computed(() => {
	const first = formatNumber.format(pageOffset.value + 1)
	const last = formatNumber.format(pageOffset.value + projects.value.length)
	return `Showing ${first}–${last} of ${formatNumber.format(totalProjects.value)}`
})
const columns = computed<TableColumn[]>(() => [
	{ key: 'name', label: 'Project' },
	{
		key: 'project_types',
		label: 'Project type',
		width: '8.5rem',
		headerClass: 'pl-4',
		cellClass: 'pl-4',
	},
	{
		key: 'visibility',
		label: 'Requested status',
		width: '9.5rem',
		headerClass: 'pl-4',
		cellClass: 'pl-4',
	},
	{
		key: 'submission',
		label: 'Submission',
		width: '7.5rem',
		headerClass: 'pl-4',
		cellClass: 'pl-4',
	},
	...(scheduled.value
		? [
				{
					key: 'submitted',
					label: 'Submitted',
					width: '7rem',
					headerClass: 'pl-4',
					cellClass: 'whitespace-nowrap pl-4',
				},
				{ key: 'outcome', label: 'Outcome', width: '8rem', headerClass: 'pl-4', cellClass: 'pl-4' },
			]
		: []),
	{
		key: 'date',
		label: scheduled.value ? 'Scheduled' : 'Queued',
		width: scheduled.value ? '6rem' : '11rem',
		headerClass: 'pl-4',
		cellClass: 'whitespace-nowrap pl-4',
	},
	{
		key: 'actions',
		align: 'right',
		width: scheduled.value ? '15.5rem' : '13rem',
		cellClass: 'pl-4',
	},
])
const tableRows = computed(() => {
	if (loadError.value) return []
	return projects.value.map((project) => ({
		...project,
		submission: submissionLabel(project),
		date: scheduled.value ? project.scheduled_for : project.queued,
	}))
})

function projectTypeIcon(type: string) {
	return type === 'server'
		? ServerIcon
		: getProjectTypeIcon(type as Parameters<typeof getProjectTypeIcon>[0])
}

function submissionLabel({ queued, initial_queued }: Labrinth.Moderation.Internal.QueueProject) {
	if (!queued || !initial_queued) return '—'
	if (queued === initial_queued) return 'New'
	return queued > initial_queued ? 'Resubmission' : '—'
}

useFetchingLoadingBar(isFetching)

watch([totalPages, isFetching], ([pages, loading]) => {
	if (!loading && currentPage.value > Math.max(1, pages)) currentPage.value = Math.max(1, pages)
})

function applyFilters(filters: ModerationQueueFilters) {
	preferences.value = { ...preferences.value, filters }
}

function switchQueue(queue: ModerationView) {
	if (queue === view.value) return
	preferences.value = {
		queue,
		sorts: preferences.value.sorts,
		sort: preferences.value.sort,
		order: preferences.value.order,
		filters: filters.value,
		scheduled_outcomes: scheduledOutcomes.value,
	}
}

function viewTable(selection: ModerationQueueSelection) {
	preferences.value = {
		queue: selection.queue_kind,
		sorts: { ...preferences.value.sorts, [selection.queue_kind]: selection.sort },
		filters: parseModerationQueueFilters(selection),
		scheduled_outcomes: selection.scheduled_outcomes,
	}
	search.value = selection.query ?? ''
	projectFilter.value = selection.project_ids ?? []
	currentPage.value = 1
}

/** Shows the given projects in the In review table, clearing the filters and search that could hide them. */
function viewProjects(projects: string[]) {
	preferences.value = {
		queue: 'in_review',
		sorts: preferences.value.sorts,
		filters: defaultModerationQueueFilters(),
		scheduled_outcomes: scheduledOutcomes.value,
	}
	search.value = ''
	projectFilter.value = [...new Set(projects)]
	currentPage.value = 1
}

async function clearQueue() {
	if (startingQueue.value) return
	try {
		await moderationQueue.resetQueue()
	} catch (error) {
		addNotification({
			title: 'Couldn’t clear the queue',
			text: error instanceof Error ? error.message : 'Try again.',
			type: 'error',
		})
	}
}

async function runReview(prepare: () => Promise<string | null>, unavailableText: string) {
	if (startingQueue.value) return
	startingQueue.value = true
	const token = loadingState.begin()
	try {
		const target = await prepare()
		if (!target) {
			addNotification({ title: 'No projects available', text: unavailableText, type: 'warning' })
			return
		}
		await moderationQueue.visitProject(target)
		await navigateTo({ path: '/moderation/project-review', query: { project: target } })
	} catch (error) {
		addNotification({
			title: 'Couldn’t start the review',
			text: error instanceof Error ? error.message : 'Try again.',
			type: 'error',
		})
	} finally {
		startingQueue.value = false
		loadingState.end(token)
	}
}

async function prepareQueue(
	ids: string[],
	skipProcessed: boolean,
	selection?: ModerationQueueSelection,
	projectId?: string,
	temporary?: boolean,
) {
	const start = projectId ? ids.indexOf(projectId) : 0
	const candidates = start < 0 && projectId ? [projectId] : ids.slice(start)
	if (!candidates.length) return null
	const next = await findNextEligibleQueueProject(
		client,
		moderationQueue,
		candidates,
		true,
		skipProcessed,
	)
	if (!next) return null
	await moderationQueue.setQueue(
		candidates.slice(next.excluded.length),
		skipProcessed,
		selection,
		temporary,
	)
	return next.project
}

function startModeratingByIds(projectIds: string[], skipProcessedIds: boolean, temporary: boolean) {
	return runReview(
		() => prepareQueue(projectIds, skipProcessedIds, undefined, undefined, temporary),
		'None of the provided projects are available to review.',
	)
}

function modviewLink(projectId: string) {
	return `/moderation/project-review?project=${encodeURIComponent(projectId)}`
}

function startFilteredQueue(
	request: ModerationQueueSelection,
	projectId?: string,
	temporary?: boolean,
) {
	return runReview(async () => {
		const { ids } = await client.labrinth.moderation_internal.queryQueueIds({
			...moderationQueueRequest(request),
			limit: 0,
		})
		return prepareQueue(
			ids,
			!modSettings.value.get(moderationSettings.General.IncludeNonProcessingProjects),
			request,
			projectId,
			temporary,
		)
	}, 'No matching projects are available to review.')
}

function resumeQueue() {
	if (!moderationQueue.hasItems) return reviewSkippedQueue()
	return runReview(async () => {
		const { activeProjectId, items } = moderationQueue.currentQueue
		const candidates =
			activeProjectId && items.includes(activeProjectId)
				? [activeProjectId, ...items.filter((id) => id !== activeProjectId)]
				: [...items]
		const next = await findNextEligibleQueueProject(client, moderationQueue, candidates, true)
		await moderationQueue.excludeProjects(next?.excluded ?? candidates)
		return next?.project ?? null
	}, 'The remaining projects are already moderated or locked by others.')
}

function reviewSkippedQueue() {
	return runReview(async () => {
		const { skipped, projectOrder } = moderationQueue.currentQueue
		const skippedIds = new Set(skipped)
		const candidates = projectOrder.filter((id) => skippedIds.has(id))
		const next = await findNextEligibleQueueProject(client, moderationQueue, candidates, true)
		await moderationQueue.startSkippedReview()
		await moderationQueue.excludeProjects(next?.excluded ?? candidates)
		return next?.project ?? null
	}, 'All previously skipped projects are already moderated or locked by others.')
}
</script>
