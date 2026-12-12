<template>
	<section
		class="universal-card flex flex-col gap-4 text-sm"
		aria-labelledby="review-accuracy-heading"
	>
		<div class="flex flex-wrap items-baseline justify-between gap-2">
			<h3 id="review-accuracy-heading" class="m-0 text-lg font-semibold text-contrast">
				Rule accuracy vs recorded reviews
			</h3>
			<button
				v-if="card.errored.length"
				type="button"
				class="text-secondary hover:underline"
				@click="emit('showProjects', card.errored, 'Projects with no prediction')"
			>
				{{ plural(card.errored.length, 'project') }} errored, not counted
			</button>
		</div>

		<div class="grid gap-3 lg:grid-cols-2">
			<div :class="tile">
				<div class="flex flex-wrap items-baseline justify-between gap-2">
					<h4 :class="tileHeading">Manual review outcomes</h4>
					<ul
						class="m-0 flex list-none flex-wrap gap-3 p-0 text-xs text-secondary"
						aria-label="Legend"
					>
						<li v-for="review in reviewOrder" :key="review" class="flex items-center gap-1.5">
							<span
								class="size-2.5 rounded-full"
								:style="{ backgroundColor: reviewColors[review] }"
								aria-hidden="true"
							/>
							{{ reviewLabels[review] }}
						</li>
					</ul>
				</div>
				<p class="m-0 my-2 mt-1 text-base tabular-nums text-primary">
					<span class="font-semibold text-purple">{{
						percentLabel(card.manual, card.counted)
					}}</span>
					of projects go to manual review
					<span class="whitespace-nowrap text-secondary">
						({{ count(card.manual) }} of {{ count(card.counted) }})
					</span>
				</p>
				<p v-if="!tierRows.length" class="m-0 text-secondary">
					No projects would be sent to manual review.
				</p>
				<div v-for="row in tierRows" :key="row.tier" class="flex flex-col gap-1.5">
					<div class="flex items-baseline justify-between gap-2">
						<span class="flex items-center gap-1.5 font-medium text-contrast">
							<TagCategoryFlagIcon class="size-4 shrink-0 text-purple" aria-hidden="true" />
							{{ tierLabels[row.tier] }}
						</span>
						<span class="tabular-nums text-secondary">{{ plural(row.total, 'project') }}</span>
					</div>
					<div
						class="flex h-2.5 gap-0.5 overflow-hidden rounded-full"
						role="img"
						:aria-label="row.summary"
					>
						<div
							v-for="segment in row.segments"
							v-show="segment.share > 0"
							:key="segment.key"
							:style="{ width: `${segment.share}%`, backgroundColor: segment.color }"
						/>
					</div>
					<SegmentLabels :segments="row.segments" class="text-xs tabular-nums text-secondary">
						<template #default="{ segment }">
							<button
								v-tooltip="segment.label"
								type="button"
								class="hover:text-contrast hover:underline"
								@click="
									emit(
										'showProjects',
										segment.ids,
										`${tierLabels[row.tier]} manual review projects that were ${segment.label.toLowerCase()}`,
									)
								"
							>
								{{ count(segment.ids.length) }} ({{ Math.round(segment.share) }}%)
							</button>
						</template>
					</SegmentLabels>
				</div>
			</div>

			<div :class="tile">
				<h4 :class="tileHeading">Review vs rule outcome</h4>
				<div
					class="grid grid-cols-[auto_4.5rem_repeat(3,minmax(0,1fr))] gap-1.5 tabular-nums"
					role="table"
					aria-label="Projects by actual review outcome and rule outcome"
				>
					<span class="col-span-2" aria-hidden="true" />
					<span class="col-span-3 text-center text-xs font-normal text-primary" aria-hidden="true">
						Rule outcome
					</span>
					<div role="row" class="contents text-xs text-secondary">
						<span class="col-span-2" role="columnheader" />
						<span
							v-for="action in autoActions"
							:key="action"
							role="columnheader"
							class="flex items-center justify-center gap-1"
						>
							<component
								:is="outcomeStyles[action].icon"
								class="size-3.5 shrink-0"
								:style="{ color: outcomeStyles[action].color }"
								aria-hidden="true"
							/>
							{{ actionLabels[action] }}
						</span>
					</div>
					<span
						class="row-span-3 mr-2 rotate-180 self-center whitespace-nowrap text-xs font-normal text-primary [writing-mode:vertical-rl]"
						aria-hidden="true"
					>
						Actual review outcome
					</span>
					<div v-for="row in matrixRows" :key="row.review" role="row" class="contents">
						<span role="rowheader" class="self-center font-medium text-contrast">
							{{ reviewLabels[row.review] }}
						</span>
						<span v-for="cell in row.cells" :key="cell.action" role="cell" class="min-w-0">
							<button
								type="button"
								class="relative flex !w-full flex-col items-center justify-center rounded-xl py-2 transition-opacity enabled:hover:opacity-80 disabled:cursor-default"
								:class="severityStyles[cell.severity].cell"
								:disabled="!cell.ids.length"
								:aria-label="`${count(cell.ids.length)} ${reviewLabels[row.review].toLowerCase()} projects the rules would ${actionVerbs[cell.action]}`"
								@click="
									emit(
										'showProjects',
										cell.ids,
										`${reviewLabels[row.review]} projects the rules would ${actionVerbs[cell.action]}`,
									)
								"
							>
								<component
									:is="severityStyles[cell.severity].icon"
									class="absolute right-1.5 top-1.5 size-3.5"
									:class="severityStyles[cell.severity].iconColor"
									aria-hidden="true"
								/>
								<span class="text-xs font-semibold text-contrast">
									{{ count(cell.ids.length) }}
								</span>
								<span class="text-xs text-secondary">
									{{ percentLabel(cell.ids.length, row.total) }}
								</span>
							</button>
						</span>
					</div>
					<div class="col-span-full mt-1 border-0 border-t border-solid border-surface-5" />
					<div role="row" class="contents">
						<span />
						<span role="rowheader" class="self-center font-medium text-contrast">Precision</span>
						<span
							v-for="score in card.scores"
							:key="score.action"
							role="cell"
							class="text-center text-sm font-medium text-contrast"
						>
							<span
								v-tooltip="precisionTooltip(score)"
								class="cursor-help underline decoration-dotted underline-offset-2"
							>
								{{ rateLabel(precision(score)) }}
							</span>
						</span>
					</div>
				</div>
			</div>
		</div>
	</section>
