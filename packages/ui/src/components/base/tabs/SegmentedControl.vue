<script setup lang="ts" generic="T">
import { computed } from 'vue'

import TabFrame from './TabFrame.vue'

const props = withDefaults(
	defineProps<{
		items: T[]
		ariaLabel?: string
		formatLabel?: (item: T) => string
		neutralItems?: T[]
		disabled?: boolean
		disabledItems?: T[]
		disabledTooltip?: string
		fullWidth?: boolean
		equalWidth?: boolean
	}>(),
	{
		ariaLabel: undefined,
		formatLabel: (item: T) => String(item),
		neutralItems: () => [],
		disabled: false,
		disabledItems: () => [],
		disabledTooltip: undefined,
		fullWidth: false,
		equalWidth: false,
	},
)

const selected = defineModel<T | null>()

const selectedIndex = computed(() => props.items.indexOf(selected.value as T))
const color = computed(() =>
	props.neutralItems.includes(selected.value as T) ? 'neutral' : 'green',
)

function isItemDisabled(item: T) {
	return props.disabled || props.disabledItems.includes(item)
}
</script>

<template>
	<TabFrame
		role="radiogroup"
		:aria-label="ariaLabel"
		:active-index="selectedIndex"
		size="sm"
		:color="color"
		:full-width="fullWidth"
		:equal-width="equalWidth"
		:disabled="disabled"
	>
		<template #default="{ tabClass }">
			<button
				v-for="(item, index) in items"
				:key="formatLabel(item)"
				v-tooltip="!disabled && disabledItems.includes(item) ? disabledTooltip : undefined"
				type="button"
				role="radio"
				data-tab
				:aria-checked="index === selectedIndex"
				:class="tabClass(index)"
				:disabled="isItemDisabled(item)"
				@click="selected = item"
			>
				{{ formatLabel(item) }}
			</button>
		</template>
	</TabFrame>
</template>
