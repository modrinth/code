<template>
	<div class="flex min-w-0 flex-col gap-3">
		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				aria-label="Search recorded issues"
				placeholder="Search issues…"
				autocomplete="off"
				wrapper-class="min-w-0 w-full max-w-sm"
				clearable
			/>
			<DropdownFilterBar
				v-model="selectedFilters"
				:categories="filterCategories"
				:show-label="false"
				add-label="Filters"
			/>
			<Combobox v-model="sort" :options="sortOptions" class="!w-56" aria-label="Sort issues" />
			<span role="status" class="text-sm font-medium text-secondary">
				{{ plural(visibleIssues.length, 'issue') }}
			</span>
		</div>
		<p class="m-0 text-sm text-secondary">
			For the projects with each issue, the top bar shows what moderators did and the bottom bar
			what the rules would do. <span class="font-medium text-red">Let through</span> counts the
			projects the rules would treat more leniently than moderators did: rejected or withheld
			projects they would approve, and rejected projects they would only withhold.
		</p>

		<p v-if="!visibleIssues.length" class="m-0 text-sm text-secondary">
			{{
				search || filtering
					? 'No recorded issues match your search or filters.'
					: 'No recorded issues in this run.'
			}}
		</p>
		<ul v-else class="m-0 flex flex-col gap-2 p-0">
			<ExpandableCard
				v-for="issue in visibleIssues"
				:key="issue.key"
				:open="expanded.has(issue.key)"
				@toggle="toggle(issue.key)"
			>
				<template #title>
					<span class="-ml-1 flex min-w-0 flex-wrap items-baseline gap-x-2">
						<SeverityIcon
							class="self-center"
							:severity="issue.severity"
							:tooltip="issue.severityTooltip"
						/>
						<span class="break-words font-medium text-contrast">{{ issue.title }}</span>
						<span v-if="issue.modifierLabel" class="break-words font-medium text-contrast">
							+ {{ issue.modifierLabel }}
						</span>
						<code v-if="issue.title !== issue.issueId" class="break-all text-xs text-secondary">
							{{ issue.issueId }}
						</code>
						<code v-if="issue.modifier" class="break-all text-xs text-secondary">
							+ {{ issue.modifier }}
						</code>
					</span>
				</template>
				<template #stats>
					<span class="whitespace-nowrap tabular-nums">
						{{ plural(issue.projects.length, 'project') }}
					</span>
					<span class="hidden w-56 flex-col gap-1 sm:flex">
						<span v-for="bar in issue.bars" :key="bar.label" class="flex items-center gap-2">
							<span class="w-10 text-xs">{{ bar.label }}</span>
							<span
								class="flex h-2.5 grow overflow-hidden rounded-full bg-surface-4"
								role="img"
								:aria-label="bar.summary"
							>
								<span
									v-for="segment in bar.segments"
									:key="segment.outcome"
									v-tooltip="segment.tooltip"
									:style="{ width: `${segment.share}%`, backgroundColor: segment.color }"
								/>
							</span>
						</span>
					</span>
					<span
						v-tooltip="issue.letThroughTooltip"
						class="w-36 whitespace-nowrap text-right tabular-nums"
						:class="issue.letThrough ? 'font-medium text-red' : undefined"
					>
						{{ issue.letThrough.toLocaleString('en-US') }} let through
						<template v-if="issue.restricted">
							({{ Math.round(letThroughRate(issue) * 100) }}%)
						</template>
					</span>
				</template>
				<ProjectTable
					:rows="issue.projects"
					:page-size="200"
					empty-message="No projects with this issue."
				/>
			</ExpandableCard>
		</ul>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { SearchIcon } from '@modrinth/assets'
import { Combobox, type ComboboxOption, DropdownFilterBar, Input } from '@modrinth/ui'

