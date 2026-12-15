import type { DetectedIssue, ProjectFlagRunResult } from '@modrinth/api-client'
import { CheckIcon, XIcon } from '@modrinth/assets'
import type { ComboboxOption, DropdownFilterBarCategory } from '@modrinth/ui'
import type { Component, Ref } from 'vue'
import type { LocationQuery } from 'vue-router'

import { type Detection, detection } from '../issue-detection'
import {
	reviewIssueSeverities,
	type Severity,
	severityLabels,
	severityOrder,
} from '../issue-severity'
import { issueTitles } from '../issue-titles'
import type { ReviewLabel } from '../local-run'
import { type ReviewMatch, reviewMatch } from '../review-correctness'
import { type TuningOutcome, tuningOutcomes } from '../tuning/resolve-checks'
import { tuningOutcomeLabels } from '../tuning/run-preview'
import {
	type RuleResult,
	ruleResult,
	ruleResultLabels,
	ruleResults,
	type RunResultsContext,
} from './context'

export const reviewLabels: Record<ReviewLabel['review_outcome'], string> = {
	rejected: 'Rejected',
	withheld: 'Withheld',
	approved: 'Approved',
}
export const reviewOrder = Object.keys(reviewLabels) as ReviewLabel['review_outcome'][]

export type ReviewFilter = ReviewLabel['review_outcome'] | 'all'

export const reviewFilterOptions: ComboboxOption<ReviewFilter>[] = [
	{ value: 'all', label: 'All reviews' },
	...reviewOrder.map((value) => ({ value, label: `Review: ${reviewLabels[value]}` })),
]

/** The review outcome picked in the Rules and Flags tabs, stored as the same `review` filter the Projects tab uses. */
export function reviewFilterModel(filters: Ref<ProjectFilters>) {
	return computed<ReviewFilter>({
		get: () => reviewOrder.find((review) => review === filters.value.review?.[0]) ?? 'all',
		set: (value) => {
			const { review: _, ...rest } = filters.value
			filters.value = value === 'all' ? rest : { ...rest, review: [value] }
		},
	})
}

/** Rows whose recorded review matches the filter; every row for 'all'. */
export function rowsWithReview(
	rows: readonly ProjectFlagRunResult[],
	labels: ReadonlyMap<string, ReviewLabel>,
	review: ReviewFilter,
) {
	return review === 'all'
		? rows
		: rows.filter((row) => labels.get(row.project.id)?.review_outcome === review)
}

export const matchStyles: Record<ReviewMatch, { label: string; icon: Component; class: string }> = {
	let_through: { label: 'Let through', icon: XIcon, class: 'text-red' },
	too_strict: { label: 'Too strict', icon: XIcon, class: 'text-orange' },
	matches: { label: 'Matches', icon: CheckIcon, class: 'text-green' },
}
export const matchOrder = Object.keys(matchStyles) as ReviewMatch[]

export const detectionLabels: Record<Detection, string> = {
	detected: 'Detected',
	off_target: 'Missed (other issues)',
	clean: 'False positive (approved)',
	unknown: 'Unknown',
}
export const detectionOrder = Object.keys(detectionLabels) as Detection[]
export const detectionStyles: Record<
	Detection,
	{ tooltip: string; icon?: Component; text?: string; class: string }
> = {
	detected: {
		tooltip: 'The review has an issue this flag targets',
		icon: CheckIcon,
		class: 'text-green',
	},
	off_target: {
		tooltip: 'The review has other issues, but none this flag targets',
		icon: XIcon,
		class: 'text-red',
	},
	clean: { tooltip: 'Approved with no issues', text: '—', class: 'text-secondary' },
	unknown: {
		tooltip: "The review's issues couldn't all be identified",
		text: '?',
		class: 'text-secondary',
	},
}
/** Detections the project filters offer; unknown reviews are left out, as they are of precision and recall. */
const detectionFilters = detectionOrder.filter((value) => value !== 'unknown')

/** A project result with everything the project filters match on. */
export type FilterableProject = {
	id: string
	result: ProjectFlagRunResult
	label: ReviewLabel | undefined
	outcome: TuningOutcome | null
	original: TuningOutcome | null | undefined
	match: ReviewMatch | null
	/** How the review compares with the issues the flag in view targets; null without a review or targets. */
	detection: Detection | null
	/** The review's issues, most severe first. */
	issues: { id: string; severity: Severity }[]
	flagKeys: Set<string>
	ruleResult: RuleResult | undefined
}

export type ProjectFilters = Record<string, string[]>

const FILTER_QUERY_PREFIX = 'filter_'

/** Selected filters stored in a URL query, as one repeated `filter_<category>` key per category. */
export function filtersFromQuery(query: LocationQuery): ProjectFilters {
	const filters: ProjectFilters = {}
	for (const [key, value] of Object.entries(query)) {
		if (!key.startsWith(FILTER_QUERY_PREFIX)) continue
		const values = (Array.isArray(value) ? value : [value]).filter(
			(item): item is string => typeof item === 'string' && item !== '',
		)
		if (values.length) filters[key.slice(FILTER_QUERY_PREFIX.length)] = values
	}
	return filters
}

export function filtersToQuery(filters: ProjectFilters): LocationQuery {
	return Object.fromEntries(
		Object.entries(filters)
			.filter(([, values]) => values.length)
			.map(([key, values]) => [`${FILTER_QUERY_PREFIX}${key}`, values]),
	)
}

