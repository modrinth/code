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
		/>

		<ModerationQueueModal
			ref="queueModal"
			:filters="filters"
			:queue="queueKind"
			:order="sort"
			:busy="startingQueue"
			:skip-processed-ids="
				!modSettings.get(moderationSettings.General.IncludeNonProcessingProjects)
			"
			@start-ids="startModeratingByIds"
			@view="viewTable"
			@start="startFilteredQueue($event)"
		/>
		<ConfettiExplosion v-if="visible" />
		<QueueSummaryModal
			ref="queueSummaryModal"
			:completed-ids="moderationQueue.currentQueue.completed"
			:skipped-ids="moderationQueue.currentQueue.skipped"
			@review-skipped="reviewSkippedQueue"
		/>

		<ModerationRecentlyChangedTable v-if="recent" v-model:filters="recentFilters" />
		<div v-else class="flex flex-col gap-2.5">
			<div class="flex flex-wrap items-center gap-2">
				<div role="group" aria-label="Sort order">
					<Combobox v-model="sort" :options="sortOptions" listbox>
						<template #prefix>
							<ArrowUpDownIcon class="size-5 shrink-0" aria-hidden="true" />
						</template>
					</Combobox>
				</div>
				<DropdownFilterBar
					v-model="toolbarFilters"
					:categories="filterCategories"
					add-label="Filters"
					:show-label="false"
					apply-immediately
					clear-label="Clear"
				/>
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

			<p v-if="!isPending && !loadError" class="m-0 text-sm text-secondary" aria-live="polite">
				<template v-if="totalPages > 1">{{ pageRange }}</template>
				<template v-else>
					{{ formatNumber.format(totalProjects) }}
					matching {{ totalProjects === 1 ? 'project' : 'projects' }}
				</template>
			</p>

			<div v-if="isPending" role="status" class="flex justify-center py-12 text-secondary">
				<LoaderCircleIcon class="size-6 animate-spin" aria-hidden="true" />
				<span class="sr-only">Loading projects…</span>
			</div>
			<Table
				v-else
				:columns="columns"
				:data="tableRows"
				row-key="id"
				table-layout="auto"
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
							class="flex items-center gap-1 font-semibold text-secondary"
						>
							<component :is="projectTypeIcon(type)" class="size-4 shrink-0" aria-hidden="true" />
							<span>{{ projectTypeLabels[type] ?? 'Project' }}</span>
						</div>
					</div>
					<span v-else>Unknown type</span>
				</template>
				<template #cell-visibility="{ row }">
					<Badge :type="row.visibility === 'public' ? 'approved' : row.visibility" />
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
						<IconButton
							v-tooltip="'Open in Modview'"
							label="Open in Modview"
							:disabled="startingQueue"
							@click="startFilteredQueue(selection, project.id)"
						>
							<ScaleIcon aria-hidden="true" />
						</IconButton>
					</div>
				</template>
				<template #empty-state>
					<div class="flex h-48 items-center justify-center gap-2 text-secondary">
						<div v-if="loadError" class="flex flex-col items-center gap-2">
							<p class="m-0">Couldn’t load projects.</p>
							<Button @click="refetch()">Retry</Button>
						</div>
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
import { ArrowUpDownIcon, LoaderCircleIcon, ScaleIcon, ServerIcon } from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import {
	Badge,
	Button,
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
	Pagination,
	SegmentedControl,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { useLocalStorage } from '@vueuse/core'
import dayjs from 'dayjs'
import relativeTime from 'dayjs/plugin/relativeTime'
import ConfettiExplosion from 'vue-confetti-explosion'

import { projectTypeLabels } from '~/components/project-review/project-info/type-labels'
import ModerationQueueBanner from '~/components/ui/moderation/ModerationQueueBanner.vue'
import ModerationQueueModal from '~/components/ui/moderation/ModerationQueueModal.vue'
import ModerationQueueProjectCell from '~/components/ui/moderation/ModerationQueueProjectCell.vue'
import ModerationRecentlyChangedTable from '~/components/ui/moderation/ModerationRecentlyChangedTable.vue'
import QueueSummaryModal from '~/components/ui/moderation/QueueSummaryModal.vue'
import { projectFlagKeysQueryOptions } from '~/composables/queries/project-flag'
import {
	defaultModerationQueueFilters,
	moderationFlagOptions,
	type ModerationQueueFilters,
	defaultRecentlyChangedFilters,
	type ModerationView,
	type RecentlyChangedFilters,
	recentlyChangedWithinDays,
	moderationViewLabels,
	type ModerationQueueSelection,
	queueOrderOptions,
	moderationProjectTypes,
	moderationScheduledOutcomes,
	moderationSubmissionKinds,
} from '~/helpers/moderation-queue'
import { useFetchingLoadingBar } from '~/composables/fetching-loading-bar'
import { useModerationQueue } from '~/services/moderation/queue'
import { findNextEligibleQueueProject } from '~/services/moderation/queue-eligibility'

useHead({ title: 'Project review - Modrinth' })

type QueueKind = Labrinth.Moderation.Internal.QueueKind
type QueueOrder = Labrinth.Moderation.Internal.QueueOrder
type QueuePreferences = {
	queue: ModerationView
	order: QueueOrder
	filters: ModerationQueueFilters
}

const { addNotification } = injectNotificationManager()
dayjs.extend(relativeTime)
const formatRelativeTime = (date: string) => dayjs(date).locale('en').fromNow()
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
		order: 'oldest_first',
		filters: defaultModerationQueueFilters(),
	},
	{ initOnMounted: true, mergeDefaults: true },
)
const views: ModerationView[] = ['in_review', 'scheduled_for_approval', 'recently_changed']
const route = useRoute()
const router = useRouter()
function linkedValues(key: string) {
	const value = route.query[key]
	return (Array.isArray(value) ? value : [value]).filter(
		(entry): entry is string => typeof entry === 'string' && entry.length > 0,
	)
}
function linkedOrder(): QueueOrder | undefined {
	const order = linkedValues('order')[0]
	return order === 'oldest_first' || order === 'newest_first' ? order : undefined
}

