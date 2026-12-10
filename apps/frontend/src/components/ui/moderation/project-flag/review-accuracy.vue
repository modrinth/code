<template>
	<section
		class="universal-card flex flex-col gap-5 text-sm"
		aria-labelledby="review-accuracy-heading"
	>
		<div class="flex flex-wrap items-baseline justify-between gap-2">
			<h3 id="review-accuracy-heading" class="m-0 text-lg font-semibold text-contrast">
				Rule accuracy vs recorded reviews
			</h3>
			<button
				v-if="errored.length"
				type="button"
				class="text-secondary hover:underline"
				@click="emit('showProjects', errored, 'Projects with no prediction')"
			>
				{{ plural(errored.length, 'project') }} errored, not counted
			</button>
		</div>

		<div class="flex flex-col gap-3">
			<div
				v-for="row in rows"
				:key="row.review"
				class="grid grid-cols-[5rem_minmax(0,1fr)_14rem] items-center gap-3"
			>
				<span class="font-medium text-contrast">{{ row.label }}</span>
				<div class="flex min-w-0 flex-col gap-1.5">
					<div
						class="flex h-2.5 overflow-hidden rounded-full bg-surface-4"
						role="img"
						:aria-label="row.summary"
					>
						<div
							v-for="segment in row.segments"
							:key="segment.outcome"
							:style="{ width: `${segment.share}%`, backgroundColor: segment.color }"
							:title="`${segment.label}: ${segment.count.toLocaleString('en-US')}`"
						/>
					</div>
					<SegmentLabels :segments="row.segments" class="text-xs tabular-nums text-secondary">
						<template #default="{ segment }">
							<span v-tooltip="segment.label" class="flex items-center gap-1">
								<CheckIcon
									v-if="segment.matches"
									class="size-3.5 shrink-0 text-green"
									aria-label="Agrees with review"
								/>
								<XIcon
									v-else
									class="size-3.5 shrink-0 text-red"
									aria-label="Disagrees with review"
								/>
								{{ segment.count.toLocaleString('en-US') }} ({{ Math.round(segment.share) }}%)
							</span>
						</template>
					</SegmentLabels>
				</div>
				<div class="flex flex-col">
					<span class="flex items-center gap-1.5">
						<span class="font-semibold tabular-nums text-contrast">{{ row.percent }}%</span>
						{{ row.goal }}
					</span>
					<button
						v-if="row.misses.length"
						type="button"
						class="w-fit text-left text-secondary hover:underline"
						@click="emit('showProjects', row.misses, row.focusLabel)"
					>
						{{ row.missLabel }}
					</button>
				</div>
			</div>
		</div>

		<ul class="m-0 flex flex-wrap gap-4 p-0 text-secondary" aria-label="Legend">
			<li v-for="outcome in outcomeOptions" :key="outcome.value" class="flex items-center gap-1.5">
				<span
					class="size-3 rounded-sm"
					:style="{ backgroundColor: outcome.color }"
					aria-hidden="true"
				/>
				{{ outcome.label }}
			</li>
		</ul>
	</section>
</template>

<script setup lang="ts">
import { CheckIcon, XIcon } from '@modrinth/assets'

import type { ReviewLabel } from './local-run'
import { correctOutcomes } from './review-correctness'
import SegmentLabels from './segment-labels.vue'
import { outcomeStyles } from './tuning/outcome-styles'
import { type TuningOutcome as Outcome, tuningOutcomes } from './tuning/resolve-checks'
import { tuningOutcomeLabels } from './tuning/run-preview'

type Review = ReviewLabel['review_outcome']

const props = defineProps<{
	labels: ReadonlyMap<string, ReviewLabel>
	/** Preview outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ReadonlyMap<string, Outcome | null>
}>()

const emit = defineEmits<{ showProjects: [ids: string[], label: string] }>()

const outcomeOptions = tuningOutcomes.map((value) => ({
	value,
	label: tuningOutcomeLabels[value],
	color: outcomeStyles[value].fill,
}))

const reviews: { review: Review; label: string; correct: readonly Outcome[]; goal: string }[] = [
	{
		review: 'rejected',
		label: 'Rejected',
		correct: correctOutcomes.rejected,
		goal: 'rejected or sent to manual review',
	},
	{ review: 'withheld', label: 'Withheld', correct: correctOutcomes.withheld, goal: 'held' },
	{ review: 'approved', label: 'Approved', correct: correctOutcomes.approved, goal: 'approved' },
]

function plural(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}

function percent(part: number, total: number) {
	return total ? Math.round((part / total) * 100) : 0
}

const errored = computed(() =>
	[...props.labels.keys()].filter((id) => (props.outcomes.get(id) ?? null) === null),
)

const rows = computed(() =>
	reviews.flatMap(({ review, label, correct, goal }) => {
		const ids = [...props.labels].filter(([, value]) => value.review_outcome === review)
		if (!ids.length) return []
		const counts = Object.fromEntries(tuningOutcomes.map((outcome) => [outcome, 0])) as Record<
			Outcome,
			number
		>
		const misses: string[] = []
		for (const [id] of ids) {
			const outcome = props.outcomes.get(id) ?? null
			if (!outcome) continue
			counts[outcome]++
			if (!correct.includes(outcome)) misses.push(id)
		}
		const total = tuningOutcomes.reduce((sum, outcome) => sum + counts[outcome], 0)
		const value = percent(total - misses.length, total)
		const wrong = outcomeOptions.filter(
			(outcome) => !correct.includes(outcome.value) && counts[outcome.value],
		)
		const wrongText = wrong.map((outcome) => outcome.label.toLowerCase()).join(' or ')
		const wrongCounts = wrong
			.filter((outcome) => counts[outcome.value])
			.map(
				(outcome) =>
					`${counts[outcome.value].toLocaleString('en-US')} ${outcome.label.toLowerCase()}`,
			)
		return [
			{
				review,
				label,
				goal,
				percent: value,
				misses,
				missLabel: `${plural(misses.length, 'project')} would be ${wrongText}${wrongCounts.length > 1 ? ` (${wrongCounts.join(', ')})` : ''}`,
				focusLabel: `${label} projects that would be ${wrongText}`,
				summary: `${label}: ${value}% ${goal}, ${outcomeOptions
					.map((outcome) => `${counts[outcome.value]} ${outcome.label.toLowerCase()}`)
					.join(', ')}`,
				segments: outcomeOptions.map((outcome, index) => ({
					key: outcome.value,
					start: total
						? (outcomeOptions
								.slice(0, index)
								.reduce((sum, previous) => sum + counts[previous.value], 0) /
								total) *
							100
						: 0,
					outcome: outcome.value,
					label: outcome.label,
					color: outcome.color,
					count: counts[outcome.value],
					share: total ? (counts[outcome.value] / total) * 100 : 0,
					matches: correct.includes(outcome.value),
				})),
			},
		]
	}),
)
</script>
