<template>
	<section
		class="universal-card flex flex-col !p-0 text-sm"
		aria-labelledby="recorded-issues-heading"
	>
		<div class="flex flex-wrap items-center justify-between">
			<button
				type="button"
				class="flex min-w-0 grow items-center gap-2 self-stretch p-[var(--spacing-card-bg)] text-left"
				:aria-expanded="open"
				aria-controls="recorded-issues-content"
				@click="open = !open"
			>
				<ChevronRightIcon
					class="size-5 shrink-0 transition-transform"
					:class="{ 'rotate-90': open }"
					aria-hidden="true"
				/>
				<h3 id="recorded-issues-heading" class="m-0 text-lg font-semibold text-contrast">
					Recorded issues
				</h3>
				<span class="text-secondary">{{ allIssues.length.toLocaleString('en-US') }}</span>
			</button>
			<Input
				v-if="open"
				v-model="search"
				:icon="SearchIcon"
				type="search"
				aria-label="Search recorded issues"
				placeholder="Search issues…"
				autocomplete="off"
				wrapper-class="mx-[var(--spacing-card-bg)] mb-[var(--spacing-card-bg)] w-full sm:mb-0 sm:w-96"
				clearable
			/>
		</div>

		<div
			v-if="open"
			id="recorded-issues-content"
			class="flex max-h-[70vh] flex-col gap-4 overflow-y-auto px-[var(--spacing-card-bg)] pb-[var(--spacing-card-bg)]"
		>
			<p class="m-0 text-secondary">
				For the projects with each issue, the top bar shows what moderators did and the bottom bar
				what the rules would do. <span class="font-medium text-red">Let through</span> counts the
				projects the rules would treat more leniently than moderators did: rejected or withheld
				projects they would approve, and rejected projects they would only withhold. Issues with the
				highest share let through come first; those with fewer than 10 rejected or withheld projects
				go last. Projects that errored are left out.
			</p>

			<p v-if="!issues.length" class="m-0 text-secondary">
				{{ search ? 'No recorded issues match your search.' : 'No recorded issues in this run.' }}
			</p>

			<ul v-else class="m-0 flex list-none flex-col gap-2 p-0">
				<li
					v-for="issue in issues"
					:key="issue.id"
					class="w-full overflow-clip rounded-xl border border-solid border-surface-5 bg-surface-2"
				>
					<table class="w-full border-collapse text-left">
						<thead class="sticky top-0 z-10 bg-surface-2">
							<tr>
								<td colspan="6" class="p-0">
									<button
										type="button"
										class="flex !w-full items-center justify-between gap-4 px-3 py-2.5 text-left"
										:aria-expanded="expanded.has(issue.id)"
										@click="toggle(issue.id, $event)"
									>
										<span class="flex min-h-6 min-w-0 grow items-center gap-2">
											<ChevronRightIcon
												class="size-4 shrink-0 transition-transform"
												:class="{ 'rotate-90': expanded.has(issue.id) }"
												aria-hidden="true"
											/>
											<span class="truncate font-medium text-contrast">{{ issue.title }}</span>
											<code class="truncate text-xs text-secondary">{{ issue.id }}</code>
										</span>
										<span class="flex shrink-0 items-center gap-4 text-secondary">
											<span class="w-24 text-right tabular-nums">
												{{ plural(issue.projects.length, 'project') }}
											</span>
											<span class="hidden w-64 flex-col gap-1 sm:flex">
												<span
													v-for="bar in issue.bars"
													:key="bar.label"
													class="flex items-center gap-2"
												>
													<span class="w-12 text-xs">{{ bar.label }}</span>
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
												class="w-40 text-right tabular-nums"
												:class="issue.letThrough ? 'text-red' : 'text-secondary'"
											>
												{{ issue.letThrough.toLocaleString('en-US') }} let through
												<template v-if="issue.restricted">
													({{ Math.round(letThroughRate(issue) * 100) }}%)
												</template>
											</span>
										</span>
									</button>
								</td>
							</tr>
							<tr
								v-if="expanded.has(issue.id)"
								class="text-secondary [&_th]:shadow-[inset_0_-1px_0_var(--surface-5)]"
							>
								<th scope="col" class="px-3 py-2 font-medium">Project</th>
								<th scope="col" class="px-3 py-2 font-medium">Review outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">Rules outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">All review issues</th>
								<th scope="col" class="px-3 py-2 font-medium">Flags</th>
								<th scope="col" class="px-3 py-2"><span class="sr-only">Open</span></th>
							</tr>
						</thead>
						<tbody v-if="expanded.has(issue.id)">
							<tr
								v-for="project in issue.projects"
								:key="project.id"
								class="border-0 border-t border-solid border-surface-5 [&>td]:align-top"
							>
								<td class="px-3 py-2">
									<a
										:href="`/project/${encodeURIComponent(project.id)}`"
										target="_blank"
										rel="noopener noreferrer"
										class="text-contrast no-underline hover:underline"
									>
										{{ project.title }}
									</a>
								</td>
								<td class="px-3 py-2">
									<OutcomeBadge :outcome="project.review" />
								</td>
								<td class="px-3 py-2">
									<span class="flex flex-col items-start gap-1">
										<OutcomeBadge v-if="project.outcome" :outcome="project.outcome" />
										<span v-else class="text-secondary">Errored</span>
										<span v-if="project.letThrough" class="font-medium text-red">Let through</span>
										<span v-if="project.wronglyWithheld" class="font-medium text-orange">
											Incorrectly withheld
										</span>
									</span>
								</td>
								<td class="px-3 py-2 text-secondary">
									<ul v-if="project.issues.length" class="m-0 list-disc pl-4">
										<li v-for="title in project.issues" :key="title">{{ title }}</li>
									</ul>
									<template v-else>—</template>
								</td>
								<td class="px-3 py-2 text-secondary">
									<ul v-if="project.flags.length" class="m-0 list-disc pl-4">
										<li v-for="flag in project.flags" :key="flag">{{ flag }}</li>
									</ul>
									<template v-else>—</template>
								</td>
								<td class="px-3 py-2 text-right">
									<ButtonLink
										:href="`/moderation/project-review?project=${encodeURIComponent(project.id)}`"
										target="_blank"
										type="quiet"
										color="orange"
										size="sm"
									>
										<ScaleIcon aria-hidden="true" />
										Modview
									</ButtonLink>
								</td>
							</tr>
						</tbody>
					</table>
				</li>
			</ul>
		</div>
	</section>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { ChevronRightIcon, ScaleIcon, SearchIcon } from '@modrinth/assets'
