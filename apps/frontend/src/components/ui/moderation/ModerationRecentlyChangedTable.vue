<template>
	<div class="flex flex-col gap-2.5">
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
			<IconButton
				v-tooltip="orderLabel"
				:label="`${orderLabel}. Click to reverse.`"
				:circular="false"
				@click="order = order === 'newest_first' ? 'oldest_first' : 'newest_first'"
			>
				<SortDescIcon v-if="order === 'newest_first'" class="!text-contrast" aria-hidden="true" />
				<SortAscIcon v-else class="!text-contrast" aria-hidden="true" />
			</IconButton>
			<div role="group" aria-label="Reviewed within">
				<Combobox v-model="changedWithin" :options="changedWithinOptions" listbox>
					<template #prefix>
						<CalendarIcon class="size-5 shrink-0" aria-hidden="true" />
					</template>
				</Combobox>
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
			>
				<template #option="{ category, option, selected }">
					<span class="flex min-w-0 items-center gap-2">
						<Avatar
							v-if="category.key === 'reviewer'"
							:src="knownReviewers[option.value]?.avatar_url"
							size="1.5rem"
							circle
							no-shadow
							class="shrink-0"
						/>
						<span
							class="min-w-0 truncate font-semibold leading-tight"
							:class="selected ? 'text-contrast' : 'text-primary'"
						>
							{{ option.label }}
						</span>
					</span>
				</template>
			</DropdownFilterBar>
		</div>

		<div class="flex flex-wrap items-center justify-between gap-2">
			<div v-if="!isPending && !loadError" class="flex items-center gap-3">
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
			table-min-width="60rem"
			role="region"
			aria-label="Recently reviewed projects"
			:aria-busy="isFetching"
			:class="{ 'opacity-60 transition-opacity': isPlaceholderData }"
		>
			<template #cell-name="{ row }">
				<ModerationQueueProjectCell :project="row" :show-external-dependencies="false" />
			</template>
			<template #cell-change="{ row }">
				<span
					class="inline-flex items-center gap-1 font-medium"
					:style="{ color: `var(--color-${outcomeTags[row.to].color})` }"
				>
					<component :is="outcomeTags[row.to].icon" class="size-4 shrink-0" aria-hidden="true" />
					{{ outcomeLabels[row.to] }}
				</span>
			</template>
			<template #cell-source="{ row }">
				{{ row.source === 'auto' ? 'Automatic' : 'Manual' }}
			</template>
			<template #cell-changed_by="{ row }">
				<ModerationOwnerLink v-if="row.reviewer" :owner="row.reviewer" :copy-id="false" />
				<span v-else class="text-secondary">—</span>
			</template>
			<template #cell-changed_at="{ row }">
				<time :datetime="row.changed_at" :title="formatDateTime.format(new Date(row.changed_at))">
					{{ formatRelativeTime(row.changed_at) }}
				</time>
			</template>
			<template #header-actions><span class="sr-only">Actions</span></template>
			<template #cell-actions="{ row }">
				<div class="flex items-center justify-end gap-2">
					<CopyCode v-tooltip="'Copy project ID'" :text="row.id" />
					<CopyLinkButton
						copy-label="Copy project link"
						:url="`https://modrinth.com/project/${row.id}`"
					/>
					<ButtonLink
						v-tooltip="'Open in Modview'"
						:href="modviewLink(row.id)"
						aria-label="Open in Modview"
						circular
						icon-only
						@click.exact.prevent="openInModview(row.id)"
					>
						<ScaleIcon aria-hidden="true" />
					</ButtonLink>
				</div>
			</template>
			<template #empty-state>
				<div class="flex h-48 items-center justify-center gap-2 text-secondary">
					<div v-if="loadError" class="flex flex-col items-center gap-2">
						<p class="m-0">Couldn’t load projects.</p>
						<Button @click="refetch()">Retry</Button>
					</div>
					<template v-else-if="isPending" />
					<template v-else-if="searchQuery">No projects match this search and filters.</template>
					<template v-else>No projects changed outcome with these filters.</template>
				</div>
			</template>
		</Table>

		<div
			v-if="totalPages > 1 && !loadError"
			class="flex flex-wrap items-center justify-between gap-2"
		>
			<p class="m-0 mt-1 text-sm text-secondary">{{ pageRange }}</p>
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
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	CalendarIcon,
	CheckCircleIcon,
	EyeOffIcon,
	LoaderCircleIcon,
	ScaleIcon,
	SearchIcon,
	SortAscIcon,
	SortDescIcon,
	UpdatedIcon,
	XCircleIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	ButtonLink,
	Combobox,
	CopyCode,
	CopyLinkButton,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	IconButton,
	injectModrinthClient,
	Input,
	Pagination,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { refDebounced } from '@vueuse/core'
import dayjs from 'dayjs'
import { type Component, computed, ref, watch } from 'vue'

