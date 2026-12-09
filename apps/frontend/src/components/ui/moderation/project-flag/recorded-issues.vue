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
			<p v-if="!issues.length" class="m-0 text-secondary">
				{{ search ? 'No recorded issues match your search.' : 'No recorded issues in this run.' }}
			</p>

			<ul v-else class="m-0 flex list-none flex-col gap-2 p-0">
				<li
					v-for="issue in issues"
					:key="issue.id"
					class="w-full overflow-clip rounded-xl border border-solid border-surface-5 bg-surface-2"
				>
					<button
						type="button"
						class="flex !w-full items-start justify-between gap-3 px-3 py-2.5 text-left"
						:aria-expanded="expanded.has(issue.id)"
						@click="toggle(issue.id)"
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
						<span
							class="ml-auto flex shrink-0 flex-wrap items-center justify-end gap-2 text-secondary"
						>
							{{ plural(issue.projects.length, 'project') }}
							<OutcomeBadge
								v-for="entry in issue.reviews"
								:key="entry.outcome"
								:outcome="entry.outcome"
							>
								<span class="tabular-nums">{{ entry.count.toLocaleString('en-US') }}</span>
								<span class="mx-0.5 h-3.5 w-px bg-surface-5" aria-hidden="true" />
								<span
									v-if="entry.evaluated"
									class="inline-flex items-center gap-0.5"
									:class="accuracyColor(entry.correct / entry.evaluated)"
									:title="`Rules got ${entry.correct.toLocaleString('en-US')} of ${entry.evaluated.toLocaleString('en-US')} predictions right`"
								>
									<CheckIcon class="size-3.5" aria-hidden="true" />
									<span class="tabular-nums">{{ formatPercent(entry.correct / entry.evaluated) }}</span>
									<span class="sr-only">predicted correctly</span>
								</span>
								<span v-else class="text-secondary">No predictions</span>
							</OutcomeBadge>
						</span>
					</button>
					<table v-if="expanded.has(issue.id)" class="w-full border-collapse text-left">
						<thead
							class="text-secondary [&_th]:sticky [&_th]:top-0 [&_th]:z-10 [&_th]:bg-surface-2 [&_th]:shadow-[inset_0_-1px_0_var(--surface-5)]"
						>
							<tr>
								<th scope="col" class="px-3 py-2 font-medium">Project</th>
								<th scope="col" class="px-3 py-2 font-medium">Review outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">Rules outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">Prediction matches actual</th>
								<th scope="col" class="px-3 py-2 font-medium">All review issues</th>
								<th scope="col" class="px-3 py-2 font-medium">Flags</th>
								<th scope="col" class="px-3 py-2"><span class="sr-only">Open</span></th>
							</tr>
						</thead>
						<tbody>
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
									<OutcomeBadge v-if="project.outcome" :outcome="project.outcome" />
									<span v-else class="text-secondary">Errored</span>
								</td>
								<td class="px-3 py-2">
									<span
										v-if="project.outcome"
										class="inline-flex items-center gap-1"
										:class="project.agrees ? 'text-green' : 'text-red'"
									>
										<CheckIcon v-if="project.agrees" class="size-4" aria-label="Match" />
										<XIcon v-else class="size-4" aria-label="Mismatch" />
									</span>
									<span v-else class="text-secondary">—</span>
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
import { CheckIcon, ChevronRightIcon, ScaleIcon, SearchIcon, XIcon } from '@modrinth/assets'
import { ButtonLink, Input } from '@modrinth/ui'

import { issueTitles } from './issue-titles'
import type { ReviewLabel } from './local-run'
import OutcomeBadge from './outcome-badge.vue'
import { isCorrect } from './review-correctness'
import type { TuningOutcome } from './tuning/resolve-checks'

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

function toggle(id: string) {
	const next = new Set(expanded.value)
	if (!next.delete(id)) next.add(id)
	expanded.value = next
}

function plural(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}

function formatPercent(ratio: number) {
	return `${Math.round(ratio * 100)}%`
}

function accuracyColor(ratio: number) {
	if (ratio < 0.5) return 'text-red'
	if (ratio < 0.75) return 'text-orange'
	return 'text-green'
}

/** Project and prediction counts per review outcome, most common first. */
function reviewTally(
	projects: readonly { review: Review; outcome: TuningOutcome | null; agrees: boolean }[],
) {
	const counts = new Map<Review, { count: number; evaluated: number; correct: number }>()
	for (const { review, outcome, agrees } of projects) {
		const entry = counts.get(review) ?? { count: 0, evaluated: 0, correct: 0 }
		entry.count += 1
		if (outcome !== null) entry.evaluated += 1
		if (agrees) entry.correct += 1
		counts.set(review, entry)
	}
	return [...counts]
		.map(([outcome, entry]) => ({ outcome, ...entry }))
		.sort((a, b) => b.count - a.count)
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
			const flags = [...new Set(row?.effective_flags.map((flag) => flag.name ?? flag.key))]
			return {
				id,
				title: row?.project.title ?? id,
				review,
				outcome,
				agrees: isCorrect(review, outcome),
				issues: (label.issue_ids ?? []).map((other) => issueTitles.get(other) ?? other),
				flags,
			}
		})
		return {
			id: issue,
			title: issueTitles.get(issue) ?? issue,
			projects: projects.sort((a, b) => Number(a.agrees) - Number(b.agrees)),
			reviews: reviewTally(projects),
		}
	})
})

const issues = computed(() => {
	const term = search.value.trim().toLowerCase()
	return allIssues.value
		.filter(
			(issue) =>
				!term || issue.id.toLowerCase().includes(term) || issue.title.toLowerCase().includes(term),
		)
		.sort((a, b) => b.projects.length - a.projects.length || a.id.localeCompare(b.id, 'en'))
})
</script>
