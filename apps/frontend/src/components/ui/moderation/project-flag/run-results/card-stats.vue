<template>
	<span class="whitespace-nowrap tabular-nums">
		<span class="font-medium text-contrast">{{ format(stats.flagged) }}</span> of
		{{ format(total) }} ({{ shareLabel(stats.flagged, total) }}) flagged
		<span
			v-if="delta"
			v-tooltip="`${format(stats.original)} at the run's thresholds`"
			class="text-xs"
		>
			{{ delta > 0 ? '+' : '−' }}{{ format(Math.abs(delta)) }}
		</span>
	</span>
</template>

<script setup lang="ts">
import { shareLabel } from './card-stat-labels'
import type { CardStats } from './context'

const props = defineProps<{
	stats: CardStats
	/** Projects in the run. */
	total: number
}>()

const format = (value: number) => value.toLocaleString('en-US')

const delta = computed(() => props.stats.flagged - props.stats.original)
</script>
