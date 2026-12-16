<template>
	<div class="flex min-w-0 flex-col">
		<slot
			:approved-count="counts?.approved"
			:withheld-count="counts?.withheld"
			:flagged-count="counts?.flagged"
			:tuning-run="tuningRun"
			:outcomes="outcomes"
			:results="rows"
		/>
		<TuningPanel v-if="tuningRun" :tuning="tuning" />

		<p v-if="isPending" role="status" class="universal-card m-0 flex items-center gap-2">
			<LoaderCircleIcon class="size-4 animate-spin" aria-hidden="true" />
			Loading project results{{ progress ? ` (${progress}%)` : '' }}…
		</p>
		<div v-else-if="isError" role="alert" class="universal-card flex flex-col items-start gap-3">
			<p class="m-0">Could not load project results.</p>
			<Button :disabled="allResults.isFetching.value" @click="allResults.refetch()">
				Try again
			</Button>
		</div>
		<section v-else class="flex min-w-0 flex-col gap-3" aria-label="Run results">
			<Tabs
				:tabs="tabs"
				:value="activeTab"
				color="gray"
				wrap
				aria-label="Run results view"
				class="bg-surface-2 [&_[role=tab][aria-selected=true]]:border-brand [&_[role=tab][aria-selected=true]]:bg-brand-highlight [&_[role=tab][aria-selected=true]]:text-brand"
				@update:value="emit('changeTab', $event as RunResultsTab)"
			/>
			<KeepAlive>
				<ProjectTable
					v-if="activeTab === 'projects'"
					:key="panelKey"
					v-model:filters="filters"
					:rows="focusedRows"
					:page-size="200"
					:empty-message="emptyMessage"
				/>
				<RuleList
					v-else-if="activeTab === 'rules'"
					:key="panelKey"
					v-model:filters="filters"
					:rows="rows"
					:original-rows="originalRows"
				/>
				<FlagList
					v-else-if="activeTab === 'flags'"
					:key="panelKey"
					v-model:filters="filters"
					:rows="rows"
					:original-rows="originalRows"
				/>
				<RecordedIssues
					v-else-if="activeTab === 'issues'"
					:key="panelKey"
					v-model:filters="filters"
					:rows="rows"
				/>
				<ProjectTable
					v-else-if="activeTab === 'errors'"
					:key="panelKey"
					v-model:filters="filters"
					:rows="errorRows"
					show-error
					empty-message="No scan errors."
				/>
			</KeepAlive>
		</section>
	</div>
</template>

<script setup lang="ts">
import type {
	Labrinth,
	ProjectFlagRun,
	ProjectFlagRunResult,
	TechReviewFilter,
} from '@modrinth/api-client'
import { LoaderCircleIcon } from '@modrinth/assets'
import { Button, injectModrinthClient, Tabs, useLoadingBarToken } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import {
	projectFlagRunResultsOptions,
	projectFlagRunResultsProgressOptions,
} from '~/composables/queries/project-flag-run'

import { techReviewIssueIds } from '../issue-titles'
import { type ReviewLabel, withoutIssues } from '../local-run'
import RecordedIssues from '../recorded-issues.vue'
import TuningPanel from '../tuning/panel.vue'
import { projectOutcome } from '../tuning/resolve-checks'
import { isTuningRun } from '../tuning/run-preview'
import { useRunTuning } from '../tuning/use-run-tuning'
import { provideRunResults, type RunResultsTab } from './context'
import FlagList from './flag-list.vue'
import {
	filtersFromQuery,
	filtersToQuery,
	type ProjectFilters,
	sameFilters,
	withoutFilterQuery,
} from './project-filters'
import ProjectTable from './project-table.vue'
import RuleList from './rule-list.vue'

const props = defineProps<{
	resultFilters?: { tech_review?: TechReviewFilter }
	run: Pick<ProjectFlagRun, 'id' | 'status'> & Partial<ProjectFlagRun>
	tab: RunResultsTab
	imported?: boolean
	/** Limits the projects table to these projects. */
	projectIds?: ReadonlySet<string>
	local?: {
		results: ProjectFlagRunResult[]
		projects: Labrinth.Projects.v3.Project[]
	}
	/** Recorded moderator reviews, keyed by project ID. */
	labels?: ReadonlyMap<string, ReviewLabel>
}>()
const emit = defineEmits<{
	changeTab: [tab: RunResultsTab]
}>()
const client = injectModrinthClient()
const route = useRoute()
const router = useRouter()

