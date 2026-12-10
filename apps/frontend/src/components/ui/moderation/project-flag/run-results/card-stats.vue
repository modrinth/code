<template>
	<span class="flex w-44 flex-col items-end tabular-nums">
		<span class="whitespace-nowrap">
			<span class="font-medium text-contrast">{{ format(stats.flagged) }}</span> flagged
			<span
				v-if="delta"
				v-tooltip="`${format(stats.original)} at the run's thresholds`"
				class="text-xs"
			>
				{{ delta > 0 ? '+' : '−' }}{{ format(Math.abs(delta)) }}
			</span>
		</span>
		<span
			v-if="tuningRun && stats.candidates"
			v-tooltip="`${format(stats.flagged)} of ${plural(stats.candidates, 'candidate')} flagged`"
			class="whitespace-nowrap text-xs"
		>
			{{ percent(stats.flagged / stats.candidates) }} of candidates
		</span>
	</span>
	<span v-if="labelled" v-tooltip="precisionTooltip" class="w-24 whitespace-nowrap text-right">
		<template v-if="share !== null">
			<span class="font-medium tabular-nums" :class="precisionColor">{{ percent(share) }}</span>
			correct
		</template>
		<template v-else>—</template>
	</span>
	<span v-tooltip="uniqueTooltip" class="flex w-36 flex-col items-end tabular-nums">
		<span class="whitespace-nowrap">
			<span class="font-medium text-contrast">{{ format(stats.unique) }}</span> only this {{ noun }}
		</span>
		<span
			v-if="labelled && stats.uniqueApproved"
			class="whitespace-nowrap text-xs font-medium text-orange"
		>
			{{ format(stats.uniqueApproved) }} approved
		</span>
	</span>
</template>

<script setup lang="ts">
import { type CardStats, injectRunResults, plural, precision } from './context'

const props = defineProps<{ stats: CardStats; noun: 'rule' | 'flag' }>()

const { labels, tuningRun } = injectRunResults()
const labelled = computed(() => labels.value.size > 0)

const percentFormat = new Intl.NumberFormat('en-US', { style: 'percent' })
const percent = (value: number) => percentFormat.format(value)
const format = (value: number) => value.toLocaleString('en-US')

const delta = computed(() => props.stats.flagged - props.stats.original)
const share = computed(() => precision(props.stats))
const precisionColor = computed(() => {
	const value = share.value ?? 0
	return value >= 0.8 ? 'text-green' : value >= 0.5 ? 'text-orange' : 'text-red'
})
const precisionTooltip = computed(() => {
	const { reviewed, restricted } = props.stats
	if (!reviewed) return `No flagged projects have a recorded review`
	return `${format(restricted)} of ${plural(reviewed, 'reviewed project')} flagged were rejected or withheld; ${format(reviewed - restricted)} approved`
})
const uniqueTooltip = computed(() => {
	const base = `${plural(props.stats.unique, 'project')} flagged by this ${props.noun} and nothing else, so loosening it changes their outcome`
	return labelled.value && props.stats.unique
		? `${base}. ${format(props.stats.uniqueApproved)} of them were approved by moderators.`
		: base
})
</script>
