<template>
	<slot
		:approved-count="tabCounts.approvable"
		:withheld-count="withheldCount"
		:flagged-count="tabCounts.flagged"
		:tuning-run="tuningRun"
		:preview-outcomes="tuning.outcomes.value"
		:preview-results="tuning.preview.value"
	/>
	<TuningPanel v-if="tuningRun && rawResults" :tuning="tuning" />
	<section class="flex min-w-0 flex-col gap-3" aria-label="Project results">
		<Tabs
			:tabs="resultTabs"
			:value="category"
			color="gray"
			wrap
			aria-label="Project results filter"
			class="bg-surface-2 [&_[role=tab][aria-selected=true]]:border-brand [&_[role=tab][aria-selected=true]]:bg-brand-highlight [&_[role=tab][aria-selected=true]]:text-brand"
			@update:value="showCategory"
		/>

		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				input-class="[&::-webkit-search-cancel-button]:hidden"
				:aria-label="local ? 'Search run results' : 'Search projects on this page'"
				:placeholder="local ? 'Search run results…' : 'Search this page…'"
				wrapper-class="min-w-0 w-full max-w-sm"
				clearable
			/>
			<Combobox
				v-model="sort"
				:options="availableSortOptions"
				class="!w-full sm:!w-52"
				aria-label="Sort projects"
			/>
			<Button
				v-if="!filterData"
				:disabled="loadFilterOptions && filterResults.isFetching.value"
				@click="loadResultFilters"
			>
				{{
					loadFilterOptions && filterResults.isFetching.value
						? `Loading filters (${filterProgress ?? 0}%)`
						: 'Load filters'
				}}
			</Button>
			<DropdownFilterBar
				v-else
				v-model="selectedFilters"
				:categories="filterCategories"
				:show-label="false"
				add-label="Filters"
			>
				<template #search-actions="{ category, selectedValues }">
					<div
						v-if="category.key === 'rule' || category.key === 'flagKey'"
						class="mr-2 flex shrink-0 items-center"
					>
						<SegmentedControl
							v-model="matchMode[category.key]"
							:items="matchModes"
							:disabled="selectedValues.length < 2"
							:aria-label="`${category.label} match mode`"
						/>
					</div>
				</template>
			</DropdownFilterBar>
		</div>

		<div class="flex flex-wrap items-center gap-x-2 gap-y-1">
			<p role="status" class="m-0 text-sm font-medium text-secondary">{{ resultCountLabel }}</p>
			<Button type="quiet" size="sm" :disabled="!canCopyProjectIds" @click="copyProjectIds">
				<CopyIcon aria-hidden="true" />
				{{ copyingProjectIds ? 'Copying…' : searchTerm ? 'Copy matching IDs' : 'Copy IDs' }}
			</Button>
		</div>

		<div
			class="grid max-h-[70vh] min-w-0 gap-4 overflow-y-auto lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)] lg:grid-rows-[minmax(0,1fr)] lg:overflow-visible"
		>
			<ProjectList
				:rows="projectRows"
				:selected-id="selectedRow?.project.id"
				:empty-message="emptyMessage"
				:offset="pageOffset"
				:page-size="PAGE_SIZE"
				:category-total="categoryTotal"
				:searching="Boolean(pageSearchTerm)"
				@select="selectProject"
				@change-page="changePage"
			>
				<p v-if="isPending" role="status" class="m-0 flex items-center gap-2">
					<LoaderCircleIcon class="size-4 animate-spin" /> Loading project results…
				</p>
				<div v-if="isError" role="alert" class="universal-card flex flex-col items-start gap-3">
					<Button :disabled="isFetching" @click="refetch()">Try again</Button>
				</div>
				<p
					v-if="projectTypeFilterActive && loadingProjectTypes"
					role="status"
					class="m-0 flex items-center gap-2"
				>
					<LoaderCircleIcon class="size-4 animate-spin" /> Loading project types…
				</p>
				<div
					v-if="projectTypeFilterActive && projectTypeError"
					role="alert"
					class="universal-card flex flex-col items-start gap-3"
				>
					<Button @click="refetchProjectTypes()">Try again</Button>
				</div>
			</ProjectList>

			<section
				:key="selectedRow?.project.id"
				class="min-w-0 lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain"
				aria-label="Selected project details"
				tabindex="0"
			>
				<div class="flex min-w-0 flex-col gap-2">
					<SelectedProjectHeader
						v-if="selectedRow"
						:result="selectedRow"
						:position="selectedPosition"
						:can-go-previous="canGoPrevious"
						:can-go-next="canGoNext"
						@previous="stepProject(-1)"
						@next="stepProject(1)"
					/>
					<slot name="review" :project-id="selectedRow?.project.id" />
					<ProjectDetail
						:read-only="imported"
						:result="selectedRow"
						:tuning-outcome="selectedRow && tuningOutcomes.get(selectedRow.project.id)"
						:original-outcome="
							selectedRow && tuning.originalOutcomes.value.get(selectedRow.project.id)
						"
					/>
				</div>
			</section>
		</div>
	</section>
