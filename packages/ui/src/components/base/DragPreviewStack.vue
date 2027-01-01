<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { DRAG_GATHER_DURATION } from '../../composables/drag-gather'
import TagItem from './TagItem.vue'

const props = withDefaults(
	defineProps<{
		count?: number
		duration?: number
		rounded?: string
	}>(),
	{
		count: 1,
		duration: DRAG_GATHER_DURATION,
		rounded: 'rounded-2xl',
	},
)

const root = ref<HTMLElement | null>(null)
const showGatheredCount = ref(false)
let countTimer: number | undefined
let ownerWindow: Window | undefined

onMounted(() => {
	const view = root.value?.ownerDocument.defaultView ?? window
	ownerWindow = view
	if (props.count <= 1 || view.matchMedia('(prefers-reduced-motion: reduce)').matches) {
		showGatheredCount.value = true
		return
	}
	countTimer = view.setTimeout(() => {
		showGatheredCount.value = true
		countTimer = undefined
	}, props.duration - 150)
})

onBeforeUnmount(() => {
	if (countTimer !== undefined) ownerWindow?.clearTimeout(countTimer)
})
</script>

<template>
	<div ref="root" aria-hidden="true" class="relative select-none">
		<div
			v-if="count > 1"
			class="absolute inset-x-3 -bottom-2 top-2 border border-surface-5 bg-surface-2 shadow-md motion-safe:transition-opacity motion-safe:delay-100 motion-safe:duration-200 motion-safe:ease-out"
			:class="[rounded, showGatheredCount ? 'opacity-60' : 'opacity-0']"
		/>
		<div
			v-if="count > 1"
			class="absolute inset-x-1.5 -bottom-1 top-1 border border-surface-4 bg-surface-3 shadow-md motion-safe:transition-opacity motion-safe:duration-150 motion-safe:ease-out"
			:class="[rounded, showGatheredCount ? 'opacity-80' : 'opacity-0']"
		/>
		<slot />
		<TagItem
			v-if="count > 1"
			class="!absolute -right-2 -top-2 z-10 border-surface-5 bg-surface-4 tabular-nums text-secondary motion-safe:transition-opacity motion-safe:duration-150 motion-safe:ease-out"
			:class="showGatheredCount ? 'opacity-100' : 'opacity-0'"
		>
			{{ count }}
		</TagItem>
	</div>
</template>
