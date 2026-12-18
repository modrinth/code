<script setup lang="ts" generic="T extends string">
import { computed } from 'vue'
import { type RouteLocationRaw, RouterLink } from 'vue-router'

import TabFrame from './TabFrame.vue'

export interface ToolbarTab<T extends string = string> {
	value: T
	label: string
	to?: RouteLocationRaw
}

const props = defineProps<{
	tabs: ToolbarTab<T>[]
	label: string
	replace?: boolean
	fullWidth?: boolean
}>()

const active = defineModel<T>()

const activeIndex = computed(() => props.tabs.findIndex((tab) => tab.value === active.value))
</script>

<template>
	<TabFrame
		role="tablist"
		:aria-label="label"
		:active-index="activeIndex"
		:full-width="fullWidth"
		class="shadow-[0_24px_48px_rgba(0,0,0,0.03),0_10px_18px_rgba(0,0,0,0.03),0_5px_8px_rgba(0,0,0,0.04),0_2px_4px_rgba(0,0,0,0.04)]"
	>
		<template #default="{ tabClass }">
			<component
				:is="tab.to ? RouterLink : 'button'"
				v-for="(tab, index) in tabs"
				:key="index"
				role="tab"
				data-tab
				v-bind="tab.to ? { to: tab.to, replace } : { type: 'button' }"
				:aria-selected="active === tab.value"
				:class="['no-click-animation', tabClass(index)]"
				@click="active = tab.value"
			>
				{{ tab.label }}
			</component>
		</template>
	</TabFrame>
</template>