</template>

<script setup lang="ts">
import type {
	Labrinth,
	ListProjectFlagRunResultsParams,
	ProjectFlagRun,
	ProjectFlagRunResult,
	ProjectFlagRunResults,
	ProjectFlagRunResultSort,
} from '@modrinth/api-client'
import { CopyIcon, LoaderCircleIcon, SearchIcon } from '@modrinth/assets'
import {
	Button,
	Combobox,
	type ComboboxOption,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	PROJECT_TYPE_ICONS,
	SegmentedControl,
	Tabs,
	type TabsValue,
} from '@modrinth/ui'
import { formatProjectType } from '@modrinth/utils'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { useEventListener, useMounted } from '@vueuse/core'
import Fuse from 'fuse.js'

import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import {
	freshAllRunResults,
	projectFlagRunResultPageOffsetOptions,
	projectFlagRunResultsOptions,
	projectFlagRunResultsPageOptions,
	projectFlagRunResultsProgressOptions,
	projectFlagRunTuningOptions,
} from '~/composables/queries/project-flag-run'

import { compareProjectIds } from '../test-projects'
import TuningPanel from '../tuning/panel.vue'
import { wouldFlag } from '../tuning/resolve-checks'
import { isTuningRun } from '../tuning/run-preview'
import { useRunTuning } from '../tuning/use-run-tuning'
import ProjectDetail from './project-detail.vue'
import ProjectList from './project-list.vue'
import SelectedProjectHeader from './selected-project-header.vue'
import { useResultProjectOwners, useResultProjects } from './use-result-projects'

const PAGE_SIZE = 25
const projectSearchOptions = {
	keys: ['project.title', 'project.slug', 'project.id'],
	threshold: 0.3,
	ignoreLocation: true,
	shouldSort: false,
}
const sortOptions: ComboboxOption<ProjectFlagRunResultSort>[] = [
	{ value: 'project_id', label: 'Default order' },
	{ value: 'project_name', label: 'Project name (A–Z)' },
	{ value: 'flag_count', label: 'Most flags' },
	{ value: 'submitted', label: 'Recently submitted' },
	{ value: 'created', label: 'Recently created' },
	{ value: 'updated', label: 'Recently updated' },
]
const filters = [
	{ label: 'All results', category: 'all' },
	{ label: 'Flagged', category: 'flagged' },
	{ label: 'Approvable', category: 'approvable' },
	{ label: 'Scan errors', category: 'errors' },
] as const
const tuningFilters = [
	{ label: 'No flags', category: 'no_flags' },
	{ label: 'Outcome changed', category: 'changed' },
] as const
type Category = (typeof filters)[number]['category'] | (typeof tuningFilters)[number]['category']

const props = defineProps<{
	run: Pick<ProjectFlagRun, 'id' | 'status'> & Partial<ProjectFlagRun>
	category: Category
	projectId?: string
	imported?: boolean
	/** Limits the results to these projects. */
	projectIds?: ReadonlySet<string>
	local?: {
		results: ProjectFlagRunResult[]
		projects: Labrinth.Projects.v3.Project[]
	}
}>()
const emit = defineEmits<{ changeCategory: [category: Category]; selectProject: [id: string] }>()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()

