<template>
	<div class="flex min-w-0 flex-col gap-3">
		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				aria-label="Search flags"
				placeholder="Search flags or rules…"
				wrapper-class="min-w-0 w-full max-w-sm"
				clearable
			/>
			<Combobox v-model="sort" :options="sortOptions" class="!w-56" aria-label="Sort flags" />
			<Combobox
				v-if="labels.size"
				v-model="review"
				:options="reviewFilterOptions"
				class="!w-56"
				aria-label="Filter by review outcome"
			/>
			<span role="status" class="text-sm font-medium text-secondary">
				{{ plural(visibleFlags.length, 'flag') }}
			</span>
		</div>

		<p v-if="!visibleFlags.length" class="m-0 text-sm text-secondary">
			{{ flags.length ? 'No flags match your search.' : 'No projects were flagged.' }}
		</p>
		<div
			v-else
			class="grid gap-x-6"
			:class="
				labels.size
					? 'grid-cols-[minmax(0,1fr)_repeat(4,auto)]'
					: 'grid-cols-[minmax(0,1fr)_auto_auto]'
			"
		>
			<div
				class="col-span-full mb-1 grid grid-cols-subgrid border border-solid border-transparent px-3 text-sm font-semibold text-secondary"
			>
				<span class="pl-6">Flag</span>
				<span>Outcome</span>
				<span class="whitespace-nowrap text-right">
					Flagged (of {{ format(filteredRows.length) }})
				</span>
				<template v-if="labels.size">
					<span
						v-tooltip="
							'Share of the flagged projects with known review issues that had an issue the flag targets'
						"
						class="w-fit"
					>
						Precision
					</span>
					<span
						v-tooltip="
							'Share of the reviewed projects with an issue the flag targets that the flag was raised on'
						"
						class="w-fit"
					>
						Recall
					</span>
				</template>
			</div>
			<ul class="col-span-full m-0 grid grid-cols-subgrid gap-y-2 p-0">
				<ExpandableCard
					v-for="flag in visibleFlags"
					:key="flag.id"
					:open="expanded.has(flag.id)"
					columns
					@toggle="toggle(flag.id)"
				>
					<template #title>
						<span class="flex min-w-0 flex-col">
							<TruncatedText
								:text="flag.name === flag.id ? flag.name : `${flag.name} · ${flag.id}`"
							>
								<span class="font-medium text-contrast">{{ flag.name }}</span>
								<code v-if="flag.name !== flag.id" class="ml-2 text-xs text-secondary">
									{{ flag.id }}
								</code>
							</TruncatedText>
							<TruncatedText
								v-if="flag.ruleNames.length"
								:text="`Raised by ${flag.ruleNames.join(', ')}`"
								class="text-sm text-secondary"
							/>
						</span>
					</template>
					<template #stats>
						<span class="flex flex-col items-start gap-1">
							<OutcomeBadge
								v-for="outcome in flag.outcomes"
								:key="outcome"
								class="whitespace-nowrap"
								:outcome="outcome"
							/>
						</span>
						<span
							v-tooltip="flaggedTooltip(flag.stats)"
							class="flex items-baseline justify-end gap-2 whitespace-nowrap tabular-nums"
						>
							<span v-if="flag.stats.flagged !== flag.stats.original" class="text-xs">
								{{ flaggedChange(flag.stats) }}
							</span>
							<span class="font-medium text-contrast">{{ format(flag.stats.flagged) }}</span>
						</span>
						<DetectionChips v-if="labels.size" :stats="flag.detection" :targets="flag.targets" />
					</template>
					<ProjectTable
						:rows="flag.projects"
						:detects-issues="flag.targets"
						:page-size="200"
						empty-message="No projects have this flag."
					/>
				</ExpandableCard>
			</ul>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { DetectedIssue, ProjectFlagRunResult } from '@modrinth/api-client'
import { SearchIcon } from '@modrinth/assets'
import { Combobox, type ComboboxOption, Input } from '@modrinth/ui'

import TruncatedText from '~/components/ui/moderation/TruncatedText.vue'

import {
	detectionPrecision,
	detectionRecall,
	type DetectionStats,
	detectionStats,
	flagTargets,
	reviewsByIssue,
} from '../issues/detection'
import OutcomeBadge from '../outcome-badge.vue'
import { normalizeFlagOutcome, type TuningOutcome, tuningOutcomes } from '../resolve-checks'
import {
	type CardStats as Stats,
	compareCards,
	emptyStats,
	injectRunResults,
	plural,
} from './context'
import DetectionChips from './detection-chips.vue'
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

const { labels } = injectRunResults()

const search = ref('')
const filters = defineModel<ProjectFilters>('filters', { default: () => ({}) })
const review = reviewFilterModel(filters)
const filteredRows = computed(() => rowsWithReview(props.rows, labels.value, review.value))
const filteredOriginalRows = computed(() =>
	rowsWithReview(props.originalRows, labels.value, review.value),
)
type SortKey = 'flagged' | 'name' | 'precision' | 'recall' | 'offTarget'
const sort = ref<SortKey>('flagged')
const expanded = ref(new Set<string>())

const format = (value: number) => value.toLocaleString('en-US')

