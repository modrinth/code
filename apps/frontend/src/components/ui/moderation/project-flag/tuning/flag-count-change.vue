<template>
	<span class="shrink-0 text-sm tabular-nums text-secondary">
		<template v-if="counts.tuned === counts.original">
			{{ counts.tuned.toLocaleString('en-US') }} flagged
		</template>
		<template v-else>
			<span class="line-through">{{ counts.original.toLocaleString('en-US') }}</span>
			→
			<span class="font-semibold text-contrast">{{ counts.tuned.toLocaleString('en-US') }}</span>
			flagged
			<span
				class="font-medium"
				:class="counts.tuned > counts.original ? 'text-orange' : 'text-green'"
			>
				({{ counts.tuned > counts.original ? '+' : '−'
				}}{{ Math.abs(counts.tuned - counts.original).toLocaleString('en-US') }})
			</span>
		</template>
	</span>
</template>

<script setup lang="ts">
import type { FlagCounts } from './use-run-tuning'

defineProps<{ counts: FlagCounts }>()
</script>