const linkedView = linkedValues('view')[0] as ModerationView | undefined
if (linkedView && views.includes(linkedView) && linkedView !== 'recently_changed') {
	const submission = linkedValues('submission')[0]
	preferences.value = {
		queue: linkedView,
		order: linkedOrder() ?? 'oldest_first',
		filters: {
			project_types: linkedValues('type'),
			project_flags: linkedValues('flag'),
			submission_kind:
				submission === 'new' || submission === 'resubmission' ? submission : undefined,
		},
	}
} else if (linkedView === 'recently_changed') {
	preferences.value = { ...preferences.value, queue: linkedView }
}

const defaultRecentFilters = defaultRecentlyChangedFilters()
const recentFilters = ref<RecentlyChangedFilters>(
	linkedView === 'recently_changed' ? linkedRecentFilters() : defaultRecentFilters,
)
function linkedRecentFilters(): RecentlyChangedFilters {
	const outcome = linkedValues('outcome')[0]
	const source = linkedValues('source')[0]
	const days = Number(linkedValues('within')[0])
	return {
		outcome:
			outcome === 'any'
				? undefined
				: outcome === 'approved' || outcome === 'rejected' || outcome === 'withheld'
					? outcome
					: defaultRecentFilters.outcome,
		source:
			source === 'any'
				? undefined
				: source === 'auto' || source === 'manual'
					? source
					: defaultRecentFilters.source,
		changed_within:
			recentlyChangedWithinDays.find((option) => option === days) ??
			defaultRecentFilters.changed_within,
		order: linkedOrder() ?? defaultRecentFilters.order,
	}
}

const filters = computed<ModerationQueueFilters>(() => {
	const saved = preferences.value.filters
	return {
		project_types: saved.project_types.filter((type) =>
			moderationProjectTypes.some((option) => option.value === type),
		),
		project_flags: saved.project_flags,
		submission_kind: saved.submission_kind,
	}
})
const view = computed(() => preferences.value.queue)
const recent = computed(() => view.value === 'recently_changed')
const queueKind = computed<QueueKind>(() =>
	view.value === 'recently_changed' ? 'in_review' : view.value,
)
const scheduled = computed(() => queueKind.value === 'scheduled_for_approval')
const modpacksOnly = computed(
	() => filters.value.project_types.length === 1 && filters.value.project_types[0] === 'modpack',
)
const sortOptions = computed(() => [...queueOrderOptions(queueKind.value)])
const sort = computed({
	get: () =>
		sortOptions.value.some((option) => option.value === preferences.value.order)
			? preferences.value.order
			: 'oldest_first',
	set: (order: QueueOrder) => {
		preferences.value = { ...preferences.value, order }
	},
})
/** Not sent to the API yet: the queue query has no scheduled outcome filter. */
const scheduledOutcomes = ref<string[]>([])
const toolbarFilters = computed<Record<string, string[]>>({
	get: () => ({
		project_types: filters.value.project_types,
		submission_kind: filters.value.submission_kind ? [filters.value.submission_kind] : [],
		project_flags: filters.value.project_flags,
		scheduled_outcome: scheduledOutcomes.value,
	}),
	set: (values) => {
		scheduledOutcomes.value = values.scheduled_outcome ?? []
		const submission = values.submission_kind?.at(-1)
		applyFilters({
			project_types: values.project_types ?? [],
			submission_kind:
				submission === 'new' || submission === 'resubmission' ? submission : undefined,
			project_flags: values.project_flags ?? [],
		})
	},
})