const search = ref('')
const searchTerm = computed(() => search.value.trim())
const localSearchTerm = computed(() => (props.local ? searchTerm.value : ''))
const pageSearchTerm = computed(() => (props.local ? '' : searchTerm.value))
const loadFilterOptions = ref(false)
const pageOffset = ref(0)
const sort = ref<ProjectFlagRunResultSort>('project_id')
const projectToLocate = ref(props.projectId)
const selectedFilters = ref<Record<string, string[]>>({})
const selectedRules = computed(() => selectedFilters.value.rule ?? [])
const selectedFlagKeys = computed(() => selectedFilters.value.flagKey ?? [])
type MatchMode = 'Match any' | 'Match all'
const matchModes: MatchMode[] = ['Match any', 'Match all']
const matchMode = ref<Record<'rule' | 'flagKey', MatchMode>>({
	rule: 'Match any',
	flagKey: 'Match any',
})
const selectedProjectTypes = computed(() => selectedFilters.value.projectType ?? [])
const projectTypeFilterActive = computed(() => selectedProjectTypes.value.length > 0)
const hasFilters = computed(
	() =>
		!!props.projectIds ||
		selectedRules.value.length > 0 ||
		selectedFlagKeys.value.length > 0 ||
		projectTypeFilterActive.value,
)
const ordinaryCategory = computed(() =>
	props.category === 'all' || props.category === 'changed' ? undefined : props.category,
)
const serverFilters = computed(
	() =>
		({
			sort: sort.value === 'project_id' ? undefined : sort.value,
			status: ordinaryCategory.value,
			flag_key:
				selectedFlagKeys.value.length === 1 || matchMode.value.flagKey === 'Match all'
					? selectedFlagKeys.value[0]
					: undefined,
		}) satisfies ListProjectFlagRunResultsParams,
)
watch(
	[() => props.category, sort, selectedFilters, matchMode, localSearchTerm],
	() => {
		pageOffset.value = 0
	},
	{ deep: true, flush: 'sync' },
)
const { data: allResultsPage } = useQuery(
	computed(() => ({
		...projectFlagRunResultsPageOptions(client, props.run, PAGE_SIZE, 0),
		enabled: !props.local,
	})),
)
const firstPageIsTuning = computed(() => isTuningRun(allResultsPage.value?.results ?? []))
const shouldDetectTuning = computed(
	() =>
		!props.local &&
		typeof props.run.status === 'string' &&
		!firstPageIsTuning.value &&
		!!allResultsPage.value &&
		allResultsPage.value.total > allResultsPage.value.results.length &&
		allResultsPage.value.total_flagged !== 0,
)
const tuningDetection = useQuery(
	computed(() => ({
		...projectFlagRunTuningOptions(client, props.run),
		enabled: shouldDetectTuning.value,
	})),
)
const tuningRun = computed(() =>
	props.local
		? isTuningRun(props.local.results)
		: firstPageIsTuning.value || tuningDetection.data.value === true,
)
const allResults = useQuery(
	computed(() => ({
		...projectFlagRunResultsOptions(client, props.run),
		enabled: !props.local,
	})),
)
const rawResults = computed(() => props.local?.results ?? allResults.data.value?.results)
const tuning = useRunTuning(() => props.run.id, rawResults, tuningRun, !props.imported)
const mounted = useMounted()
const tuningPreview = tuning.preview
const tuningOutcomes = tuning.outcomes
const localResults = computed(() => (tuningRun.value ? tuningPreview.value : props.local?.results))
const clientSideResults = computed(() => !!props.local || tuningRun.value)
const availableSortOptions = computed(() =>
	tuningRun.value
		? sortOptions.filter(
				({ value }) => value === 'project_id' || value === 'project_name' || value === 'flag_count',
			)
		: sortOptions,
)