import { ButtonLink, Input } from '@modrinth/ui'

import { issueTitles } from './issue-titles'
import type { ReviewLabel } from './local-run'
import OutcomeBadge from './outcome-badge.vue'
import { outcomeStyles } from './tuning/outcome-styles'
import { type TuningOutcome, tuningOutcomes } from './tuning/resolve-checks'

type Review = ReviewLabel['review_outcome']

const props = defineProps<{
	labels: ReadonlyMap<string, ReviewLabel>
	/** Preview outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ReadonlyMap<string, TuningOutcome | null>
	/** Results at the current thresholds, used for project titles and the flags that fire. */
	results: readonly ProjectFlagRunResult[] | undefined
}>()

const open = ref(false)
const search = ref('')
const expanded = ref(new Set<string>())

async function toggle(id: string, event: MouseEvent) {
	const button = event.currentTarget as HTMLButtonElement
	const next = new Set(expanded.value)
	const collapsing = next.delete(id)
	if (!collapsing) next.add(id)
	expanded.value = next

	if (collapsing) {
		await nextTick()
		button.scrollIntoView({ block: 'nearest' })
	}
}

function plural(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}

/** Whether the rules would deal with the project more leniently than moderators did: approving a rejected or withheld project, or only withholding a rejected one. */
function isLetThrough(review: Review, outcome: TuningOutcome | null) {
	if (review === 'rejected') return outcome === 'approved' || outcome === 'withhold'
	if (review === 'withheld') return outcome === 'approved'
	return false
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
	outcomes: readonly TuningOutcome[],
	describe: (count: number, outcome: TuningOutcome) => string,
) {
	const counts = new Map<TuningOutcome, number>()
	for (const outcome of outcomes) counts.set(outcome, (counts.get(outcome) ?? 0) + 1)
	const segments = tuningOutcomes
		.filter((outcome) => counts.has(outcome))
		.map((outcome) => {
			const count = counts.get(outcome)!
			return {
				outcome,
				count,
				share: (count / outcomes.length) * 100,
				color: outcomeStyles[outcome].fill,
				tooltip: describe(count, outcome),
			}
		})
	const summary = segments.length
		? `${label}: ${segments.map(({ count, outcome }) => describe(count, outcome)).join(', ')}`
		: `${label}: no projects with a prediction`
	return { label, segments, summary }
}

