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
			class="!overflow-clip [&>div]:!overflow-clip"
			row-clickable
			:row-below-visible="(row) => expanded.has(row.id)"
			:row-class="rowClass"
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
			<template #cell-detected="{ row }">
				<span
					v-if="row.detection"
					v-tooltip="detectionStyles[row.detection].tooltip"
					class="inline-flex items-center text-sm font-medium"
					:class="detectionStyles[row.detection].class"
				>
					<component
						:is="detectionStyles[row.detection].icon"
						v-if="detectionStyles[row.detection].icon"
						class="size-4 shrink-0"
						aria-hidden="true"
					/>
					<span v-else aria-hidden="true">{{ detectionStyles[row.detection].text }}</span>
					<span class="sr-only">{{ detectionLabels[row.detection] }}</span>
				</span>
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
				<ul v-if="row.reviewIssues.length" class="m-0 flex list-none flex-col gap-1 p-0 text-sm">
					<li v-for="issue in row.reviewIssues" :key="issue.id" class="flex items-center gap-1.5">
						<SeverityIcon :severity="issue.severity" />
						<span
							v-tooltip="issue.target ? 'This flag targets this issue' : undefined"
							:class="{ 'font-semibold text-green': issue.target }"
						>
							{{ issue.title }}
						</span>
					</li>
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
					v-observe-details
					class="flex cursor-auto flex-col gap-3 border-0 border-t border-solid border-surface-4 bg-surface-1 p-4"
					:data-project-id="row.id"
					data-no-row-click
				>
					<div v-if="row.label" class="flex flex-wrap items-center gap-2 text-sm">
						<strong class="text-contrast">Recorded review</strong>
						<OutcomeBadge :outcome="row.label.review_outcome" />
						<span class="text-secondary">
							Issues ·
							{{ row.reviewIssues.map((issue) => issue.title).join(', ') || 'None recorded' }}
						</span>
					</div>
					<ProjectDetail
						class="[--sticky-top:var(--below-row-top,0px)]"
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
import type { DetectedIssue, ProjectFlagRunResult } from '@modrinth/api-client'
import { ChevronRightIcon, CopyIcon, ExternalIcon, ScaleIcon, SearchIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	ButtonLink,
	CopyLinkButton,
	DropdownFilterBar,
	injectNotificationManager,
	Input,
	Pagination,
	type SortDirection,
	Table,
	type TableColumn,
} from '@modrinth/ui'
import type { Directive } from 'vue'

import TruncatedText from '~/components/ui/moderation/TruncatedText.vue'

import { isTargetIssue } from '../issues/detection'
import { type Severity, severityOrder } from '../issues/severity'
import SeverityIcon from '../issues/severity-icon.vue'
import { issueTitles } from '../issues/titles'
import OutcomeBadge from '../outcome-badge.vue'
import { tuningOutcomeLabels } from '../outcomes'
import { tuningOutcomes } from '../resolve-checks'
import ColumnHeader from './column-header.vue'
import { injectRunResults, plural, spacedColumns } from './context'
import ProjectDetail from './project-detail.vue'
import {
	detectionLabels,
	detectionOrder,
	detectionStyles,
	type FilterableProject,
	filterableProject,
	matchesProjectFilters,
	matchOrder,
	matchStyles,
	projectFilterCategories,
	type ProjectFilters,
	reviewOrder,
} from './project-filters'

const props = withDefaults(
	defineProps<{
		rows: readonly ProjectFlagRunResult[]
		/** Rule whose result on each project can be filtered by. */
		ruleId?: string
		/** Issues the flag in view targets, to show and filter by whether each review has one. */
		detectsIssues?: readonly DetectedIssue[]
		showError?: boolean
		emptyMessage?: string
		/** Projects per page. */
		pageSize?: number
	}>(),
	{
		ruleId: undefined,
		detectsIssues: undefined,
		emptyMessage: 'No projects.',
		pageSize: 50,
	},
)

const context = injectRunResults()
const { labels, tuningRun, readOnly } = context
const { addNotification } = injectNotificationManager()

const labelled = computed(() => labels.value.size > 0)
const showDetection = computed(() => labelled.value && !!props.detectsIssues?.length)
const search = ref('')
const selectedFilters = defineModel<ProjectFilters>('filters', { default: () => ({}) })
const sortColumn = ref<string>()
const sortDirection = ref<SortDirection>('asc')
const page = ref(1)
const expanded = ref(new Set<string>())

function toggle(id: string) {
	const details = detailsElements.get(id)
	const row = details && detailsRow(details)
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
	if (row instanceof HTMLElement) nextTick(() => scrollBackTo(row))
}

/** After closing a project whose row was stuck, jumps back to where that row sits. */
function scrollBackTo(row: HTMLElement) {
	const stickyTop = parseFloat(getComputedStyle(row).getPropertyValue('--sticky-top')) || 0
	const { top } = row.getBoundingClientRect()
	if (top < stickyTop) window.scrollBy({ top: top - stickyTop, behavior: 'instant' })
}

/** Open projects whose details are on screen; their rows stick to the top until the details scroll past. */
const detailsOnScreen = ref(new Set<string>())
const detailsElements = new Map<string, HTMLElement>()

function setDetailsOnScreen(id: string | undefined, onScreen: boolean) {
	if (!id || detailsOnScreen.value.has(id) === onScreen) return
	const next = new Set(detailsOnScreen.value)
	if (onScreen) next.add(id)
	else next.delete(id)
	detailsOnScreen.value = next
}

const detailsObserver = import.meta.client
	? new IntersectionObserver((entries) => {
			for (const entry of entries) {
				setDetailsOnScreen((entry.target as HTMLElement).dataset.projectId, entry.isIntersecting)
			}
		})
	: undefined
