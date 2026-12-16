<template>
	<span v-tooltip="precisionTooltip" :class="cell">
		<span v-if="!stats || !known" class="w-10 text-right">—</span>
		<template v-else>
			<span class="w-10 text-right font-medium" :class="precisionClass">
				{{ shareLabel(stats.detected, known) }}
			</span>
			<span>{{ format(stats.detected) }}/{{ format(known) }}</span>
		</template>
	</span>
	<span v-tooltip="recallTooltip" :class="cell">
		<span v-if="!stats?.withTarget" class="w-10 text-right">—</span>
		<template v-else>
			<span class="w-10 text-right font-medium text-contrast">
				{{ shareLabel(stats.detected, stats.withTarget) }}
			</span>
			<span>of {{ format(stats.withTarget) }}</span>
		</template>
	</span>
</template>

<script setup lang="ts">
import type { DetectedIssue } from '@modrinth/api-client'

import { detectionPrecision, type DetectionStats } from '../issues/detection'
import { issueTitles } from '../issues/titles'
import { shareLabel } from './card-stat-labels'
import { plural } from './context'

/** How well a flag finds the issues it targets, as two cells: precision and recall against recorded reviews. */
const props = defineProps<{
	/** Null when the flag has no target issue. */
	stats: DetectionStats | null
	targets: readonly DetectedIssue[]
}>()

const cell = 'flex items-center gap-2 whitespace-nowrap tabular-nums'

const format = (value: number) => value.toLocaleString('en-US')

const known = computed(() =>
	props.stats ? props.stats.detected + props.stats.offTarget + props.stats.clean : 0,
)

const precisionClass = computed(() => {
	const precision = props.stats && detectionPrecision(props.stats)
	if (precision === null) return 'text-contrast'
	if (precision < 0.25) return 'text-red'
	if (precision < 0.6) return 'text-orange'
	return 'text-green'
})

/** The flag's targets, each issue with the toggles it needs, if any. */
const targetList = computed(() =>
	props.targets
		.map((target) => {
			const title = issueTitles.get(target.issue_id) ?? target.issue_id
			return target.toggle_ids.length ? `${title} (${target.toggle_ids.join(', ')})` : title
		})
		.join('; '),
)

const precisionTooltip = computed(() => {
	const stats = props.stats
	if (!stats) return 'No target issue'
	const unknown = stats.unknown
		? ` ${plural(stats.unknown, 'flagged project')} with unidentified review issues ${stats.unknown === 1 ? 'is' : 'are'} left out.`
		: ''
	if (!known.value) return `No flagged projects have known review issues.${unknown}`
	return (
		`${format(stats.detected)} of the ${plural(known.value, 'flagged project')} with known review issues had a target issue: ${targetList.value}. ` +
		`${format(stats.offTarget)} had only other issues and ${format(stats.clean)} were approved with none.${unknown}`
	)
})

const recallTooltip = computed(() => {
	const stats = props.stats
	if (!stats) return 'No target issue'
	if (!stats.withTarget) return `No reviewed projects have a target issue: ${targetList.value}.`
	return `Raised on ${format(stats.detected)} of the ${plural(stats.withTarget, 'reviewed project')} with a target issue: ${targetList.value}.`
})
</script>