const needsAllResults = computed(
	() =>
		clientSideResults.value ||
		!!props.projectIds ||
		selectedRules.value.length > 0 ||
		selectedFlagKeys.value.length > 1 ||
		projectTypeFilterActive.value,
)
const locatingProjectInPages = computed(() => !!projectToLocate.value && !needsAllResults.value)
const projectLocation = useQuery(
	computed(() => ({
		...projectFlagRunResultPageOffsetOptions(
			client,
			props.run,
			projectToLocate.value,
			PAGE_SIZE,
			serverFilters.value,
		),
		enabled: locatingProjectInPages.value,
	})),
)
const fullResults = useQuery(
	computed(() => ({
		...projectFlagRunResultsOptions(client, props.run, serverFilters.value),
		enabled: !clientSideResults.value && needsAllResults.value,
	})),
)
const categoryFilters = computed(() => ({
	status: ordinaryCategory.value,
}))
watch(
	() => props.category,
	() => {
		loadFilterOptions.value = false
	},
	{ flush: 'sync' },
)
const { data: filterProgress } = useQuery(
	computed(() => projectFlagRunResultsProgressOptions(props.run, categoryFilters.value)),
)
const filterResults = useQuery(
	computed(() => ({
		...projectFlagRunResultsOptions(client, props.run, categoryFilters.value),
		enabled: () =>
			!clientSideResults.value &&
			(loadFilterOptions.value ||
				(props.category !== 'all' && !!freshAllRunResults(queryClient, props.run))),
		refetchInterval: false,
		refetchOnWindowFocus: false,
	})),
)
const pagedResults = useQuery(
	computed(() => ({
		...projectFlagRunResultsPageOptions(
			client,
			props.run,
			PAGE_SIZE,
			pageOffset.value,
			serverFilters.value,
		),
		enabled: !needsAllResults.value && !locatingProjectInPages.value,
	})),
)
function belongsToCategory(row: ProjectFlagRunResult, category: Category) {
	switch (category) {
		case 'flagged':
			return row.num_flags > 0
		case 'approvable':
			return row.proposed_review_outcome === 'approved'
		case 'errors':
			return row.error !== null
		case 'no_flags':
			return row.error === null && row.num_flags === 0
		case 'changed':
			return (
				tuningOutcomes.value.get(row.project.id) !==
				tuning.originalOutcomes.value.get(row.project.id)
			)
		case 'all':
			return true
	}
}

watch(tuningRun, (tuning) => {
	if (tuning && !availableSortOptions.value.some(({ value }) => value === sort.value)) {
		sort.value = 'project_id'
	}
})

const localProjectsById = computed(
	() => new Map(props.local?.projects.map((project) => [project.id, project])),
)
const localCategoryRows = computed(() =>
	localResults.value?.filter((row) => belongsToCategory(row, props.category)),
)
const localSortedRows = computed(() => {
	const rows = localCategoryRows.value
	if (!props.local && sort.value === 'project_id') return rows
	return rows?.slice().sort((a, b) => {
		const projectA = localProjectsById.value.get(a.project.id)
		const projectB = localProjectsById.value.get(b.project.id)
		let difference = 0
		switch (sort.value) {
			case 'project_name':
				difference = a.project.title.localeCompare(b.project.title, 'en')
				break
			case 'flag_count':
				difference = b.num_flags - a.num_flags
				break
			case 'submitted':
			case 'created':
			case 'updated': {
				const field = { submitted: 'queued', created: 'published', updated: 'updated' } as const
				const dateField = field[sort.value]
				const timeA = projectA?.[dateField]
				const timeB = projectB?.[dateField]
				difference = (timeB ? Date.parse(timeB) : 0) - (timeA ? Date.parse(timeA) : 0)
				break
			}
		}
		return difference || compareProjectIds(a.project.id, b.project.id)
	})
})
const data = computed(() =>
	clientSideResults.value ? localSortedRows.value : fullResults.data.value?.results,
)
const resultPage = pagedResults.data
const filterData = computed(() =>
	clientSideResults.value ? localCategoryRows.value : filterResults.data.value?.results,
)
const activeResults = computed(() =>
	tuningRun.value ? allResults : needsAllResults.value ? fullResults : pagedResults,
)
const activeQuery = computed(() =>
	locatingProjectInPages.value ? projectLocation : activeResults.value,
)
const isPending = computed(() => !props.local && activeQuery.value.isPending.value)
const isError = computed(() => !props.local && activeQuery.value.isError.value)
const error = computed(() => (props.local ? null : activeQuery.value.error.value))
const isFetching = computed(() => !props.local && activeQuery.value.isFetching.value)
const refetch = () => activeQuery.value.refetch()