const allResults = useQuery(
	computed(() => ({
		...projectFlagRunResultsOptions(client, props.run, props.resultFilters ?? {}),
		enabled: !props.local,
	})),
)
const { data: progress } = useQuery(
	computed(() => projectFlagRunResultsProgressOptions(props.run, props.resultFilters ?? {})),
)
const rawResults = computed(() => props.local?.results ?? allResults.data.value?.results)
const isPending = computed(() => !props.local && allResults.isPending.value)
const isError = computed(() => !props.local && allResults.isError.value)
useLoadingBarToken(isPending)

const tuningRun = computed(() => isTuningRun(rawResults.value ?? []))
const tuning = useRunTuning(() => props.run.id, rawResults, tuningRun, !props.imported)
const rows = computed(() => (tuningRun.value ? tuning.preview.value : rawResults.value) ?? [])
const originalRows = computed(() =>
	tuningRun.value ? (tuning.originalPreview.value ?? []) : rows.value,
)
const outcomes = computed(() =>
	tuningRun.value
		? tuning.outcomes.value
		: new Map(
				rows.value.map((row) => [
					row.project.id,
					row.error === null ? projectOutcome(row.effective_flags, {}) : null,
				]),
			),
)
/** Recorded reviews without tech review issues, which don't belong in the data the rules are measured against. */
const labelMap = computed(
	() =>
		new Map<string, ReviewLabel>(
			[...(props.labels ?? [])].map(([id, label]) => [
				id,
				withoutIssues(label, techReviewIssueIds),
			]),
		),
)

provideRunResults({
	labels: labelMap,
	outcomes,
	originalOutcomes: computed(() => (tuningRun.value ? tuning.originalOutcomes.value : undefined)),
	tuning,
	tuningRun,
	readOnly: computed(() => !!props.imported),
})

const counts = computed(() => {
	if (!rawResults.value) return
	let approved = 0
	let withheld = 0
	let flagged = 0
	for (const row of rows.value) {
		if (row.proposed_review_outcome === 'approved') approved++
		if (row.proposed_review_outcome === 'withheld') withheld++
		if (row.num_flags > 0) flagged++
	}
	return { approved, withheld, flagged }
})

const errorRows = computed(() => rows.value.filter((row) => row.error !== null))
const focusedRows = computed(() => {
	const ids = props.projectIds
	return ids ? rows.value.filter((row) => ids.has(row.project.id)) : rows.value
})
const focusKey = computed(() => [...(props.projectIds ?? [])].join(','))

const tabs = computed(() => {
	const ruleIds = new Set<string>()
	const flagKeys = new Set<string>()
	for (const row of rows.value) {
		for (const id of Object.keys(row.rules)) ruleIds.add(id)
		for (const flag of row.effective_flags) flagKeys.add(flag.key)
	}
	const issues = new Set([...labelMap.value.values()].flatMap((label) => label.issue_ids ?? []))
	const tab = (value: RunResultsTab, label: string, count: number) => ({
		value,
		label: `${label} (${count.toLocaleString('en-US')})`,
	})
	return [
		tab('projects', 'Projects', focusedRows.value.length),
		...(labelMap.value.size ? [tab('issues', 'Issues', issues.size)] : []),
		tab('rules', 'Rules', ruleIds.size),
		tab('flags', 'Flags', flagKeys.size),
		...(errorRows.value.length ? [tab('errors', 'Scan errors', errorRows.value.length)] : []),
	]
})
const activeTab = computed<RunResultsTab>(() =>
	tabs.value.some((tab) => tab.value === props.tab) ? props.tab : 'projects',
)

/** Identifies a tab's panel; each selection of projects gets its own Projects panel. */
function panelKeyFor(tab: RunResultsTab) {
	return tab === 'projects' ? `projects:${focusKey.value}` : tab
}
const panelKey = computed(() => panelKeyFor(activeTab.value))

/** Each panel's filters, so they survive switching tabs; the open panel's are mirrored into the URL. */
const panelFilters = ref<Record<string, ProjectFilters>>({
	[panelKeyFor(props.tab)]: filtersFromQuery(route.query),
})
const filters = computed<ProjectFilters>({
	get: () => panelFilters.value[panelKey.value] ?? {},
	set: (value) => {
		panelFilters.value = { ...panelFilters.value, [panelKey.value]: value }
	},
})
watch(filters, (value) => {
	if (sameFilters(value, filtersFromQuery(route.query))) return
	router.replace({
		query: { ...withoutFilterQuery(route.query), ...filtersToQuery(value) },
		hash: route.hash,
	})
})

const emptyMessage = computed(() => {
	if (props.projectIds) return 'No projects in this selection.'
	if (typeof props.run.status === 'object')
		return 'No project results yet. Results refresh automatically.'
	return 'No project results.'
})

useFlagErrorNotification(
	computed(() => (props.local ? null : allResults.error.value)),
	'Could not load project results',
)
</script>
