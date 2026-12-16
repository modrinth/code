<template>
	<div
		v-if="items.length > 0"
		class="relative h-8 shrink-0"
		:style="{ width: `${stackWidth}px` }"
		aria-hidden="true"
	>
		<div
			v-for="(item, index) in visibleItems"
			:key="item.id"
			v-tooltip="item.name"
			class="absolute top-0 flex h-8 w-8 items-center justify-center overflow-hidden rounded-lg border-[1.5px] border-solid border-surface-3 bg-surface-4"
			:style="{ left: `${index * ITEM_OFFSET}px`, zIndex: visibleItems.length - index }"
		>
			<Avatar
				:src="item.iconUrl"
				:alt="item.name"
				:tint-by="item.id"
				size="100%"
				no-shadow
				class="avatar-stack-item"
			/>
		</div>
		<div
			v-if="overflowCount > 0"
			class="absolute top-0 flex h-8 w-8 items-center justify-center rounded-lg border-[1.5px] border-solid border-surface-3 bg-surface-4 text-xs font-bold text-contrast"
			:style="{ left: `${visibleItems.length * ITEM_OFFSET}px`, zIndex: 0 }"
		>
			+{{ overflowCount }}
		</div>
	</div>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import Avatar from './Avatar.vue'

export interface AvatarStackItem {
	id: string
	name: string
	iconUrl?: string | null
}

const props = withDefaults(
	defineProps<{
		items: readonly AvatarStackItem[]
		max?: number
	}>(),
	{
		max: 3,
	},
)

const ITEM_SIZE = 32
const ITEM_OFFSET = 24

const visibleItems = computed(() => props.items.slice(0, props.max))
const overflowCount = computed(() => Math.max(0, props.items.length - props.max))
const stackWidth = computed(
	() =>
		ITEM_SIZE + (visibleItems.value.length - 1 + (overflowCount.value > 0 ? 1 : 0)) * ITEM_OFFSET,
)
</script>

<style scoped>
:deep(.avatar-stack-item) {
	background-color: var(--surface-4);
}
</style>