function loadResultFilters() {
	if (loadFilterOptions.value) void filterResults.refetch()
	else loadFilterOptions.value = true
}

function useCategoryCount(
	category: 'flagged' | 'approvable' | 'errors',
	summaryCount: () => number | null | undefined,
) {
	const { data: count } = useQuery(
		computed(() => ({
			...projectFlagRunResultsPageOptions(client, props.run, 1, 0, { status: category }),
			enabled: !clientSideResults.value && !!allResultsPage.value && summaryCount() == null,
			select: (page: ProjectFlagRunResults) => page.total,
		})),
	)
	return computed(() =>
		clientSideResults.value
			? localResults.value?.filter((row) => belongsToCategory(row, category)).length
			: (summaryCount() ?? count.value),
	)
}
const withheldCount = computed(() => {
	const fetched = allResults.data.value
	const rows =
		localResults.value ??
		(fetched && fetched.results.length === fetched.total ? fetched.results : undefined)
	return rows?.filter((row) => row.proposed_review_outcome === 'withheld').length
})
const flaggedCount = useCategoryCount('flagged', () => allResultsPage.value?.total_flagged)
const approvableCount = useCategoryCount(
	'approvable',
	() => allResultsPage.value?.total_by_outcome?.approved,
)
const errorCount = useCategoryCount(
	'errors',
	() => allResultsPage.value?.total_errors ?? props.run.num_errors,
)
const tabCounts = computed(() => ({
	all:
		localResults.value?.length ??
		allResultsPage.value?.total ??
		Math.max(0, (props.run.num_scanned ?? 0) - (props.run.num_skipped ?? 0)),
	flagged: flaggedCount.value,
	approvable: approvableCount.value,
	errors: errorCount.value,
	no_flags: localResults.value?.filter((row) => belongsToCategory(row, 'no_flags')).length,
	changed: tuning.changedCount.value
		? localResults.value?.filter((row) => belongsToCategory(row, 'changed')).length
		: undefined,
}))
const availableFilters = computed(() =>
	tuningRun.value
		? [
				...filters,
				...tuningFilters.filter(
					({ category }) => category !== 'changed' || tuning.changedCount.value > 0,
				),
			]
		: filters,
)
watch(
	() =>
		mounted.value &&
		props.category === 'changed' &&
		(tuningRun.value || props.local
			? rawResults.value !== undefined
			: typeof props.run.status === 'string' &&
				!!allResultsPage.value &&
				(!shouldDetectTuning.value || !tuningDetection.isPending.value)) &&
		!availableFilters.value.some(({ category }) => category === 'changed'),
	(unavailable) => {
		if (unavailable) showCategory('all')
	},
)
const resultTabs = computed(() =>
	availableFilters.value.map(({ category, label }) => {
		const count = tabCounts.value[category]
		return {
			value: category,
			label: count === undefined ? label : `${label} (${count.toLocaleString('en-US')})`,
		}
	}),
)
const ruleOptions = computed(() => {
	const rules = new Map<string, { name: string; count: number }>()
	for (const row of filterData.value ?? []) {
		for (const [id, rule] of Object.entries(row.rules)) {
			const entry = rules.get(id) ?? { name: rule.name ?? `Deleted rule (${id})`, count: 0 }
			if (rule.flags.some(wouldFlag)) entry.count++
			rules.set(id, entry)
		}
	}
	return [...rules]
		.sort(([, a], [, b]) => a.name.localeCompare(b.name, 'en'))
		.map(([value, { name, count }]) => ({
			value,
			label: `${name} (${count.toLocaleString('en-US')})`,
		}))
})
const flagKeyOptions = computed(() => {
	const counts = new Map<string, number>()
	for (const row of filterData.value ?? []) {
		for (const key of new Set(row.effective_flags.map((flag) => flag.key))) {
			counts.set(key, (counts.get(key) ?? 0) + 1)
		}
	}
	return [...counts]
		.sort(([a], [b]) => a.localeCompare(b, 'en'))
		.map(([value, count]) => ({ value, label: `${value} (${count.toLocaleString('en-US')})` }))
})
const projectTypeOptions = computed(() => {
	const projects = props.local
		? flagFilteredRows.value.flatMap((row) => {
				const project = localProjectsById.value.get(row.project.id)
				return project ? [project] : []
			})
		: tuningRun.value && filterProjects.value
			? flagFilteredRows.value.flatMap((row) => {
					const project = filterProjectsById.value.get(row.project.id)
					return project ? [project] : []
				})
			: filterProjects.value
	const counts = new Map<string, number>()
	for (const project of projects ?? []) {
		for (const type of new Set(project.project_types)) {
			counts.set(type, (counts.get(type) ?? 0) + 1)
		}
	}
	const countsAvailable = projects !== undefined
	return Object.keys(PROJECT_TYPE_ICONS)
		.filter((type) => type !== 'project')
		.map((value) => {
			const name = formatProjectType(value)
			return {
				value,
				label: countsAvailable
					? `${name} (${(counts.get(value) ?? 0).toLocaleString('en-US')})`
					: name,
			}
		})
})
const filterCategories = computed(() =>
	(
		[
			{
				key: 'rule',
				label: 'Rules',
				options: ruleOptions.value,
				searchable: true,
				searchPlaceholder: 'Search rules…',
				submenuClass: 'w-[500px]',
			},
			{
				key: 'flagKey',
				label: 'Flag keys',
				options: flagKeyOptions.value,
				searchable: true,
				searchPlaceholder: 'Search flag keys…',
				submenuClass: 'w-[500px]',
			},
			{
				key: 'projectType',
				label: 'Project types',
				options: projectTypeOptions.value,
				submenuClass: 'w-[500px]',
			},
		] satisfies DropdownFilterBarCategory[]
	).filter((category) => category.options.length > 0),
)
function matchesSelection(values: string[], mode: MatchMode, matches: (value: string) => boolean) {
	return (
		values.length === 0 || (mode === 'Match all' ? values.every(matches) : values.some(matches))
	)
}

