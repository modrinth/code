<template>
	<div class="flex flex-wrap items-center gap-2">
		<DropdownFilterBar
			v-model="selectedFilters"
			:categories="[]"
			:quick-filters="quickFilters"
			:show-label="false"
			:show-add-button="false"
			:show-clear-button="false"
			compact
			apply-immediately
		/>
	</div>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import DropdownFilterBar, {
	type DropdownFilterBarQuickFilter,
} from '#ui/components/base/DropdownFilterBar.vue'

import type { ConditionalLevel } from '../composables/console-filtering'
import type { LogLevel } from '../types'

type FilterValue = LogLevel | 'all'

const LEVEL_KEY = 'level'

const ALWAYS_VISIBLE: Array<{ id: LogLevel; label: string }> = [
	{ id: 'error', label: 'Error' },
	{ id: 'warn', label: 'Warn' },
	{ id: 'info', label: 'Info' },
]

const CONDITIONAL_OPTIONS: Array<{ id: ConditionalLevel; label: string }> = [
	{ id: 'debug', label: 'Debug' },
	{ id: 'trace', label: 'Trace' },
]

const props = defineProps<{
	presentLevels: Set<ConditionalLevel>
}>()

const modelValue = defineModel<Set<FilterValue>>({ required: true })

const emit = defineEmits<{
	toggle: [value: FilterValue]
}>()

const quickFilters = computed<DropdownFilterBarQuickFilter[]>(() =>
	[...ALWAYS_VISIBLE, ...CONDITIONAL_OPTIONS.filter((opt) => props.presentLevels.has(opt.id))].map(
		(opt) => ({ key: LEVEL_KEY, value: opt.id, label: opt.label }),
	),
)

const selectedFilters = computed<Record<string, string[]>>({
	get() {
		if (modelValue.value.has('all')) return {}
		return { [LEVEL_KEY]: [...modelValue.value] as string[] }
	},
	set(value) {
		const ids = value[LEVEL_KEY] ?? []
		if (ids.length === 0) {
			emit('toggle', 'all')
			return
		}
		const current = selectedFilters.value[LEVEL_KEY] ?? []
		const added = ids.find((id) => !current.includes(id))
		const removed = current.find((id) => !ids.includes(id))
		if (added) emit('toggle', added as FilterValue)
		if (removed) emit('toggle', removed as FilterValue)
	},
})
</script>
