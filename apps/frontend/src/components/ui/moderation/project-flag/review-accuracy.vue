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

		<div v-for="group in groups" :key="group.title" class="flex flex-col gap-3">
			<h4 class="m-0 font-semibold text-primary">{{ group.title }}</h4>
			<div
				v-for="row in group.rows"
				:key="row.review"
				class="grid grid-cols-[5rem_minmax(0,1fr)_14rem] items-center gap-3"
			>
				<span class="font-medium text-contrast">{{ row.label }}</span>
				<div
					class="flex h-2.5 overflow-hidden rounded-full bg-surface-4"
					role="img"
					:aria-label="row.summary"
				>
					<div
						v-for="segment in row.segments"
						:key="segment.outcome"
						:class="[segment.color, segment.matches ? '' : 'opacity-30']"
						:style="{ width: `${segment.share}%` }"
						:title="`${segment.label}: ${segment.count.toLocaleString('en-US')}`"
					/>
				</div>
				<div class="flex flex-col">
					<span class="flex items-center gap-1.5">
						<span class="font-semibold tabular-nums text-contrast">{{ row.percent }}%</span>
						{{ row.goal }}
						<span
							v-if="row.delta"
							class="rounded-full px-1.5 text-xs font-medium tabular-nums"
							:class="row.delta > 0 ? 'bg-highlight-green text-green' : 'bg-highlight-red text-red'"
						>
							{{ row.delta > 0 ? '+' : '' }}{{ row.delta }} pts
						</span>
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
			<li v-for="outcome in outcomes" :key="outcome.value" class="flex items-center gap-1.5">
				<span class="size-3 rounded-sm" :class="outcome.color" aria-hidden="true" />
				{{ outcome.label }}
			</li>
			<li class="list-none">Faded parts disagree with the recorded review.</li>
		</ul>
	</section>
</template>

<script setup lang="ts">
import type { ReviewLabel } from './local-run'
import type { TuningOutcome as Outcome } from './tuning/resolve-checks'

type Review = ReviewLabel['review_outcome']

const props = defineProps<{
	labels: ReadonlyMap<string, ReviewLabel>
	/** Preview outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ReadonlyMap<string, Outcome | null>
	/** Preview outcome per project at the run's recorded thresholds. */
	originalOutcomes: ReadonlyMap<string, Outcome | null>
}>()

const emit = defineEmits<{ showProjects: [ids: string[], label: string] }>()

const outcomes = [
	{ value: 'approved', label: 'Approved', color: 'bg-green' },
	{ value: 'manual_review', label: 'Manual review', color: 'bg-orange' },
	{ value: 'withheld', label: 'Withheld', color: 'bg-red' },
] as const

const reviews: { review: Review; label: string; wantsHold: boolean }[] = [
	{ review: 'rejected', label: 'Rejected', wantsHold: true },
	{ review: 'withheld', label: 'Withheld', wantsHold: true },
	{ review: 'approved', label: 'Approved', wantsHold: false },
]

function plural(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}

function percent(part: number, total: number) {
	return total ? Math.round((part / total) * 100) : 0
}

function matches(outcome: Outcome, wantsHold: boolean) {
	return wantsHold ? outcome !== 'approved' : outcome === 'approved'
}

const errored = computed(() =>
	[...props.labels.keys()].filter((id) => (props.outcomes.get(id) ?? null) === null),
)

const rows = computed(() =>
	reviews.flatMap(({ review, label, wantsHold }) => {
		const ids = [...props.labels].filter(([, value]) => value.review_outcome === review)
		if (!ids.length) return []
		const counts = { approved: 0, manual_review: 0, withheld: 0 }
		const misses: string[] = []
		let matched = 0
		let originalTotal = 0
		let originalMatched = 0
		for (const [id] of ids) {
			const outcome = props.outcomes.get(id) ?? null
			if (outcome) {
				counts[outcome]++
				if (matches(outcome, wantsHold)) matched++
				else misses.push(id)
			}
			const original = props.originalOutcomes.get(id) ?? null
			if (original) {
				originalTotal++
				if (matches(original, wantsHold)) originalMatched++
			}
		}
		const total = counts.approved + counts.manual_review + counts.withheld
		const value = percent(matched, total)
		const goal = wantsHold ? 'held' : 'approved'
		const missLabel = wantsHold
			? `${plural(misses.length, 'project')} would be approved`
			: `${plural(misses.length, 'project')} would be held (${counts.manual_review.toLocaleString('en-US')} manual review, ${counts.withheld.toLocaleString('en-US')} withheld)`
		return [
			{
				review,
				label,
				wantsHold,
				goal,
				percent: value,
				delta: value - percent(originalMatched, originalTotal),
				misses,
				missLabel,
				focusLabel: `${label} projects that would be ${wantsHold ? 'approved' : 'held'}`,
				summary: `${label}: ${value}% ${goal}, ${outcomes
					.map((outcome) => `${counts[outcome.value]} ${outcome.label.toLowerCase()}`)
					.join(', ')}`,
				segments: outcomes.map((outcome) => ({
					outcome: outcome.value,
					label: outcome.label,
					color: outcome.color,
					count: counts[outcome.value],
					share: total ? (counts[outcome.value] / total) * 100 : 0,
					matches: matches(outcome.value, wantsHold),
				})),
			},
		]
	}),
)

const groups = computed(() =>
	[
		{ title: 'Catches bad projects', rows: rows.value.filter((row) => row.wantsHold) },
		{ title: 'Leaves good projects alone', rows: rows.value.filter((row) => !row.wantsHold) },
	].filter((group) => group.rows.length),
)
</script>