const flagFilteredRows = computed(() => {
	const results = data.value ?? []
	const rules = selectedRules.value
	const keys = selectedFlagKeys.value
	if (rules.length === 0 && keys.length === 0) return results
	const { rule: ruleMode, flagKey: flagKeyMode } = matchMode.value
	return results.filter(
		(row) =>
			matchesSelection(rules, ruleMode, (id) => row.rules[id]?.flags.some(wouldFlag) ?? false) &&
			matchesSelection(keys, flagKeyMode, (key) =>
				row.effective_flags.some((flag) => flag.key === key),
			),
	)
})
const {
	filterProjects,
	filterProjectsById,
	loadingProjectTypes,
	projectTypeError,
	refetchProjectTypes,
} = useResultProjects(
	() =>
		(tuningRun.value ? (rawResults.value ?? []) : flagFilteredRows.value).map(
			(row) => row.project.id,
		),
	() => !props.local && projectTypeFilterActive.value,
)
const projectDetailsById = computed(() =>
	props.local ? localProjectsById.value : filterProjectsById.value,
)
const categoryRows = computed(() => {
	const ids = props.projectIds
	const rows = ids
		? flagFilteredRows.value.filter((row) => ids.has(row.project.id))
		: flagFilteredRows.value
	if (!projectTypeFilterActive.value) return rows
	return rows.filter((row) =>
		projectDetailsById.value
			.get(row.project.id)
			?.project_types.some((type) => selectedProjectTypes.value.includes(type)),
	)
})
const categorySearch = computed(() => new Fuse(categoryRows.value, projectSearchOptions))
const matchingCategoryRows = computed(() =>
	localSearchTerm.value
		? categorySearch.value.search(localSearchTerm.value).map(({ item }) => item)
		: categoryRows.value,
)
const categoryTotal = computed(() =>
	needsAllResults.value ? matchingCategoryRows.value.length : (resultPage.value?.total ?? 0),
)
const copyingProjectIds = ref(false)
const resultsReady = computed(
	() =>
		!locatingProjectInPages.value &&
		!isPending.value &&
		!isError.value &&
		!(projectTypeFilterActive.value && (loadingProjectTypes.value || projectTypeError.value)),
)
const resultCountLabel = computed(() => {
	if (!resultsReady.value) return ''
	if (searchTerm.value) {
		const count = localSearchTerm.value ? categoryTotal.value : rows.value.length
		const scope = pageSearchTerm.value ? ' on this page' : ''
		return `${count.toLocaleString('en-US')} ${count === 1 ? 'match' : 'matches'}${scope}`
	}
	const count = categoryTotal.value
	const noun = count === 1 ? 'project' : 'projects'
	const matching = hasFilters.value ? ' matching' : ''
	return `${count.toLocaleString('en-US')}${matching} ${noun}`
})
const canCopyProjectIds = computed(
	() => resultsReady.value && rows.value.length > 0 && !copyingProjectIds.value,
)

