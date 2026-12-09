<template>
	<span
		class="inline-flex items-center gap-1 rounded-full px-2 text-sm font-medium"
		:class="display.badge"
	>
		<component :is="display.icon" class="size-3.5" aria-hidden="true" />
		{{ display.label }}
		<slot />
	</span>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import type { ReviewLabel } from './local-run'
import { outcomeStyles } from './tuning/outcome-styles'
import type { TuningOutcome } from './tuning/resolve-checks'
import { tuningOutcomeLabels } from './tuning/run-preview'

const props = defineProps<{ outcome: TuningOutcome | ReviewLabel['review_outcome'] }>()

const display = computed(() => {
	const { outcome } = props
	if (outcome === 'rejected') return { ...outcomeStyles.reject, label: 'Rejected' }
	if (outcome === 'withheld') return { ...outcomeStyles.withhold, label: 'Withheld' }
	return { ...outcomeStyles[outcome], label: tuningOutcomeLabels[outcome] }
})
</script>
