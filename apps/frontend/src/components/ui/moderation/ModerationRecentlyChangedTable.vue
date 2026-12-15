<template>
	<div class="flex flex-col gap-2.5">
		<div class="flex flex-wrap items-center gap-2">
			<div role="group" aria-label="Sort order">
				<Combobox v-model="order" :options="orderOptions" listbox>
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
				<div class="flex items-center gap-2">
					<span class="text-secondary">{{ outcomeLabels[row.from] }}</span>
					<ChevronRightIcon class="size-4 shrink-0 text-secondary" aria-label="to" />
					<Badge :type="row.to" />
				</div>
			</template>
			<template #cell-source="{ row }">
				{{ row.source === 'auto' ? 'Automatic' : 'Manual' }}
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
				</div>
			</template>
			<template #empty-state>
				<div class="flex h-48 items-center justify-center gap-2 text-secondary">
					<div v-if="loadError" class="flex flex-col items-center gap-2">
						<p class="m-0">Couldn’t load projects.</p>
						<Button @click="refetch()">Retry</Button>
					</div>
					<template v-else-if="!isPending"
						>No projects changed outcome with these filters.</template
					>
				</div>
			</template>
		</Table>

		<div
			v-if="totalPages > 1 && !loadError"
			class="flex flex-wrap items-center justify-between gap-2"
		>
			<p class="m-0 text-sm text-secondary">{{ pageRange }}</p>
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
import { ArrowUpDownIcon, LoaderCircleIcon, ChevronRightIcon } from '@modrinth/assets'
import {
	Badge,
	Button,
	Combobox,
	CopyCode,
	CopyLinkButton,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	injectModrinthClient,
	Pagination,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import dayjs from 'dayjs'
import relativeTime from 'dayjs/plugin/relativeTime'
import { computed, ref, watch } from 'vue'

import ModerationQueueProjectCell from './ModerationQueueProjectCell.vue'

import { useFetchingLoadingBar } from '~/composables/fetching-loading-bar'

import {
	defaultRecentlyChangedFilters,
	type RecentlyChangedFilters,
	recentlyChangedWithinDays,
} from '~/helpers/moderation-queue'

type ReviewOutcome = Labrinth.Moderation.Internal.ReviewOutcome
type QueueOrder = Labrinth.Moderation.Internal.QueueOrder

dayjs.extend(relativeTime)
const formatRelativeTime = (date: string) => dayjs(date).locale('en').fromNow()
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
const changedWithinLabels: Record<RecentlyChangedFilters['changed_within'], string> = {
	1: 'Last 24 hours',
	3: 'Last 3 days',
	7: 'Last 7 days',
	30: 'Last 30 days',
}
const defaultFilters = defaultRecentlyChangedFilters()
const orderOptions: { value: QueueOrder; label: string }[] = [
	{ value: 'newest_first', label: 'Newest first' },
	{ value: 'oldest_first', label: 'Oldest first' },
]
const filterCategories: DropdownFilterBarCategory[] = [
	{
		key: 'outcome',
		label: 'Outcome',
		options: (['approved', 'rejected', 'withheld'] as const).map((value) => ({
			value,
			label: outcomeLabels[value],
		})),
	},
	{
		key: 'source',
		label: 'Review type',
		options: [
			{ value: 'auto', label: 'Automatic' },
			{ value: 'manual', label: 'Manual' },
		],
	},
	{
		key: 'changed_within',
		label: 'Changed within',
		options: recentlyChangedWithinDays.map((days) => ({
			value: String(days),
			label: changedWithinLabels[days],
		})),
	},
]

const filters = defineModel<RecentlyChangedFilters>('filters', { required: true })
const order = computed({
	get: () => filters.value.order,
	set: (order: QueueOrder) => {
		filters.value = { ...filters.value, order }
	},
})

const toolbarFilters = computed<Record<string, string[]>>({
	get: () => {
		const { outcome, source, changed_within } = filters.value
		return {
			outcome: outcome ? [outcome] : [],
			source: source ? [source] : [],
			changed_within:
				changed_within === defaultFilters.changed_within ? [] : [String(changed_within)],
		}
	},
	set: (values) => {
		const outcome = values.outcome?.at(-1)
		const source = values.source?.at(-1)
		const days = Number(values.changed_within?.at(-1))
		filters.value = {
			outcome: outcome && outcome in outcomeLabels ? (outcome as ReviewOutcome) : undefined,
			source: source === 'auto' || source === 'manual' ? source : undefined,
			changed_within:
				recentlyChangedWithinDays.find((option) => option === days) ??
				defaultFilters.changed_within,
			order: filters.value.order,
		}
	},
})

const itemsPerPage = 100
const currentPage = ref(1)
const pageOffset = computed(() => (currentPage.value - 1) * itemsPerPage)
const selection = computed<Labrinth.Moderation.Internal.RecentlyChangedRequest>(() => ({
	outcome: filters.value.outcome,
	source: filters.value.source,
	changed_since: dayjs()
		.subtract(filters.value.changed_within, 'day')
		.startOf('minute')
		.toISOString(),
	order: filters.value.order,
}))
watch(
	filters,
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
const projects = computed(() => data.value?.projects ?? [])
const totalProjects = computed(() => data.value?.total ?? 0)
const totalPages = computed(() => Math.ceil(totalProjects.value / itemsPerPage))
const pageRange = computed(() => {
	const first = formatNumber.format(pageOffset.value + 1)
	const last = formatNumber.format(pageOffset.value + projects.value.length)
	return `Showing ${first}–${last} of ${formatNumber.format(totalProjects.value)}`
})
const columns: TableColumn[] = [
	{ key: 'name', label: 'Project' },
	{ key: 'change', label: 'Outcome change', headerClass: 'pl-4', cellClass: 'pl-4' },
	{ key: 'source', label: 'Review type', headerClass: 'pl-4', cellClass: 'pl-4' },
	{ key: 'changed_at', label: 'Changed', headerClass: 'pl-4', cellClass: 'whitespace-nowrap pl-4' },
	{ key: 'actions', align: 'right', cellClass: 'pl-4' },
]
const tableRows = computed(() => (loadError.value ? [] : projects.value))

useFetchingLoadingBar(isFetching)

watch([totalPages, isFetching], ([pages, loading]) => {
	if (!loading && currentPage.value > Math.max(1, pages)) currentPage.value = Math.max(1, pages)
})
</script>