/** How tuning changed the flag's count from the run's own thresholds, such as "+12". */
function flaggedChange({ flagged, original }: Stats) {
	return `${flagged > original ? '+' : '−'}${format(Math.abs(flagged - original))}`
}

function flaggedTooltip(stats: Stats) {
	const flagged = `${format(stats.flagged)} of ${plural(filteredRows.value.length, 'project')} flagged`
	return stats.flagged === stats.original
		? flagged
		: `${flagged}; ${format(stats.original)} at the run's thresholds`
}

function toggle(id: string) {
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
}

type FlagRow = {
	id: string
	name: string
	ruleNames: string[]
	outcomes: TuningOutcome[]
	projects: ProjectFlagRunResult[]
	stats: Stats
	/** Issues the flag is meant to detect; empty when it targets none. */
	targets: DetectedIssue[]
	/** Null when the run has no reviews or the flag targets no issue. */
	detection: DetectionStats | null
	searchText: string
}

/** The issues each flag targets, as this run recorded them. */
const targetsByFlag = computed(() => flagTargets([...props.rows, ...props.originalRows]))
/** Reviewed projects in view by issue, to count the projects each flag should have caught. */
const reviewsInView = computed(() =>
	reviewsByIssue(
		filteredRows.value.map((row) => row.project.id),
		labels.value,
	),
)

const flags = computed<FlagRow[]>(() => {
	const byKey = new Map<
		string,
		Pick<FlagRow, 'id' | 'name' | 'projects' | 'stats'> & {
			rules: Set<string>
			outcomeSet: Set<TuningOutcome>
		}
	>()
	function entryFor(flag: { key: string; name?: string | null }) {
		let entry = byKey.get(flag.key)
		if (!entry) {
			entry = {
				id: flag.key,
				name: flag.name ?? flag.key,
				rules: new Set(),
				outcomeSet: new Set(),
				projects: [],
				stats: emptyStats(),
			}
			byKey.set(flag.key, entry)
		}
		return entry
	}
	for (const row of filteredRows.value) {
		for (const flag of row.effective_flags) {
			const entry = entryFor(flag)
			if (entry.projects.at(-1) === row) continue
			entry.outcomeSet.add(normalizeFlagOutcome(flag))
			entry.projects.push(row)
			entry.stats.flagged++
		}
	}
	for (const row of filteredOriginalRows.value) {
		const counted = new Set<string>()
		for (const flag of row.effective_flags) {
			if (counted.has(flag.key)) continue
			counted.add(flag.key)
			entryFor(flag).stats.original++
		}
	}
	for (const row of [...filteredRows.value, ...filteredOriginalRows.value]) {
		for (const rule of Object.values(row.rules)) {
			for (const flag of rule.flags) {
				byKey.get(flag.key)?.rules.add(rule.name ?? 'Deleted rule')
			}
		}
	}
	return [...byKey.values()].map(({ rules, outcomeSet, ...entry }) => {
		const ruleNames = [...rules].sort((a, b) => a.localeCompare(b, 'en'))
		const targets = targetsByFlag.value.get(entry.id) ?? []
		return {
			...entry,
			ruleNames,
			targets,
			detection:
				labels.value.size && targets.length
					? detectionStats(
							entry.projects.map((row) => row.project.id),
							targets,
							labels.value,
							reviewsInView.value,
						)
					: null,
			outcomes: tuningOutcomes.filter((outcome) => outcomeSet.has(outcome)),
			searchText: [entry.id, entry.name, ...ruleNames].join('\n').toLowerCase(),
		}
	})
})

const sortOptions = computed<ComboboxOption<SortKey>[]>(() => [
	{ value: 'flagged', label: 'Most flagged' },
	...(labels.value.size
		? [
				{ value: 'precision' as const, label: 'Lowest precision' },
				{ value: 'recall' as const, label: 'Lowest recall' },
				{ value: 'offTarget' as const, label: 'Most off-target' },
			]
		: []),
	{ value: 'name', label: 'Name (A–Z)' },
])

/** Orders flags by a detection measure, lowest first; then flags with nothing to measure, and flags with no target issue last. */
function compareDetection(
	a: FlagRow,
	b: FlagRow,
	measure: (stats: DetectionStats) => number | null,
) {
	const measured = (flag: FlagRow) => (flag.detection ? measure(flag.detection) : undefined)
	const rank = (value: number | null | undefined) =>
		value === undefined ? 2 : value === null ? 1 : 0
	const [x, y] = [measured(a), measured(b)]
	return rank(x) - rank(y) || (x ?? 0) - (y ?? 0) || compareCards('flagged', a, b)
}

const compare: Record<SortKey, (a: FlagRow, b: FlagRow) => number> = {
	flagged: (a, b) => compareCards('flagged', a, b),
	name: (a, b) => a.name.localeCompare(b.name, 'en'),
	precision: (a, b) => compareDetection(a, b, detectionPrecision),
	recall: (a, b) => compareDetection(a, b, detectionRecall),
	offTarget: (a, b) => compareDetection(a, b, (stats) => -stats.offTarget),
}

const visibleFlags = computed(() => {
	const term = search.value.trim().toLowerCase()
	return flags.value
		.filter((flag) => !term || flag.searchText.includes(term))
		.sort((a, b) => compare[sort.value](a, b) || a.id.localeCompare(b.id, 'en'))
})
</script>