import type { ReviewLabel } from '../local-run'
import { outcomeStyles } from '../outcomes'
import { type TuningOutcome, tuningOutcomes } from '../resolve-checks'
import { isLetThrough } from '../review-correctness'
import { injectRunResults, plural } from '../run-results/context'
import ExpandableCard from '../run-results/expandable-card.vue'
import {
	filterableProject,
	matchesProjectFilters,
	projectFilterCategories,
	type ProjectFilters,
} from '../run-results/project-filters'
import ProjectTable from '../run-results/project-table.vue'
import { issueRating, type Severity, severityLabels, severityOrder } from './severity'
import SeverityIcon from './severity-icon.vue'
import { issueTitles, toggleLabels } from './titles'

type Review = ReviewLabel['review_outcome']

const props = defineProps<{
	/** Results at the current thresholds. */
	rows: readonly ProjectFlagRunResult[]
}>()

const context = injectRunResults()
const { labels } = context

const search = ref('')
const selectedFilters = defineModel<ProjectFilters>('filters', { default: () => ({}) })
const filtering = computed(() =>
	Object.values(selectedFilters.value).some((values) => values.length),
)
type SortKey = 'severity' | 'letThrough' | 'projects' | 'title'
const sort = ref<SortKey>('severity')
const sortOptions: ComboboxOption<SortKey>[] = [
	{ value: 'severity', label: 'Highest severity' },
	{ value: 'letThrough', label: 'Most let through' },
	{ value: 'projects', label: 'Most projects' },
	{ value: 'title', label: 'Name (A–Z)' },
]
const expanded = ref(new Set<string>())

function toggle(id: string) {
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
}

/** The rules outcome that matches each review, so both bars share colours and order. */
const reviewAsOutcome: Record<Review, TuningOutcome> = {
	rejected: 'reject',
	withheld: 'withhold',
	approved: 'approved',
}

/** One bar segment per outcome, in precedence order, with a tooltip built from its count. */
function outcomeBar(
	label: string,
	values: readonly TuningOutcome[],
	describe: (count: number, outcome: TuningOutcome) => string,
) {
	const counts = new Map<TuningOutcome, number>()
	for (const outcome of values) counts.set(outcome, (counts.get(outcome) ?? 0) + 1)
	const segments = tuningOutcomes
		.filter((outcome) => counts.has(outcome))
		.map((outcome) => {
			const count = counts.get(outcome)!
			return {
				outcome,
				count,
				share: (count / values.length) * 100,
				color: outcomeStyles[outcome].fill,
				tooltip: describe(count, outcome),
			}
		})
	const summary = segments.length
		? `${label}: ${segments.map(({ count, outcome }) => describe(count, outcome)).join(', ')}`
		: `${label}: no projects with a prediction`
	return { label, segments, summary }
}

const reviewedProjects = computed(() =>
	props.rows.flatMap((result) =>
		labels.value.has(result.project.id) ? [filterableProject(result, context)] : [],
	),
)

const filterCategories = computed(() =>
	projectFilterCategories(reviewedProjects.value, { labelled: true, ruleFilter: false }),
)

/** Reviewed projects that pass the filters; the issue and severity filters pick issues rather than projects. */
const projectsById = computed(() => {
	const { issue: _issue, severity: _severity, ...filters } = selectedFilters.value
	return new Map(
		reviewedProjects.value
			.filter((project) => matchesProjectFilters(project, filters))
			.map((project) => [project.id, project]),
	)
})

/**
 * The rows of the list: one per issue for the projects rated at its listed severity, and one per toggle (or
 * other issue) that moved it to another severity, for the projects it did. A project whose severity was
 * moved by several toggles is listed under each.
 */
const issueRows = computed(() => {
	const rows = new Map<
		string,
		{ issueId: string; modifier: string | null; severity: Severity; ids: string[] }
	>()
	for (const [id, label] of labels.value) {
		for (const issueId of new Set(label.issue_ids)) {
			const { severity, modifiers } = issueRating(issueId, label)
			for (const modifier of modifiers.length ? modifiers : [null]) {
				const key = modifier ? `${issueId}\n${modifier}` : issueId
				const row = rows.get(key)
				if (row) row.ids.push(id)
				else rows.set(key, { issueId, modifier, severity, ids: [id] })
			}
		}
	}
	return rows
})