import { createRelativeTimeFormatter } from '~/components/project-review/format'
import { usePrefetchCreatorStats } from '~/composables/creator-project-stats'
import { useFetchingLoadingBar } from '~/composables/fetching-loading-bar'
import { useModerationFilterCategories } from '~/composables/moderation-filter-categories'
import {
	moderationChangeSources,
	moderationFilterRequest,
	moderationReviewOutcomes,
	moderationTechReviewOptions,
	parseModerationQueueFilters,
	type RecentlyChangedFilters,
	recentlyChangedWithinDays,
	singleTicked,
	techReviewShortLabel,
	tickedValues,
} from '~/helpers/moderation-queue'

import CopyIdsLink from './CopyIdsLink.vue'
import ModerationOwnerLink, { type ModerationOwner } from './ModerationOwnerLink.vue'
import ModerationQueueProjectCell from './ModerationQueueProjectCell.vue'

type ReviewOutcome = Labrinth.Moderation.Internal.ReviewOutcome
type QueueOrder = Labrinth.Moderation.Internal.QueueOrder

const formatRelativeTime = createRelativeTimeFormatter({ style: 'narrow' })
const formatDateTime = new Intl.DateTimeFormat('en', {
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'UTC',
})
const formatNumber = new Intl.NumberFormat('en')
const client = injectModrinthClient()

const outcomeLabels: Record<ReviewOutcome, string> = {
	never_reviewed: 'Not reviewed',
	approved: 'Approved',
	rejected: 'Rejected',
	withheld: 'Withheld',
}

function modviewLink(projectId: string) {
	return `/moderation/project-review?project=${encodeURIComponent(projectId)}`
}

function openInModview(projectId: string) {
	return navigateTo(modviewLink(projectId))
}

const outcomeTags: Record<ReviewOutcome, { color: string; icon: Component }> = {
	never_reviewed: { color: 'orange', icon: UpdatedIcon },
	approved: { color: 'green', icon: CheckCircleIcon },
	withheld: { color: 'orange', icon: EyeOffIcon },
	rejected: { color: 'red', icon: XCircleIcon },
}

const changedWithinLabels: Record<RecentlyChangedFilters['changed_within'], string> = {
	1: 'Last 24 hours',
	3: 'Last 3 days',
	7: 'Last 7 days',
	30: 'Last 30 days',
	90: 'Last 90 days',
	365: 'Last year',
}
const changedWithinOptions = recentlyChangedWithinDays.map((days) => ({
	value: days,
	label: changedWithinLabels[days],
}))
const filters = defineModel<RecentlyChangedFilters>('filters', { required: true })
const search = defineModel<string>('search', { required: true })
const debouncedSearch = refDebounced(search, 300)
const searchQuery = computed(() => debouncedSearch.value.trim() || undefined)
const queueFilterCategories = useModerationFilterCategories(() => filters.value.project_flags)
const filterCategories = computed<DropdownFilterBarCategory[]>(() => [
	{ key: 'outcome', label: 'Outcome', options: [...moderationReviewOutcomes] },
	{ key: 'source', label: 'Review type', options: [...moderationChangeSources] },
	{
		key: 'reviewer',
		label: 'Reviewer',
		options: reviewerOptions.value,
		searchable: true,
		searchPlaceholder: 'Search reviewers',
		emptyOptionsLabel: 'No manual reviews in this range.',
	},
	...queueFilterCategories.value,
])
const orderLabel = computed(() =>
	order.value === 'newest_first' ? 'Newest first' : 'Oldest first',
)
const order = computed({
	get: () => filters.value.order,
	set: (order: QueueOrder) => {
		filters.value = { ...filters.value, order }
	},
})

const techReview = computed({
	get: () => filters.value.tech_review,
	set: (tech_review: RecentlyChangedFilters['tech_review']) => {
		filters.value = { ...filters.value, tech_review }
	},
})

const changedWithin = computed({
	get: () => filters.value.changed_within,
	set: (changed_within: RecentlyChangedFilters['changed_within']) => {
		filters.value = { ...filters.value, changed_within }
	},
})

const toolbarFilters = computed<Record<string, string[]>>({
	get: () => {
		const { outcomes, sources, reviewers, project_types, submission_kinds, project_flags } =
			filters.value
		return {
			outcome: outcomes,
			source: sources,
			reviewer: reviewers,
			project_types,
			submission_kinds,
			project_flags,
		}
	},
	set: (values) => {
		const reviewers = [...new Set(values.reviewer ?? [])]
		const sources = tickedValues(moderationChangeSources, values.source)
		const addedReviewer = reviewers.some((id) => !filters.value.reviewers.includes(id))
		filters.value = {
			...filters.value,
			...parseModerationQueueFilters(values),
			tech_review: filters.value.tech_review,
			outcomes: latestTicked(
				tickedValues(moderationReviewOutcomes, values.outcome),
				filters.value.outcomes,
			),
			sources: addedReviewer && excludesManual(sources) ? ['manual'] : sources,
			reviewers,
		}
	},
})

