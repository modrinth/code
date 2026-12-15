<template>
	<span v-if="!stats" v-tooltip="'No target issue'" :class="[chip, neutral]">—</span>
	<template v-else>
		<span v-tooltip="precisionTooltip" :class="[chip, precisionClass]">
			Detects {{ shareLabel(stats.detected, known) }} ({{ format(stats.detected) }}/{{
				format(known)
			}})
		</span>
		<span v-tooltip="recallTooltip" :class="[chip, neutral]">
			Catches {{ shareLabel(stats.detected, stats.withTarget) }} of {{ format(stats.withTarget) }}
		</span>
	</template>
</template>

<script setup lang="ts">
import type { DetectedIssue } from '@modrinth/api-client'

import { detectionPrecision, type DetectionStats } from '../issue-detection'
import { issueTitles } from '../issue-titles'
import { shareLabel } from './card-stat-labels'
import { plural } from './context'

/** How well a flag finds the issues it targets: precision and recall against recorded reviews. */
const props = defineProps<{
	/** Null when the flag has no target issue. */
	stats: DetectionStats | null
	targets: readonly DetectedIssue[]
}>()

const chip =
	'inline-flex items-center whitespace-nowrap rounded-full px-2 py-0.5 text-sm font-medium tabular-nums'
const neutral = 'bg-surface-4 text-primary'

const format = (value: number) => value.toLocaleString('en-US')

const known = computed(() =>
	props.stats ? props.stats.detected + props.stats.offTarget + props.stats.clean : 0,
)

const precisionClass = computed(() => {
	const precision = props.stats && detectionPrecision(props.stats)
	if (precision === null) return neutral
	if (precision < 0.25) return 'bg-highlight-red text-red'
	if (precision < 0.6) return 'bg-highlight-orange text-orange'
	return 'bg-highlight-green text-green'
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
	if (!stats) return undefined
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
	if (!stats) return undefined
	if (!stats.withTarget) return `No reviewed projects have a target issue: ${targetList.value}.`
	return `Raised on ${format(stats.detected)} of the ${plural(stats.withTarget, 'reviewed project')} with a target issue: ${targetList.value}.`
})
</script>
