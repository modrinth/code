<script setup lang="ts">
import type { FilterType, MultiSelectOption } from '@modrinth/ui'
import { Checkbox, defineMessages, injectBrowseFilters, MultiSelect, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

const props = defineProps<{
	type: FilterType
}>()

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()

const messages = defineMessages({
	anyVersion: {
		id: 'app.browse.filters.any-version',
		defaultMessage: 'Any',
	},
	searchPlaceholder: {
		id: 'app.browse.filters.search-placeholder',
		defaultMessage: 'Search...',
	},
})

const selectedIds = computed<string[]>({
	get: () =>
		filters.selected.value
			.filter((filter) => filter.type === props.type.id && !filter.negative)
			.map((filter) => filter.option),
	set: (ids) => filters.setIncluded(props.type.id, ids),
})

const options = computed<MultiSelectOption<string>[]>(() =>
	props.type.options
		.filter(
			(option) =>
				!option.toggle_group ||
				filters.toggledGroups.value.includes(option.toggle_group) ||
				selectedIds.value.includes(option.id),
		)
		.map((option) => ({ value: option.id, label: option.formatted_name ?? option.id })),
)

function toggleGroup(groupId: string) {
	const groups = filters.toggledGroups.value
	filters.toggledGroups.value = groups.includes(groupId)
		? groups.filter((id) => id !== groupId)
		: [...groups, groupId]
}
</script>

<template>
	<MultiSelect
		v-model="selectedIds"
		:options="options"
		:placeholder="formatMessage(messages.anyVersion)"
		:search-placeholder="formatMessage(messages.searchPlaceholder)"
		:max-tag-rows="2"
		searchable
		checkbox-position="right"
	>
		<template v-if="type.toggle_groups?.length" #bottom>
			<div class="flex flex-col gap-2 border-0 border-t border-solid border-surface-5 px-3 py-2">
				<Checkbox
					v-for="group in type.toggle_groups"
					:key="group.id"
					:model-value="filters.toggledGroups.value.includes(group.id)"
					:label="group.formatted_name"
					@update:model-value="toggleGroup(group.id)"
				/>
			</div>
		</template>
	</MultiSelect>
</template>