/** Automatic changes have no reviewer, so picking one switches an automatic-only review type to manual. */
function excludesManual(sources: RecentlyChangedFilters['sources']) {
	return sources.length === 1 && sources[0] === 'auto'
}

/** Keeps the filter single-valued, as the API takes one outcome: a new tick replaces the old one. */
function latestTicked<T>(ticked: T[], previous: readonly T[]): T[] {
	if (ticked.length <= 1) return ticked
	const added = ticked.filter((value) => !previous.includes(value))
	return (added.length ? added : ticked).slice(-1)
}

const itemsPerPage = 100
const currentPage = ref(1)
const pageOffset = computed(() => (currentPage.value - 1) * itemsPerPage)
const selection = computed<Labrinth.Moderation.Internal.RecentlyChangedRequest>(() => ({
	...moderationFilterRequest(filters.value),
	query: searchQuery.value,
	outcome: filters.value.outcomes[0],
	source: singleTicked(filters.value.sources),
	changed_by: filters.value.reviewers.length ? filters.value.reviewers : undefined,
	changed_since: dayjs()
		.subtract(filters.value.changed_within, 'day')
		.startOf('minute')
		.toISOString(),
	order: filters.value.order,
}))
watch(
	[filters, searchQuery],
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
	queryKey: computed(() => ['moderation-projects', 'recently-changed', pageRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryRecentlyChanged(queryKey[2], signal),
	placeholderData: (previous) => previous,
})
const projects = computed(() =>
	(data.value?.projects ?? []).map((project) => ({
		...project,
		reviewer: reviewerOwner(project.changed_by),
	})),
)

usePrefetchCreatorStats(
	computed(() =>
		projects.value.flatMap(({ ownership }) => (ownership?.kind === 'user' ? [ownership.id] : [])),
	),
)
/** Every reviewer seen so far, so a picked reviewer keeps its name and avatar in ranges without their changes. */
const knownReviewers = ref<Record<string, Labrinth.Users.v3.User>>({})
watch(
	() => data.value?.users,
	(users) => {
		if (users) knownReviewers.value = { ...knownReviewers.value, ...users }
	},
	{ immediate: true },
)
/** The range's reviewers plus any picked ones, sorted by username. */
const reviewerOptions = computed(() =>
	[...new Set([...Object.keys(data.value?.users ?? {}), ...filters.value.reviewers])]
		.map((id) => ({
			value: id,
			label: knownReviewers.value[id]?.username ?? id,
			searchTerms: [id],
		}))
		.sort((a, b) => a.label.localeCompare(b.label, 'en', { numeric: true, sensitivity: 'base' })),
)

function reviewerOwner(userId: string | null): ModerationOwner | undefined {
	const user = userId ? data.value?.users?.[userId] : undefined
	return user && { kind: 'user', id: user.id, name: user.username, icon_url: user.avatar_url }
}
const totalProjects = computed(() => data.value?.total ?? 0)

/** Fetches every matching ID, refetching the table when its total has gone stale. */
async function fetchMatchingIds() {
	const { ids, total } = await client.labrinth.moderation_internal.queryRecentlyChangedIds({
		...selection.value,
		limit: 0,
	})
	if (total !== totalProjects.value) void refetch()
	return ids
}
const totalPages = computed(() => Math.ceil(totalProjects.value / itemsPerPage))
const pageRange = computed(() => {
	const first = formatNumber.format(pageOffset.value + 1)
	const last = formatNumber.format(pageOffset.value + projects.value.length)
	return `Showing ${first}–${last} of ${formatNumber.format(totalProjects.value)}`
})
const columns: TableColumn[] = [
	{ key: 'name', label: 'Project' },
	{ key: 'change', label: 'Outcome', width: '9rem', headerClass: 'pl-4', cellClass: 'pl-4' },
	{ key: 'source', label: 'Review type', width: '8.5rem', headerClass: 'pl-4', cellClass: 'pl-4' },
	{
		key: 'changed_by',
		label: 'Reviewer',
		width: '11rem',
		headerClass: 'pl-4',
		cellClass: 'min-w-0 pl-4',
	},
	{
		key: 'changed_at',
		label: 'Reviewed',
		width: '7rem',
		headerClass: 'pl-4',
		cellClass: 'whitespace-nowrap pl-4',
	},
	{ key: 'actions', align: 'right', width: '13rem', cellClass: 'pl-4' },
]
const tableRows = computed(() => (loadError.value ? [] : projects.value))

useFetchingLoadingBar(isFetching)

watch([totalPages, isFetching], ([pages, loading]) => {
	if (!loading && currentPage.value > Math.max(1, pages)) currentPage.value = Math.max(1, pages)
})
</script>