function formatProjectIdCount(count: number) {
	return `${count.toLocaleString('en-US')} project ${count === 1 ? 'ID' : 'IDs'}`
}

async function copyProjectIds(event: MouseEvent) {
	if (!canCopyProjectIds.value) return
	const view = (event.currentTarget as HTMLElement | null)?.ownerDocument.defaultView
	const clipboard = view?.navigator.clipboard
	copyingProjectIds.value = true
	try {
		if (!view || !clipboard) throw new Error('Clipboard unavailable')
		let count: number
		if (searchTerm.value || needsAllResults.value || rows.value.length === categoryTotal.value) {
			const ids = (
				needsAllResults.value && !pageSearchTerm.value ? matchingCategoryRows.value : rows.value
			).map((row) => row.project.id)
			await clipboard.writeText(ids.join(', '))
			count = ids.length
		} else {
			const ids = queryClient
				.fetchQuery(projectFlagRunResultsOptions(client, props.run, serverFilters.value))
				.then(({ results }) => results.map((result) => result.project.id))
			if (view.ClipboardItem && clipboard.write) {
				const text = ids.then((values) => new Blob([values.join(', ')], { type: 'text/plain' }))
				await Promise.all([text, clipboard.write([new view.ClipboardItem({ 'text/plain': text })])])
			} else {
				await clipboard.writeText((await ids).join(', '))
			}
			count = (await ids).length
		}
		addNotification({ title: `Copied ${formatProjectIdCount(count)}`, type: 'success' })
	} catch {
		addNotification({ title: 'Could not copy project IDs', type: 'error' })
	} finally {
		copyingProjectIds.value = false
	}
}

watch(
	projectLocation.data,
	(location) => {
		if (!location || !locatingProjectInPages.value || location.projectId !== projectToLocate.value)
			return
		pageOffset.value = location.offset
		projectToLocate.value = undefined
	},
	{ immediate: true },
)
watch(
	[
		matchingCategoryRows,
		data,
		loadingProjectTypes,
		projectTypeError,
		needsAllResults,
		projectToLocate,
	],
	([rows, results, loadingTypes, typeError, local, projectId]) => {
		if (!local || !projectId || !results || loadingTypes || typeError) return
		const index = rows.findIndex((row) => row.project.id === projectId)
		pageOffset.value = Math.floor(Math.max(0, index) / PAGE_SIZE) * PAGE_SIZE
		projectToLocate.value = undefined
	},
	{ immediate: true },
)
watch(categoryTotal, (total) => {
	if (!props.local && !activeResults.value.data.value) return
	const lastPageOffset = Math.max(0, Math.ceil(total / PAGE_SIZE) - 1) * PAGE_SIZE
	pageOffset.value = Math.min(pageOffset.value, lastPageOffset)
})
const pageRows = computed(() => {
	if (locatingProjectInPages.value) return []
	if (needsAllResults.value) {
		return matchingCategoryRows.value.slice(pageOffset.value, pageOffset.value + PAGE_SIZE)
	}
	return resultPage.value?.results ?? []
})
const pageSearch = computed(() => new Fuse(pageRows.value, projectSearchOptions))
const rows = computed(() =>
	pageSearchTerm.value
		? pageSearch.value.search(pageSearchTerm.value).map(({ item }) => item)
		: pageRows.value,
)
watch(
	() => props.projectId,
	(projectId) => {
		projectToLocate.value =
			projectId && !pageRows.value.some((row) => row.project.id === projectId)
				? projectId
				: undefined
	},
)
const selectedRow = computed(
	() => rows.value.find((row) => row.project.id === props.projectId) ?? rows.value[0],
)