/** Each open project's details, keyed by its row, so they know how far below the stuck row to stick. */
const detailsByRow = new Map<Element, HTMLElement>()
const rowSizeObserver = import.meta.client
	? new ResizeObserver((entries) => {
			for (const entry of entries) {
				const height = (entry.target as HTMLElement).offsetHeight
				detailsByRow
					.get(entry.target)
					?.style.setProperty('--below-row-top', `calc(var(--sticky-top, 0px) + ${height}px)`)
			}
		})
	: undefined
onBeforeUnmount(() => {
	detailsObserver?.disconnect()
	rowSizeObserver?.disconnect()
})

function detailsRow(element: HTMLElement) {
	return element.closest('tr')?.previousElementSibling ?? undefined
}

const vObserveDetails: Directive<HTMLElement> = {
	mounted: (element) => {
		if (element.dataset.projectId) detailsElements.set(element.dataset.projectId, element)
		detailsObserver?.observe(element)
		const row = detailsRow(element)
		if (row) {
			detailsByRow.set(row, element)
			rowSizeObserver?.observe(row)
		}
	},
	beforeUnmount: (element) => {
		if (element.dataset.projectId) detailsElements.delete(element.dataset.projectId)
		detailsObserver?.unobserve(element)
		setDetailsOnScreen(element.dataset.projectId, false)
		const row = detailsRow(element)
		if (row) {
			detailsByRow.delete(row)
			rowSizeObserver?.unobserve(row)
		}
	},
}

/** Sticks below an open card's header, which sets `--sticky-top`. */
const stickyRow =
	'[&>td]:sticky [&>td]:top-[var(--sticky-top,0px)] [&>td]:z-[5] [&>td]:bg-surface-3'

function rowClass(row: Row) {
	if (!expanded.value.has(row.id)) return 'hover:brightness-110'
	return detailsOnScreen.value.has(row.id) ? `!bg-surface-3 ${stickyRow}` : '!bg-surface-3'
}

type Row = FilterableProject & {
	flagNames: string[]
	/** Review issues, most severe first, marking those the flag in view targets. */
	reviewIssues: { id: string; title: string; severity: Severity; target: boolean }[]
}

const allRows = computed<Row[]>(() =>
	props.rows.map((result) => {
		const targets = props.detectsIssues
		const row = filterableProject(result, context, { ruleId: props.ruleId, targets })
		const label = row.label
		return {
			...row,
			flagNames: [...new Set(result.effective_flags.map((flag) => flag.name ?? flag.key))],
			reviewIssues: row.issues.map((issue) => ({
				...issue,
				title: issueTitles.get(issue.id) ?? issue.id,
				target: !!label && !!targets && isTargetIssue(label, issue.id, targets),
			})),
		}
	}),
)

const columns = computed<TableColumn[]>(() =>
	spacedColumns([
		{ key: 'project', label: 'Project', enableSorting: true },
		...(labelled.value ? [{ key: 'review', label: 'Review outcome', enableSorting: true }] : []),
		...(showDetection.value ? [{ key: 'detected', label: 'Detected', enableSorting: true }] : []),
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

const filterCategories = computed(() =>
	projectFilterCategories(allRows.value, { labelled: labelled.value, ruleFilter: !!props.ruleId }),
)

const filteredRows = computed(() => {
	const term = search.value.trim().toLowerCase()
	return allRows.value.filter(
		(row) =>
			(!term ||
				row.result.project.title.toLowerCase().includes(term) ||
				row.result.project.slug?.toLowerCase().includes(term) ||
				row.id.toLowerCase().includes(term)) &&
			matchesProjectFilters(row, selectedFilters.value),
	)
})

type SortValue = string | number | boolean | readonly number[] | null | undefined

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
			return row.label?.issue_ids ? [issueSeverityRank(row), row.issues.length] : undefined
		case 'match':
			return row.match ? matchOrder.indexOf(row.match) : undefined
		case 'detected':
			return row.detection ? detectionOrder.indexOf(row.detection) : undefined
		default:
			return undefined
	}
}

/** How severe the review's worst issue is, higher for more severe; 0 without issues. */
function issueSeverityRank(row: Row) {
	const highest = row.issues[0]?.severity
	return highest ? severityOrder.length - severityOrder.indexOf(highest) : 0
}

function isTuple(value: SortValue): value is readonly number[] {
	return Array.isArray(value)
}

/** Compares number lists element by element, so earlier elements take priority. */
function compareTuples(a: readonly number[], b: readonly number[]) {
	for (let index = 0; index < Math.max(a.length, b.length); index++) {
		const difference = (a[index] ?? 0) - (b[index] ?? 0)
		if (difference) return difference
	}
	return 0
}

/** Orders values ascending, keeping missing values last whichever way the column is sorted. */
function compareValues(a: SortValue, b: SortValue, direction: number) {
	const missingA = a === null || a === undefined
	const missingB = b === null || b === undefined
	if (missingA || missingB) return Number(missingA) - Number(missingB)
	const difference =
		typeof a === 'string' && typeof b === 'string'
			? a.localeCompare(b, 'en')
			: isTuple(a) && isTuple(b)
				? compareTuples(a, b)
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

const pageCount = computed(() => Math.ceil(sortedRows.value.length / props.pageSize))
const pageOffset = computed(() => (page.value - 1) * props.pageSize)
watch(pageCount, (count) => (page.value = Math.min(page.value, Math.max(1, count))))
const tableRows = computed(() =>
	sortedRows.value.slice(pageOffset.value, pageOffset.value + props.pageSize),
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