const {
	data: flagKeys,
	isPending: flagKeysPending,
	isError: flagKeysError,
} = useQuery(projectFlagKeysQueryOptions(client))
const filterCategories = computed<DropdownFilterBarCategory[]>(() => [
	{ key: 'project_types', label: 'Project type', options: moderationProjectTypes },
	{ key: 'submission_kind', label: 'Submission', options: [...moderationSubmissionKinds] },
	{
		key: 'project_flags',
		label: 'Review flags',
		searchable: true,
		searchPlaceholder: 'Search flags',
		emptyOptionsLabel: flagKeysError.value
			? 'Couldn’t load flags.'
			: flagKeysPending.value
				? 'Loading flags…'
				: 'No flags yet.',
		options: moderationFlagOptions(flagKeys.value ?? [], filters.value.project_flags),
	},
	...(scheduled.value
		? [{ key: 'scheduled_outcome', label: 'Outcome', options: moderationScheduledOutcomes }]
		: []),
])

const linkQuery = computed(() => {
	if (recent.value) {
		const { outcome, source, changed_within, order } = recentFilters.value
		return {
			view: view.value,
			outcome: outcome === defaultRecentFilters.outcome ? undefined : (outcome ?? 'any'),
			source: source === defaultRecentFilters.source ? undefined : (source ?? 'any'),
			within:
				changed_within === defaultRecentFilters.changed_within ? undefined : String(changed_within),
			order: order === defaultRecentFilters.order ? undefined : order,
		}
	}
	const { project_types, project_flags, submission_kind } = filters.value
	return {
		view: view.value,
		order: sort.value === 'oldest_first' ? undefined : sort.value,
		type: project_types,
		submission: submission_kind,
		flag: project_flags,
	}
})
onMounted(() => {
	watch(linkQuery, (query) => router.replace({ query }), { immediate: true, deep: true })
})

const itemsPerPage = 100
const currentPage = ref(1)
const pageOffset = computed(() => (currentPage.value - 1) * itemsPerPage)
const selection = computed(() => ({
	...filters.value,
	queue_kind: queueKind.value,
	order: sort.value,
}))
watch(
	selection,
	() => {
		currentPage.value = 1
	},
	{ flush: 'sync' },
)

const pageRequest = computed(() => ({
	...selection.value,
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
	placeholderData: (previous) => previous,
})
const projects = computed(() => data.value?.projects ?? [])
const totalProjects = computed(() => data.value?.total ?? 0)
const totalPages = computed(() => Math.ceil(totalProjects.value / itemsPerPage))
const pageRange = computed(() => {
	const first = formatNumber.format(pageOffset.value + 1)
	const last = formatNumber.format(pageOffset.value + projects.value.length)
	return `Showing ${first}–${last} of ${formatNumber.format(totalProjects.value)}`
})
const columns = computed<TableColumn[]>(() => [
	{ key: 'name', label: 'Project' },
	{ key: 'project_types', label: 'Project type', headerClass: 'pl-4', cellClass: 'pl-4' },
	{ key: 'visibility', label: 'Requested status', headerClass: 'pl-4', cellClass: 'pl-4' },
	{ key: 'submission', label: 'Submission', headerClass: 'pl-4', cellClass: 'pl-4' },
	{
		key: 'date',
		label: scheduled.value ? 'Scheduled approval' : 'Queued',
		headerClass: 'pl-4',
		cellClass: 'whitespace-nowrap pl-4',
	},
	{ key: 'actions', align: 'right', cellClass: 'pl-4' },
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
	if (preferences.value.order !== sort.value)
		preferences.value = { ...preferences.value, order: sort.value }
}

function switchQueue(queue: ModerationView) {
	if (queue === view.value) return
	preferences.value = { ...preferences.value, queue, order: 'oldest_first' }
}

function viewTable({
	queue_kind,
	order,
	project_types,
	project_flags,
	submission_kind,
}: ModerationQueueSelection) {
	preferences.value = {
		queue: queue_kind,
		order,
		filters: { project_types, project_flags, submission_kind },
	}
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
) {
	const start = projectId ? ids.indexOf(projectId) : 0
	if (start < 0 || !ids.length) return null
	const candidates = ids.slice(start)
	const next = await findNextEligibleQueueProject(
		client,
		moderationQueue,
		projectId ? [projectId] : candidates,
		true,
		skipProcessed,
	)
	if (!next) return null
	await moderationQueue.setQueue(candidates.slice(next.excluded.length), skipProcessed, selection)
	return next.project
}

function startModeratingByIds(projectIds: string[], skipProcessedIds: boolean) {
	return runReview(
		() => prepareQueue(projectIds, skipProcessedIds),
		'None of the provided projects are available to review.',
	)
}

function startFilteredQueue(request: ModerationQueueSelection, projectId?: string) {
	return runReview(async () => {
		const { ids } = await client.labrinth.moderation_internal.queryQueueIds({
			...request,
			limit: 0,
		})
		return prepareQueue(
			ids,
			!modSettings.value.get(moderationSettings.General.IncludeNonProcessingProjects),
			request,
			projectId,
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
		if (!next) return null
		await moderationQueue.startSkippedReview()
		await moderationQueue.excludeProjects(next.excluded)
		return next.project
	}, 'All previously skipped projects are already moderated or locked by others.')
}
</script>