const { projectsById, ownersByProject } = useResultProjectOwners(
	() => (tuningRun.value ? [] : pageRows.value.map((row) => row.project.id)),
	() => !!props.local || (projectTypeFilterActive.value && filterProjects.value !== undefined),
	(id) => projectDetailsById.value.get(id),
)

function showCategory(value: TabsValue) {
	const nextTab = availableFilters.value.find((filter) => filter.category === value)
	if (!nextTab || nextTab.category === props.category) return
	selectedFilters.value.rule = []
	selectedFilters.value.flagKey = []
	emit('changeCategory', nextTab.category)
}

function selectProject(projectId: string) {
	emit('selectProject', projectId)
}

function changePage(page: number) {
	pendingPageSelection.value = undefined
	pageOffset.value = (page - 1) * PAGE_SIZE
}

const selectedIndex = computed(() =>
	selectedRow.value ? rows.value.indexOf(selectedRow.value) : -1,
)
const hasPreviousPage = computed(() => !pageSearchTerm.value && pageOffset.value > 0)
const hasNextPage = computed(
	() => !pageSearchTerm.value && pageOffset.value + PAGE_SIZE < categoryTotal.value,
)
const canGoPrevious = computed(
	() => selectedIndex.value > 0 || (selectedIndex.value === 0 && hasPreviousPage.value),
)
const canGoNext = computed(
	() =>
		selectedIndex.value >= 0 && (selectedIndex.value < rows.value.length - 1 || hasNextPage.value),
)
const selectedPosition = computed(() =>
	pageSearchTerm.value || selectedIndex.value < 0
		? undefined
		: { index: pageOffset.value + selectedIndex.value + 1, total: categoryTotal.value },
)
/** Which end of the next page to select once it loads, after stepping past the current page. */
const pendingPageSelection = ref<'first' | 'last'>()

function stepProject(step: 1 | -1) {
	if (step === 1 ? !canGoNext.value : !canGoPrevious.value) return
	const target = rows.value[selectedIndex.value + step]
	if (target) {
		selectProject(target.project.id)
		return
	}
	pendingPageSelection.value = step === 1 ? 'first' : 'last'
	pageOffset.value += step * PAGE_SIZE
}

watch(pageRows, (pageRows) => {
	const edge = pendingPageSelection.value
	if (!edge || pageRows.length === 0) return
	pendingPageSelection.value = undefined
	selectProject(pageRows[edge === 'first' ? 0 : pageRows.length - 1].project.id)
})

useEventListener('keydown', (event) => {
	if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
		return
	const step = event.key === 'j' ? 1 : event.key === 'k' ? -1 : undefined
	if (!step) return
	const target = event.target
	if (
		target instanceof HTMLElement &&
		(target.isContentEditable ||
			target.closest('input, textarea, select, [role="textbox"], [role="dialog"]'))
	)
		return
	event.preventDefault()
	stepProject(step)
})

const projectRows = computed(() =>
	rows.value.map((row) => ({
		...row,
		flagCount: row.num_flags,
		details: projectsById.value.get(row.project.id),
		owner: ownersByProject.value.get(row.project.id),
	})),
)
const emptyMessage = computed(() => {
	if (
		locatingProjectInPages.value ||
		(needsAllResults.value ? !data.value : !resultPage.value) ||
		(projectTypeFilterActive.value && loadingProjectTypes.value) ||
		(projectTypeFilterActive.value && projectTypeError.value)
	)
		return
	if (localSearchTerm.value) return 'No projects match your search.'
	if (pageSearchTerm.value) return 'No projects on this page match your search.'
	if (hasFilters.value) return 'No projects match your filters.'
	if (props.category === 'all') return 'No project results yet.'
	return typeof props.run.status === 'string'
		? 'No projects in this group.'
		: 'No projects in this group yet. Results refresh automatically.'
})
useFlagErrorNotification(error, 'Could not load project results')
useFlagErrorNotification(tuningDetection.error, 'Could not check whether this is a tuning run')
useFlagErrorNotification(
	() => (loadFilterOptions.value && !filterData.value ? filterResults.error.value : null),
	'Could not load rule and flag filters',
)
useFlagErrorNotification(projectTypeError, 'Could not load project types')
</script>
