<template>
	<span class="inline-flex shrink-0 items-center gap-1.5 text-sm tabular-nums" :aria-label="label">
		<TagCategoryFlagIcon
			class="size-4"
			:class="counts.tuned ? 'text-purple' : 'text-secondary'"
			aria-hidden="true"
		/>
		<template v-if="counts.tuned !== counts.original">
			<span class="text-secondary line-through">{{ format(counts.original) }}</span>
			<span aria-hidden="true" class="text-secondary">→</span>
		</template>
		<span :class="counts.tuned ? 'font-medium text-purple' : 'text-secondary'">
			{{ format(counts.tuned) }} flagged
		</span>
		<DeltaBadge v-if="counts.tuned !== counts.original" :delta="counts.tuned - counts.original" />
	</span>
</template>

<script setup lang="ts">
import { TagCategoryFlagIcon } from '@modrinth/assets'

import DeltaBadge from './delta-badge.vue'
import type { FlagCounts } from './use-run-tuning'

const props = defineProps<{ counts: FlagCounts }>()

function format(value: number) {
	return value.toLocaleString('en-US')
}

const label = computed(() =>
	props.counts.tuned === props.counts.original
		? `${format(props.counts.tuned)} flagged`
		: `${format(props.counts.tuned)} flagged, was ${format(props.counts.original)}`,
)
</script>