</template>

<script setup lang="ts">
import { CheckIcon, CircleAlertIcon, TagCategoryFlagIcon, XIcon } from '@modrinth/assets'
import type { Component } from 'vue'

import type { ReviewLabel } from './local-run'
import {
	actionReview,
	type ActionScore,
	type AutoAction,
	autoActions,
	type CellSeverity,
	cellSeverity,
	type ManualTier,
	manualTiers,
	precision,
	type Review,
	reviewOrder,
	scoreReviews,
} from './review-scorecard'
import SegmentLabels from './segment-labels.vue'
import { outcomeStyles } from './tuning/outcome-styles'
import type { TuningOutcome as Outcome } from './tuning/resolve-checks'

const props = defineProps<{
	labels: ReadonlyMap<string, ReviewLabel>
	/** Preview outcome per project at the current thresholds; null when evaluation errored. */
	outcomes: ReadonlyMap<string, Outcome | null>
}>()

const emit = defineEmits<{ showProjects: [ids: string[], label: string] }>()

const actionLabels: Record<AutoAction, string> = {
	reject: 'Reject',
	withhold: 'Withhold',
	approved: 'Approve',
}
const actionVerbs: Record<AutoAction, string> = {
	reject: 'reject',
	withhold: 'withhold',
	approved: 'approve',
}
const reviewLabels: Record<Review, string> = {
	rejected: 'Rejected',
	withheld: 'Withheld',
	approved: 'Approved',
}
const reviewColors: Record<Review, string> = {
	rejected: 'var(--color-red)',
	withheld: 'var(--color-orange)',
	approved: 'var(--color-green)',
}
const tierLabels: Record<ManualTier, string> = {
	manual_review_always: 'Always',
	manual_review_high: 'High priority',
	manual_review_low: 'Low priority',
}

const severityStyles: Record<CellSeverity, { cell: string; icon: Component; iconColor: string }> = {
	match: { cell: 'bg-highlight-green', icon: CheckIcon, iconColor: 'text-green' },
	wrong: {
		cell: 'bg-surface-1',
		icon: XIcon,
		iconColor: 'text-red',
	},
	caution: {
		cell: 'bg-surface-1',
		icon: CircleAlertIcon,
		iconColor: 'text-orange',
	},
}

const tile =
	'flex min-w-0 flex-col gap-3 rounded-2xl border border-solid border-surface-4 bg-surface-2 p-4'
const tileHeading = 'm-0 text-base font-semibold text-contrast'

function count(value: number) {
	return value.toLocaleString('en-US')
}

function plural(value: number, noun: string) {
	return `${count(value)} ${noun}${value === 1 ? '' : 's'}`
}

function percentLabel(part: number, total: number) {
	return total ? `${Math.round((part / total) * 100)}%` : '–'
}

const card = computed(() => scoreReviews(props.labels, props.outcomes))

const matrixRows = computed(() =>
	reviewOrder.map((review) => {
		const cells = autoActions.map((action) => ({
			action,
			ids: card.value.matrix[review][action],
			severity: cellSeverity(review, action),
		}))
		return { review, cells, total: cells.reduce((sum, cell) => sum + cell.ids.length, 0) }
	}),
)

function precisionTooltip(score: ActionScore) {
	const taken = score.truePositives.length + score.falsePositives.length
	const verb = actionVerbs[score.action]
	if (!taken) return `The rules would not ${verb} any projects`
	return `Of the ${plural(taken, 'project')} the rules would ${verb}, ${count(score.truePositives.length)} (${rateLabel(precision(score))}) were ${reviewLabels[actionReview[score.action]].toLowerCase()} by moderators`
}

function rateLabel(value: number | null) {
	return value === null ? '–' : `${Math.round(value * 100)}%`
}

const tierRows = computed(() =>
	manualTiers.flatMap((tier) => {
		const byReview = card.value.tiers[tier]
		const total = reviewOrder.reduce((sum, review) => sum + byReview[review].length, 0)
		if (!total) return []
		let start = 0
		const segments = reviewOrder.map((review) => {
			const share = (byReview[review].length / total) * 100
			const segment = {
				key: review,
				start,
				share,
				ids: byReview[review],
				label: reviewLabels[review],
				color: reviewColors[review],
			}
			start += share
			return segment
		})
		return [
			{
				tier,
				total,
				segments,
				summary: `${tierLabels[tier]} manual review: ${reviewOrder
					.map((review) => `${byReview[review].length} ${reviewLabels[review].toLowerCase()}`)
					.join(', ')}`,
			},
		]
	}),
)
</script>
