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
					class="overflow-hidden rounded-xl border border-solid border-surface-5 bg-surface-2"
				>
					<div class="flex flex-wrap items-center gap-3 px-3 py-2.5">
						<button
							type="button"
							class="flex min-w-0 grow items-center gap-2 text-left"
							:aria-expanded="expanded.has(issue.id)"
							@click="toggle(issue.id)"
						>
							<ChevronRightIcon
								class="size-4 shrink-0 transition-transform"
								:class="{ 'rotate-90': expanded.has(issue.id) }"
								aria-hidden="true"
							/>
							<span class="flex min-w-0 grow items-baseline gap-2">
								<span class="truncate font-medium text-contrast">{{ issue.title }}</span>
								<code class="truncate text-xs text-secondary">{{ issue.id }}</code>
							</span>
							<span class="ml-auto flex shrink-0 flex-wrap items-center gap-2 text-secondary">
								{{ plural(issue.projects.length, 'project') }}
								<span
									v-for="entry in issue.reviews"
									:key="entry.review"
									:class="outcomeStyles[reviewStyle[entry.review]].badge"
									class="rounded-full px-2 tabular-nums"
								>
									<span class="capitalize">{{ entry.review }}</span>
									· {{ entry.count.toLocaleString('en-US') }}
								</span>
								<span v-if="issue.misses" class="text-red">
									{{ issue.misses.toLocaleString('en-US') }} disagree
								</span>
							</span>
						</button>
					</div>
					<table v-if="expanded.has(issue.id)" class="w-full border-collapse text-left">
						<thead class="text-secondary">
							<tr>
								<th scope="col" class="px-3 py-2 font-medium">Project</th>
								<th scope="col" class="px-3 py-2 font-medium">Review outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">Rules outcome</th>
								<th scope="col" class="px-3 py-2 font-medium">Prediction matches actual</th>
								<th scope="col" class="px-3 py-2 font-medium">Flags</th>
								<th scope="col" class="px-3 py-2"><span class="sr-only">Open</span></th>
							</tr>
						</thead>
						<tbody>
							<tr
								v-for="project in issue.projects"
								:key="project.id"
								class="border-0 border-t border-solid border-surface-5"
							>
								<td class="px-3 py-2 text-contrast">{{ project.title }}</td>
								<td class="px-3 py-2">
									<span
										:class="outcomeStyles[reviewStyle[project.review]].badge"
										class="rounded-full px-2 capitalize"
									>
										{{ project.review }}
									</span>
								</td>
								<td class="px-3 py-2">
									<span
										v-if="project.outcome"
										:class="outcomeStyles[project.outcome].badge"
										class="rounded-full px-2"
									>
										{{ tuningOutcomeLabels[project.outcome] }}
									</span>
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
								<td class="px-3 py-2 text-secondary">{{ project.flags || '—' }}</td>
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
import { outcomeStyles } from './tuning/outcome-styles'
import type { TuningOutcome } from './tuning/resolve-checks'
import { tuningOutcomeLabels } from './tuning/run-preview'

const props = defineProps<{
	labels: ReadonlyMap<string, ReviewLabel>
	/** Preview outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ReadonlyMap<string, TuningOutcome | null>
	/** Results at the current thresholds, used for project titles and the flags that fire. */
	results: readonly ProjectFlagRunResult[] | undefined
}>()

const open = ref(false)
/** Badge style for each recorded review, borrowed from the matching rule outcome. */
const reviewStyle = {
	approved: 'approved',
	rejected: 'reject',
	withheld: 'withhold',
} as const satisfies Record<ReviewLabel['review_outcome'], TuningOutcome>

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
			const review = props.labels.get(id)!.review_outcome
			const outcome = props.outcomes.get(id) ?? null
			const flags = [...new Set(row?.effective_flags.map((flag) => flag.name ?? flag.key))]
			return {
				id,
				title: row?.project.title ?? id,
				review,
				outcome,
				agrees: outcome !== null && (review === 'approved') === (outcome === 'approved'),
				flags: flags.join(', '),
			}
		})
		const reviews = new Map<ReviewLabel['review_outcome'], number>()
		for (const { review } of projects) reviews.set(review, (reviews.get(review) ?? 0) + 1)
		return {
			id: issue,
			title: issueTitles.get(issue) ?? issue,
			projects: projects.sort((a, b) => Number(a.agrees) - Number(b.agrees)),
			misses: projects.filter((project) => project.outcome && !project.agrees).length,
			reviews: [...reviews].map(([review, count]) => ({ review, count })),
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
