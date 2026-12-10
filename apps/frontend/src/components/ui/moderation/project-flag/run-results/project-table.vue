<template>
	<div class="flex min-w-0 flex-col gap-3">
		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				input-class="[&::-webkit-search-cancel-button]:hidden"
				aria-label="Search projects"
				placeholder="Search projects…"
				wrapper-class="min-w-0 w-full max-w-xs"
				clearable
			/>
			<DropdownFilterBar
				v-model="selectedFilters"
				:categories="filterCategories"
				:show-label="false"
				add-label="Filters"
			/>
			<span role="status" class="text-sm font-medium text-secondary">
				{{ plural(filteredRows.length, 'project') }}
			</span>
			<Button type="quiet" size="sm" :disabled="!filteredRows.length" @click="copyProjectIds">
				<CopyIcon aria-hidden="true" /> Copy IDs
			</Button>
		</div>

		<Table
			v-model:sort-column="sortColumn"
			v-model:sort-direction="sortDirection"
			:columns="columns"
			:data="tableRows"
			table-layout="auto"
			row-clickable
			:row-below-visible="(row) => expanded.has(row.id)"
			:row-class="(row) => (expanded.has(row.id) ? '!bg-surface-3' : 'hover:brightness-110')"
			@row-click="(row) => toggle(row.id)"
		>
			<template v-for="column in columns" :key="column.key" #[`header-${column.key}`]>
				<ColumnHeader :column="column" :sort-column="sortColumn" :sort-direction="sortDirection" />
			</template>
			<template #cell-project="{ row }">
				<span class="flex min-w-0 max-w-60 items-center gap-2">
					<button
						type="button"
						class="flex shrink-0 items-center"
						:aria-label="`${expanded.has(row.id) ? 'Hide' : 'Show'} details for ${row.result.project.title}`"
						:aria-expanded="expanded.has(row.id)"
						data-no-row-click
						@click="toggle(row.id)"
					>
						<ChevronRightIcon
							class="size-4 transition-transform"
							:class="{ 'rotate-90': expanded.has(row.id) }"
							aria-hidden="true"
						/>
					</button>
					<Avatar :src="row.result.project.icon_url" size="1.75rem" no-shadow class="rounded-md" />
					<a
						:href="`/moderation/project-review?project=${encodeURIComponent(row.id)}`"
						target="_blank"
						rel="noopener noreferrer"
						class="min-w-0 break-words font-medium text-contrast hover:underline"
						data-no-row-click
					>
						{{ row.result.project.title }}
					</a>
				</span>
			</template>
			<template #cell-review="{ row }">
				<OutcomeBadge
					v-if="row.label"
					class="whitespace-nowrap"
					:outcome="row.label.review_outcome"
				/>
				<span v-else>—</span>
			</template>
			<template #cell-outcome="{ row }">
				<span class="flex flex-wrap items-center gap-x-1.5 gap-y-1">
					<template v-if="row.outcome">
						<OutcomeBadge class="whitespace-nowrap" :outcome="row.outcome" />
						<span
							v-if="row.original !== undefined && row.original !== row.outcome"
							class="text-xs text-secondary"
						>
							was {{ row.original ? tuningOutcomeLabels[row.original] : 'errored' }}
						</span>
					</template>
					<span v-else class="text-red">Errored</span>
				</span>
			</template>
			<template #cell-match="{ row }">
				<span
					v-if="row.match"
					class="inline-flex items-center gap-1 whitespace-nowrap text-sm font-medium"
					:class="matchStyles[row.match].class"
				>
					<component :is="matchStyles[row.match].icon" class="size-4 shrink-0" aria-hidden="true" />
					{{ matchStyles[row.match].label }}
				</span>
				<span v-else>—</span>
			</template>
			<template #cell-flags="{ row }">
				<ul v-if="row.flagNames.length" class="m-0 list-disc pl-4 text-sm">
					<li v-for="name in row.flagNames" :key="name">{{ name }}</li>
				</ul>
				<span v-else>—</span>
			</template>
			<template #cell-issues="{ row }">
				<ul v-if="row.issueTitles.length" class="m-0 list-disc pl-4 text-sm">
					<li v-for="title in row.issueTitles" :key="title">{{ title }}</li>
				</ul>
				<span v-else>—</span>
			</template>
			<template #cell-error="{ row }">
				<TruncatedText multiline class="max-w-md text-sm text-red" :text="row.result.error ?? ''" />
			</template>
			<template #cell-actions="{ row }">
				<div class="inline-flex items-center gap-1" data-no-row-click>
					<CopyLinkButton
						:url="`https://modrinth.com/project/${encodeURIComponent(row.id)}`"
						copy-label="Copy project link"
						copied-label="Project link copied"
					/>
					<ButtonLink
						v-tooltip="'Open project page'"
						:href="`/project/${encodeURIComponent(row.result.project.slug ?? row.id)}`"
						target="_blank"
						aria-label="Open project page"
						circular
						icon-only
					>
						<ExternalIcon aria-hidden="true" />
					</ButtonLink>
					<ButtonLink
						v-tooltip="'Open in Modview'"
						:href="`/moderation/project-review?project=${encodeURIComponent(row.id)}`"
						target="_blank"
						aria-label="Open in Modview"
						type="colored-text"
						color="orange"
						circular
						icon-only
					>
						<ScaleIcon aria-hidden="true" />
					</ButtonLink>
				</div>
			</template>
			<template #row-below="{ row }">
				<div
					class="flex max-h-[70vh] cursor-auto flex-col gap-3 overflow-y-auto overscroll-contain border-0 border-t border-solid border-surface-4 bg-surface-1 p-4"
					data-no-row-click
				>
					<div v-if="row.label" class="flex flex-wrap items-center gap-2 text-sm">
						<strong class="text-contrast">Recorded review</strong>
						<OutcomeBadge :outcome="row.label.review_outcome" />
						<span class="text-secondary">
							Issues · {{ row.issueTitles.join(', ') || 'None recorded' }}
						</span>
					</div>
					<ProjectDetail
						:read-only="readOnly"
						:result="row.result"
						:tuning-outcome="tuningRun ? row.outcome : undefined"
						:original-outcome="row.original"
					/>
				</div>
			</template>
			<template #empty-state>
				<div class="flex h-32 items-center justify-center text-secondary">
					{{ rows.length ? 'No projects match your search or filters.' : emptyMessage }}
				</div>
			</template>
		</Table>

		<div
			v-if="pageCount > 1"
			class="flex flex-wrap items-center justify-between gap-2 text-sm text-secondary"
		>
			<span>
				Showing {{ (pageOffset + 1).toLocaleString('en-US') }}–{{
					(pageOffset + tableRows.length).toLocaleString('en-US')
				}}
				of {{ filteredRows.length.toLocaleString('en-US') }}
			</span>
			<Pagination :page="page" :count="pageCount" @switch-page="page = $event" />
		</div>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import {
	CheckIcon,
	ChevronRightIcon,
	CopyIcon,
	ExternalIcon,
	ScaleIcon,
	SearchIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	ButtonLink,
	CopyLinkButton,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	injectNotificationManager,
	Input,
	Pagination,
	type SortDirection,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import type { Component } from 'vue'

import { issueTitles } from '../issue-titles'
import type { ReviewLabel } from '../local-run'
import OutcomeBadge from '../outcome-badge.vue'
import { type ReviewMatch, reviewMatch } from '../review-correctness'
import { type TuningOutcome, tuningOutcomes } from '../tuning/resolve-checks'
import { tuningOutcomeLabels } from '../tuning/run-preview'
import ColumnHeader from './column-header.vue'
import {
	injectRunResults,
	plural,
	type RuleResult,
	ruleResult,
	ruleResultLabels,
	ruleResults,
	spacedColumns,
} from './context'
import ProjectDetail from './project-detail.vue'
import TruncatedText from './truncated-text.vue'

const PAGE_SIZE = 50

const props = withDefaults(
	defineProps<{
		rows: readonly ProjectFlagRunResult[]
		/** Rule whose result on each project can be filtered by. */
		ruleId?: string
		showError?: boolean
		emptyMessage?: string
		/** Project to expand on first render. */
		initialExpanded?: string
	}>(),
	{
		ruleId: undefined,
		emptyMessage: 'No projects.',
		initialExpanded: undefined,
	},
)
const emit = defineEmits<{ expand: [projectId: string | undefined] }>()

const { labels, outcomes, originalOutcomes, tuningRun, readOnly } = injectRunResults()
const { addNotification } = injectNotificationManager()

const labelled = computed(() => labels.value.size > 0)
const search = ref('')
const selectedFilters = ref<Record<string, string[]>>({})
const sortColumn = ref<string>()
const sortDirection = ref<SortDirection>('asc')
const page = ref(1)
const expanded = ref(new Set<string>(props.initialExpanded ? [props.initialExpanded] : []))

function toggle(id: string) {
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
	emit('expand', next.has(id) ? id : undefined)
}

const reviewLabels: Record<ReviewLabel['review_outcome'], string> = {
	rejected: 'Rejected',
	withheld: 'Withheld',
	approved: 'Approved',
}
const reviewOrder = Object.keys(reviewLabels) as ReviewLabel['review_outcome'][]

const matchStyles: Record<ReviewMatch, { label: string; icon: Component; class: string }> = {
	let_through: { label: 'Let through', icon: XIcon, class: 'text-red' },
	too_strict: { label: 'Too strict', icon: XIcon, class: 'text-orange' },
	matches: { label: 'Matches', icon: CheckIcon, class: 'text-green' },
}
const matchOrder = Object.keys(matchStyles) as ReviewMatch[]

type Row = {
	id: string
	result: ProjectFlagRunResult
	label: ReviewLabel | undefined
	outcome: TuningOutcome | null
	original: TuningOutcome | null | undefined
	match: ReviewMatch | null
	flagKeys: Set<string>
	flagNames: string[]
	issueTitles: string[]
	ruleResult: RuleResult | undefined
}

const allRows = computed<Row[]>(() =>
	props.rows.map((result) => {
		const id = result.project.id
		const label = labels.value.get(id)
		return {
			id,
			result,
			label,
			outcome: outcomes.value.get(id) ?? null,
			original: originalOutcomes.value?.get(id),
			match: label ? reviewMatch(label.review_outcome, outcomes.value.get(id) ?? null) : null,
			flagKeys: new Set(result.effective_flags.map((flag) => flag.key)),
			flagNames: [...new Set(result.effective_flags.map((flag) => flag.name ?? flag.key))],
			issueTitles: (label?.issue_ids ?? []).map((issue) => issueTitles.get(issue) ?? issue),
			ruleResult: props.ruleId ? ruleResult(result, props.ruleId) : undefined,
		}
	}),
)

const columns = computed<TableColumn[]>(() =>
	spacedColumns([
		{ key: 'project', label: 'Project', enableSorting: true },
		...(labelled.value ? [{ key: 'review', label: 'Review outcome', enableSorting: true }] : []),
		{ key: 'outcome', label: 'Rules outcome', enableSorting: true },
		...(labelled.value
			? [{ key: 'match', label: 'Review matches rule outcome', enableSorting: true }]
			: []),
		...(labelled.value
			? [
					{
						key: 'issues',
						label: 'Issues',
						enableSorting: true,
						defaultSortDirection: 'desc' as const,
						cellClass: 'py-2 align-top',
					},
				]
			: []),
		{
			key: 'flags',
			label: 'Flags',
			enableSorting: true,
			defaultSortDirection: 'desc' as const,
			cellClass: 'py-2 align-top',
		},
		...(props.showError ? [{ key: 'error', label: 'Scan error' }] : []),
		{ key: 'actions', label: '', align: 'right' as const, width: '8rem' },
	]),
)

function countOptions(counts: Map<string, number>, label: (value: string) => string) {
	return [...counts]
		.map(([value, count]) => ({
			value,
			label: `${label(value)} (${count.toLocaleString('en-US')})`,
		}))
		.sort((a, b) => a.label.localeCompare(b.label, 'en'))
}

function tally<T>(rows: Row[], values: (row: Row) => Iterable<T>) {
	const counts = new Map<T, number>()
	for (const row of rows)
		for (const value of values(row)) counts.set(value, (counts.get(value) ?? 0) + 1)
	return counts
}

const filterCategories = computed(() => {
	const rows = allRows.value
	const flagNames = new Map(
		rows.flatMap((row) =>
			row.result.effective_flags.map((flag) => [flag.key, flag.name ?? flag.key]),
		),
	)
	const categories: DropdownFilterBarCategory[] = [
		{
			key: 'flagged',
			label: 'Flagged',
			options: countOptions(
				tally(rows, (row) => [
					row.result.error !== null ? 'error' : row.flagKeys.size ? 'yes' : 'no',
				]),
				(value) => ({ yes: 'Flagged', no: 'Not flagged', error: 'Scan error' })[value]!,
			),
		},
		{
			key: 'flag',
			label: 'Flags',
			options: countOptions(
				tally(rows, (row) => row.flagKeys),
				(key) => (flagNames.get(key) === key ? key : `${flagNames.get(key)} · ${key}`),
			),
			searchable: true,
			searchPlaceholder: 'Search flags…',
			submenuClass: 'w-[500px]',
		},
		{
			key: 'outcome',
			label: 'Rules outcome',
			options: tuningOutcomes.flatMap((outcome) => {
				const count = rows.filter((row) => row.outcome === outcome).length
				return count
					? [
							{
								value: outcome,
								label: `${tuningOutcomeLabels[outcome]} (${count.toLocaleString('en-US')})`,
							},
						]
					: []
			}),
		},
	]
	if (labelled.value) {
		categories.push(
			{
				key: 'review',
				label: 'Review outcome',
				options: reviewOrder.flatMap((review) => {
					const count = rows.filter((row) => row.label?.review_outcome === review).length
					return count
						? [
								{
									value: review,
									label: `${reviewLabels[review]} (${count.toLocaleString('en-US')})`,
								},
							]
						: []
				}),
			},
			{
				key: 'issue',
				label: 'Issues',
				options: countOptions(
					tally(rows, (row) => row.label?.issue_ids ?? []),
					(issue) => issueTitles.get(issue) ?? issue,
				),
				searchable: true,
				searchPlaceholder: 'Search issues…',
				submenuClass: 'w-[500px]',
			},
		)
	}
	if (props.ruleId) {
		categories.unshift({
			key: 'rule',
			label: 'This rule',
			options: ruleResults.flatMap((result) => {
				const count = rows.filter((row) => row.ruleResult === result).length
				return count
					? [
							{
								value: result,
								label: `${ruleResultLabels[result]} (${count.toLocaleString('en-US')})`,
							},
						]
					: []
			}),
		})
	}
	const compare = new Map<string, number>()
	for (const row of rows) {
		if (row.match) compare.set(row.match, (compare.get(row.match) ?? 0) + 1)
		if (row.original !== undefined && row.original !== row.outcome) {
			compare.set('changed', (compare.get('changed') ?? 0) + 1)
		}
	}
	if (compare.size) {
		categories.push({
			key: 'compare',
			label: 'Compare',
			options: countOptions(compare, (value) =>
				value === 'changed'
					? 'Outcome changed by tuning'
					: value === 'matches'
						? 'Matches review'
						: matchStyles[value as ReviewMatch].label,
			),
		})
	}
	return categories.filter((category) => category.options.length > 0)
})

const matchers: Record<string, (row: Row, value: string) => boolean> = {
	flagged: (row, value) =>
		value === 'error'
			? row.result.error !== null
			: row.result.error === null && (value === 'yes') === row.flagKeys.size > 0,
	flag: (row, value) => row.flagKeys.has(value),
	rule: (row, value) => row.ruleResult === value,
	outcome: (row, value) => row.outcome === value,
	review: (row, value) => row.label?.review_outcome === value,
	issue: (row, value) => row.label?.issue_ids?.includes(value) ?? false,
	compare: (row, value) => {
		if (value === 'changed') return row.original !== undefined && row.original !== row.outcome
		return row.match === value
	},
}

const filteredRows = computed(() => {
	const term = search.value.trim().toLowerCase()
	const filters = Object.entries(selectedFilters.value).filter(([, values]) => values.length)
	return allRows.value.filter(
		(row) =>
			(!term ||
				row.result.project.title.toLowerCase().includes(term) ||
				row.result.project.slug?.toLowerCase().includes(term) ||
				row.id.toLowerCase().includes(term)) &&
			filters.every(([key, values]) => values.some((value) => matchers[key]?.(row, value))),
	)
})

type SortValue = string | number | boolean | null | undefined

function sortValue(row: Row, column: string): SortValue {
	switch (column) {
		case 'project':
			return row.result.project.title.toLowerCase()
		case 'review':
			return row.label ? reviewOrder.indexOf(row.label.review_outcome) : undefined
		case 'outcome':
			return row.outcome ? tuningOutcomes.indexOf(row.outcome) : undefined
		case 'flags':
			return row.flagKeys.size
		case 'issues':
			return row.label?.issue_ids?.length
		case 'match':
			return row.match ? matchOrder.indexOf(row.match) : undefined
		default:
			return undefined
	}
}

/** Orders values ascending, keeping missing values last whichever way the column is sorted. */
function compareValues(a: SortValue, b: SortValue, direction: number) {
	const missingA = a === null || a === undefined
	const missingB = b === null || b === undefined
	if (missingA || missingB) return Number(missingA) - Number(missingB)
	const difference =
		typeof a === 'string' && typeof b === 'string'
			? a.localeCompare(b, 'en')
			: Number(a) - Number(b)
	return difference * direction
}

const sortedRows = computed(() => {
	const column = sortColumn.value
	if (!column) return filteredRows.value
	const direction = sortDirection.value === 'asc' ? 1 : -1
	return filteredRows.value
		.map((row) => ({ row, value: sortValue(row, column) }))
		.sort((a, b) => compareValues(a.value, b.value, direction))
		.map(({ row }) => row)
})

watch([search, selectedFilters, sortColumn, sortDirection], () => (page.value = 1), { deep: true })

const pageCount = computed(() => Math.ceil(sortedRows.value.length / PAGE_SIZE))
const pageOffset = computed(() => (page.value - 1) * PAGE_SIZE)
watch(pageCount, (count) => (page.value = Math.min(page.value, Math.max(1, count))))
const tableRows = computed(() =>
	sortedRows.value.slice(pageOffset.value, pageOffset.value + PAGE_SIZE),
)

async function copyProjectIds() {
	try {
		const ids = sortedRows.value.map((row) => row.id)
		await navigator.clipboard.writeText(ids.join(', '))
		addNotification({
			title: `Copied ${ids.length.toLocaleString('en-US')} project ${ids.length === 1 ? 'ID' : 'IDs'}`,
			type: 'success',
		})
	} catch {
		addNotification({ title: 'Could not copy project IDs', type: 'error' })
	}
}
</script>
