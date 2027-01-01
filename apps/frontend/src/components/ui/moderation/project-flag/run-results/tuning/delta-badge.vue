<template>
	<span
		class="inline-flex items-center gap-0.5 rounded-full px-1.5 text-sm font-medium tabular-nums"
		:class="delta > 0 ? 'bg-highlight-purple text-purple' : 'bg-surface-5 text-primary'"
	>
		<ArrowUpIcon v-if="delta > 0" class="size-3.5" aria-hidden="true" />
		<ArrowDownIcon v-else class="size-3.5" aria-hidden="true" />
		{{ Math.abs(delta).toLocaleString('en-US') }}
	</span>
</template>

<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon } from '@modrinth/assets'

/** A change in a flag count: more flags are highlighted, fewer are neutral. */
defineProps<{ delta: number }>()
</script>