export function withoutFilterQuery(query: LocationQuery): LocationQuery {
	return Object.fromEntries(
		Object.entries(query).filter(([key]) => !key.startsWith(FILTER_QUERY_PREFIX)),
	)
}

export function sameFilters(a: ProjectFilters, b: ProjectFilters) {
	const keys = Object.keys(a)
	return (
		keys.length === Object.keys(b).length &&
		keys.every(
			(key) => a[key].length === b[key]?.length && a[key].every((value, i) => value === b[key][i]),
		)
	)
}

export function filterableProject(
	result: ProjectFlagRunResult,
	{
		labels,
		outcomes,
		originalOutcomes,
	}: Pick<RunResultsContext, 'labels' | 'outcomes' | 'originalOutcomes'>,
	{ ruleId, targets }: { ruleId?: string; targets?: readonly DetectedIssue[] } = {},
): FilterableProject {
	const id = result.project.id
	const label = labels.value.get(id)
	const outcome = outcomes.value.get(id) ?? null
	return {
		id,
		result,
		label,
		outcome,
		original: originalOutcomes.value?.get(id),
		match: label ? reviewMatch(label.review_outcome, outcome) : null,
		detection: label && targets?.length ? detection(label, targets) : null,
		issues: label ? reviewIssueSeverities(label) : [],
		flagKeys: new Set(result.effective_flags.map((flag) => flag.key)),
		ruleResult: ruleId ? ruleResult(result, ruleId) : undefined,
	}
}

/** Options matching the most projects first, then by name. */
function countOptions(counts: Map<string, number>, label: (value: string) => string) {
	return [...counts]
		.map(([value, count]) => ({ value, name: label(value), count }))
		.sort((a, b) => b.count - a.count || a.name.localeCompare(b.name, 'en'))
		.map(({ value, name, count }) => ({
			value,
			label: `${name} (${count.toLocaleString('en-US')})`,
		}))
}

/** Options in a fixed order, each labelled with how many projects it matches; options matching none are left out. */
function orderedOptions<T extends string>(
	values: readonly T[],
	labels: Record<T, string>,
	count: (value: T) => number,
) {
	return values.flatMap((value) => {
		const total = count(value)
		return total ? [{ value, label: `${labels[value]} (${total.toLocaleString('en-US')})` }] : []
	})
}

function tally<T>(
	rows: readonly FilterableProject[],
	values: (row: FilterableProject) => Iterable<T>,
) {
	const counts = new Map<T, number>()
	for (const row of rows)
		for (const value of values(row)) counts.set(value, (counts.get(value) ?? 0) + 1)
	return counts
}

/** Filter menu categories for these projects, each option counting the projects it matches. */
export function projectFilterCategories(
	rows: readonly FilterableProject[],
	{ labelled, ruleFilter }: { labelled: boolean; ruleFilter: boolean },
): DropdownFilterBarCategory[] {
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
			options: orderedOptions(
				tuningOutcomes,
				tuningOutcomeLabels,
				(outcome) => rows.filter((row) => row.outcome === outcome).length,
			),
		},
	]
	if (labelled) {
		categories.push(
			{
				key: 'review',
				label: 'Review outcome',
				options: orderedOptions(
					reviewOrder,
					reviewLabels,
					(review) => rows.filter((row) => row.label?.review_outcome === review).length,
				),
			},
			{
				key: 'severity',
				label: 'Issue severity',
				options: orderedOptions(
					severityOrder,
					severityLabels,
					(severity) => rows.filter((row) => hasSeverity(row, severity)).length,
				),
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
			{
				key: 'detected',
				label: 'Detected',
				options: orderedOptions(
					detectionFilters,
					detectionLabels,
					(value) => rows.filter((row) => row.detection === value).length,
				),
			},
		)
	}
	if (ruleFilter) {
		categories.unshift({
			key: 'rule',
			label: 'This rule',
			options: orderedOptions(
				ruleResults,
				ruleResultLabels,
				(result) => rows.filter((row) => row.ruleResult === result).length,
			),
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
}

function hasSeverity(row: FilterableProject, severity: string) {
	return row.issues.some((issue) => issue.severity === severity)
}

const matchers: Record<string, (row: FilterableProject, value: string) => boolean> = {
	flagged: (row, value) =>
		value === 'error'
			? row.result.error !== null
			: row.result.error === null && (value === 'yes') === row.flagKeys.size > 0,
	flag: (row, value) => row.flagKeys.has(value),
	rule: (row, value) => row.ruleResult === value,
	outcome: (row, value) => row.outcome === value,
	review: (row, value) => row.label?.review_outcome === value,
	issue: (row, value) => row.label?.issue_ids?.includes(value) ?? false,
	severity: hasSeverity,
	detected: (row, value) => row.detection === value,
	compare: (row, value) => {
		if (value === 'changed') return row.original !== undefined && row.original !== row.outcome
		return row.match === value
	},
}

/** Whether the project matches one of the selected options in every category with a selection. */
export function matchesProjectFilters(row: FilterableProject, filters: ProjectFilters) {
	return Object.entries(filters).every(
		([key, values]) => !values.length || values.some((value) => matchers[key]?.(row, value)),
	)
}