const resultsById = computed(
	() => new Map((props.results ?? []).map((row) => [row.project.id, row])),
)

const allIssues = computed(() => {
	const byIssue = new Map<string, string[]>()
	for (const [id, label] of props.labels) {
		for (const issue of label.issue_ids ?? []) {
			const ids = byIssue.get(issue) ?? []
			ids.push(id)
			byIssue.set(issue, ids)
		}
	}
	return [...byIssue].map(([issue, ids]) => {
		const projects = ids.map((id) => {
			const row = resultsById.value.get(id)
			const label = props.labels.get(id)!
			const review = label.review_outcome
			const outcome = props.outcomes.get(id) ?? null
			return {
				id,
				title: row?.project.title ?? id,
				review,
				outcome,
				letThrough: isLetThrough(review, outcome),
				wronglyWithheld: review === 'approved' && outcome === 'withhold',
				issues: (label.issue_ids ?? []).map((other) => issueTitles.get(other) ?? other),
				flags: [...new Set(row?.effective_flags.map((flag) => flag.name ?? flag.key))],
			}
		})
		const predicted = projects.filter((project) => project.outcome !== null)
		const letThrough = projects.filter((project) => project.letThrough).length
		const restricted = predicted.filter((project) => project.review !== 'approved').length
		return {
			id: issue,
			title: issueTitles.get(issue) ?? issue,
			projects: projects.sort((a, b) => Number(b.letThrough) - Number(a.letThrough)),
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
			letThrough,
			restricted,
			letThroughTooltip: restricted
				? `${letThrough.toLocaleString('en-US')} of the ${plural(restricted, 'project')} moderators rejected or withheld for this issue`
				: 'No rejected or withheld projects with a prediction',
		}
	})
})

/** Fewer rejected or withheld projects than this are too few for an issue's let-through rate to rank it. */
const MIN_RATE_SAMPLE = 10

function letThroughRate(issue: { letThrough: number; restricted: number }) {
	return issue.restricted ? issue.letThrough / issue.restricted : 0
}

/** Ranks issues by let-through rate, since it holds up better than the count when the sample over-represents some issues. Issues with too few projects to judge go last. */
function compareIssues(a: (typeof allIssues.value)[number], b: (typeof allIssues.value)[number]) {
	return (
		Number(b.restricted >= MIN_RATE_SAMPLE) - Number(a.restricted >= MIN_RATE_SAMPLE) ||
		letThroughRate(b) - letThroughRate(a) ||
		b.letThrough - a.letThrough ||
		a.id.localeCompare(b.id, 'en')
	)
}

const issues = computed(() => {
	const term = search.value.trim().toLowerCase()
	return allIssues.value
		.filter(
			(issue) =>
				!term || issue.id.toLowerCase().includes(term) || issue.title.toLowerCase().includes(term),
		)
		.sort(compareIssues)
})
</script>