const allIssues = computed(() => {
	const issueFilter = selectedFilters.value.issue ?? []
	const severityFilter = selectedFilters.value.severity ?? []
	return [...issueRows.value]
		.filter(
			([, row]) =>
				(!issueFilter.length || issueFilter.includes(row.issueId)) &&
				(!severityFilter.length || severityFilter.includes(row.severity)),
		)
		.map(([key, { issueId, modifier, severity, ids }]) => {
			const projects = ids.flatMap((id) => {
				const project = projectsById.value.get(id)
				if (!project) return []
				const review = project.label!.review_outcome
				const { result, outcome } = project
				return [{ result, review, outcome, letThrough: isLetThrough(review, outcome) }]
			})
			const predicted = projects.filter((project) => project.outcome !== null)
			const letThrough = projects.filter((project) => project.letThrough).length
			const restricted = predicted.filter((project) => project.review !== 'approved').length
			const title = issueTitles.get(issueId) ?? issueId
			const modifierLabel = modifier
				? (toggleLabels.get(modifier) ?? issueTitles.get(modifier) ?? null)
				: null
			return {
				key,
				issueId,
				modifier,
				title,
				modifierLabel,
				searchText: [issueId, title, modifier, modifierLabel]
					.filter(Boolean)
					.join('\n')
					.toLowerCase(),
				projects: projects
					.sort((a, b) => Number(b.letThrough) - Number(a.letThrough))
					.map((project) => project.result),
				bars: [
					outcomeBar(
						'Review',
						predicted.map((project) => reviewAsOutcome[project.review]),
						(count, outcome) =>
							`${plural(count, 'project')} ${outcomeStyles[outcome].noun} by moderators`,
					),
					outcomeBar(
						'Rules',
						predicted.map((project) => project.outcome!),
						(count, outcome) =>
							`${plural(count, 'project')} would be ${outcomeStyles[outcome].noun} by the rules`,
					),
				],
				severity,
				severityTooltip: modifier
					? `${severityLabels[severity]} with ${modifierLabel ?? modifier}`
					: undefined,
				letThrough,
				restricted,
				letThroughTooltip: restricted
					? `${letThrough.toLocaleString('en-US')} of the ${plural(restricted, 'project')} moderators rejected or withheld for this issue`
					: 'No rejected or withheld projects with a prediction',
			}
		})
})
type Issue = (typeof allIssues.value)[number]

/** Fewer rejected or withheld projects than this are too few for an issue's let-through rate to rank it. */
const MIN_RATE_SAMPLE = 10

function letThroughRate(issue: { letThrough: number; restricted: number }) {
	return issue.restricted ? issue.letThrough / issue.restricted : 0
}

/** Ranks issues by let-through rate, since it holds up better than the count when the sample over-represents some issues. Issues with too few projects to judge go last. */
function compareLetThrough(a: Issue, b: Issue) {
	return (
		Number(b.restricted >= MIN_RATE_SAMPLE) - Number(a.restricted >= MIN_RATE_SAMPLE) ||
		letThroughRate(b) - letThroughRate(a) ||
		b.letThrough - a.letThrough
	)
}

function compareSeverity(a: Issue, b: Issue) {
	return severityOrder.indexOf(a.severity) - severityOrder.indexOf(b.severity)
}

const compare: Record<SortKey, (a: Issue, b: Issue) => number> = {
	severity: (a, b) => compareSeverity(a, b) || compareLetThrough(a, b),
	letThrough: compareLetThrough,
	projects: (a, b) => b.projects.length - a.projects.length,
	title: (a, b) =>
		a.title.localeCompare(b.title, 'en') || Number(!!a.modifier) - Number(!!b.modifier),
}

const visibleIssues = computed(() => {
	const term = search.value.trim().toLowerCase()
	return allIssues.value
		.filter(
			(issue) =>
				(!filtering.value || issue.projects.length) && (!term || issue.searchText.includes(term)),
		)
		.sort((a, b) => compare[sort.value](a, b) || a.key.localeCompare(b.key, 'en'))
})
</script>
