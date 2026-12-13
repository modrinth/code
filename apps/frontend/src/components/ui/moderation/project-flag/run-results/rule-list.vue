<template>
	<div class="flex min-w-0 flex-col gap-3">
		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				aria-label="Search rules"
				placeholder="Search rules, flags, or thresholds…"
				wrapper-class="min-w-0 w-full max-w-sm"
				clearable
			/>
			<Combobox v-model="sort" :options="sortOptions" class="!w-56" aria-label="Sort rules" />
			<Combobox
				v-if="labels.size"
				v-model="review"
				:options="reviewFilterOptions"
				class="!w-56"
				aria-label="Filter by review outcome"
			/>
			<Checkbox v-if="tuningRun" v-model="changedOnly" label="Changed only" />
			<span role="status" class="text-sm font-medium text-secondary">
				{{ plural(visibleRules.length, 'rule') }}
			</span>
		</div>

		<p v-if="!visibleRules.length" class="m-0 text-sm text-secondary">
			No rules match your search.
		</p>
		<ul v-else class="m-0 flex flex-col gap-2 p-0">
			<ExpandableCard
				v-for="rule in visibleRules"
				:key="rule.id"
				:open="expanded.has(rule.id)"
				@toggle="toggle(rule.id)"
			>
				<template #title>
					<span class="break-words font-medium text-contrast">{{ rule.name }}</span>
					<span
						v-if="rule.edited"
						class="shrink-0 rounded-full bg-highlight-blue px-2 text-sm font-medium text-blue"
					>
						Edited
					</span>
					<OutcomeBadge
						v-for="outcome in rule.outcomes"
						:key="outcome"
						class="whitespace-nowrap"
						:outcome="outcome"
					/>
					<span
						v-if="rule.errors"
						class="shrink-0 whitespace-nowrap rounded-full bg-highlight-red px-2 text-sm font-medium text-red"
					>
						{{ plural(rule.errors, 'error') }}
					</span>
				</template>
				<template #stats>
					<CardStats :stats="rule.stats" :total="filteredRows.length" />
				</template>
				<section
					v-if="rule.tuning?.parameters.length"
					class="flex flex-col gap-3"
					:aria-label="`${rule.name} thresholds`"
				>
					<h3 class="m-0 text-base font-semibold text-contrast">Thresholds</h3>
					<RuleTuning :tuning="tuning" :rule="rule.tuning" />
				</section>
				<ProjectTable
					:rows="rule.projects"
					:rule-id="rule.id"
					empty-message="No projects reached this rule's flags."
				/>
			</ExpandableCard>
		</ul>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { SearchIcon } from '@modrinth/assets'
import { Checkbox, Combobox, type ComboboxOption, Input } from '@modrinth/ui'

import OutcomeBadge from '../outcome-badge.vue'
import {
	normalizeFlagOutcome,
	type TuningOutcome,
	tuningOutcomes,
	wouldFlag,
} from '../tuning/resolve-checks'
import RuleTuning from '../tuning/rule-tuning.vue'
import type { TuningRule } from '../tuning/tuning-parameters'
import CardStats from './card-stats.vue'
import {
	type CardStats as Stats,
	compareCards,
	emptyStats,
	injectRunResults,
	plural,
	ruleResult,
	ruleResults,
} from './context'
import ExpandableCard from './expandable-card.vue'
import {
	type ProjectFilters,
	reviewFilterModel,
	reviewFilterOptions,
	rowsWithReview,
} from './project-filters'
import ProjectTable from './project-table.vue'

const props = defineProps<{
	rows: readonly ProjectFlagRunResult[]
	/** The same results at the run's own thresholds, to show how tuning changed each count. */
	originalRows: readonly ProjectFlagRunResult[]
}>()

const { labels, tuning, tuningRun } = injectRunResults()

const search = ref('')
const filters = defineModel<ProjectFilters>('filters', { default: () => ({}) })
const review = reviewFilterModel(filters)
const filteredRows = computed(() => rowsWithReview(props.rows, labels.value, review.value))
const filteredOriginalRows = computed(() =>
	rowsWithReview(props.originalRows, labels.value, review.value),
)
const changedOnly = ref(false)
type SortKey = 'flagged' | 'name'
const sort = ref<SortKey>('flagged')
const expanded = ref(new Set<string>())

function toggle(id: string) {
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
}

type RuleRow = {
	id: string
	name: string
	outcomes: TuningOutcome[]
	projects: ProjectFlagRunResult[]
	stats: Stats
	errors: number
	edited: boolean
	tuning: TuningRule | undefined
	searchText: string
}

function flaggingRules(row: ProjectFlagRunResult) {
	return Object.entries(row.rules).flatMap(([id, rule]) => (rule.flags.some(wouldFlag) ? [id] : []))
}

/** Flagged projects first, then errors and candidates. */
function sortByResult(projects: ProjectFlagRunResult[], ruleId: string) {
	return projects
		.map((row) => ({ row, order: ruleResults.indexOf(ruleResult(row, ruleId)) }))
		.sort((a, b) => a.order - b.order)
		.map(({ row }) => row)
}

const rules = computed<RuleRow[]>(() => {
	const tuningRules = new Map(tuning.rules.value.map((rule) => [rule.id, rule]))
	const byId = new Map<
		string,
		RuleRow & { outcomeSet: Set<TuningOutcome>; flagText: Set<string> }
	>()
	for (const row of filteredRows.value) {
		const flagging = flaggingRules(row)
		for (const [id, rule] of Object.entries(row.rules)) {
			let entry = byId.get(id)
			if (!entry) {
				const tuningRule = tuningRules.get(id)
				entry = {
					id,
					name: rule.name ?? `Deleted rule (${id})`,
					outcomes: [],
					outcomeSet: new Set(),
					flagText: new Set(tuningRule?.parameters.map((parameter) => parameter.name)),
					projects: [],
					stats: emptyStats(),
					errors: 0,
					edited: Object.keys(tuning.thresholds.value[id] ?? {}).length > 0,
					tuning: tuningRule,
					searchText: '',
				}
				byId.set(id, entry)
			}
			if (rule.error !== null) entry.errors++
			if (rule.flags.length || rule.error !== null) entry.projects.push(row)
			for (const flag of rule.flags) {
				entry.outcomeSet.add(normalizeFlagOutcome(flag))
				entry.flagText.add(flag.key)
				if (flag.name) entry.flagText.add(flag.name)
			}
			if (flagging.includes(id)) entry.stats.flagged++
		}
	}
	for (const row of filteredOriginalRows.value) {
		for (const id of flaggingRules(row)) {
			const entry = byId.get(id)
			if (entry) entry.stats.original++
		}
	}
	return [...byId.values()].map(({ outcomeSet, flagText, ...entry }) => ({
		...entry,
		projects: sortByResult(entry.projects, entry.id),
		outcomes: tuningOutcomes.filter((outcome) => outcomeSet.has(outcome)),
		searchText: [entry.name, entry.id, ...flagText].join('\n').toLowerCase(),
	}))
})

const sortOptions = computed<ComboboxOption<SortKey>[]>(() => [
	{ value: 'flagged', label: 'Most flagged' },
	{ value: 'name', label: 'Name (A–Z)' },
])

const visibleRules = computed(() => {
	const term = search.value.trim().toLowerCase()
	return rules.value
		.filter(
			(rule) => (!changedOnly.value || rule.edited) && (!term || rule.searchText.includes(term)),
		)
		.sort((a, b) => compareCards(sort.value, a, b) || a.name.localeCompare(b.name, 'en'))
})
</script>
