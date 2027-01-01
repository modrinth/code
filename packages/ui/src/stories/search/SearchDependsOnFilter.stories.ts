import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import SearchDependsOnFilter from '../../components/search/SearchDependsOnFilter.vue'
import { type FilterValue, formatDependencyProjectFilterOption } from '../../utils/search'

const FILTER_TYPE_ID = 'compatible_dependency_project_ids'
const FABRIC_API_ID = 'P7dR8mSH'
const SODIUM_ID = 'AANobbMI'

const meta = {
	title: 'Search/SearchDependsOnFilter',
	component: SearchDependsOnFilter,
	args: { projectType: 'mod', selectedFilters: [] },
	render: (args) => ({
		components: { SearchDependsOnFilter },
		setup() {
			const selectedFilters = ref<FilterValue[]>([...args.selectedFilters])
			return { args, selectedFilters }
		},
		template: /*html*/ `
			<div class="max-w-sm">
				<SearchDependsOnFilter v-bind="args" v-model:selected-filters="selectedFilters" />
			</div>
		`,
	}),
} satisfies Meta<typeof SearchDependsOnFilter>

export default meta
type Story = StoryObj<typeof meta>

export const Empty: Story = {}

export const MultipleDependencies: Story = {
	args: {
		selectedFilters: [
			{
				type: FILTER_TYPE_ID,
				option: formatDependencyProjectFilterOption(FABRIC_API_ID, ['required']),
			},
			{
				type: FILTER_TYPE_ID,
				option: formatDependencyProjectFilterOption(SODIUM_ID, ['required', 'optional']),
			},
		],
	},
}

export const Modpack: Story = {
	args: {
		projectType: 'modpack',
		selectedFilters: [
			{ type: FILTER_TYPE_ID, option: FABRIC_API_ID },
			{ type: FILTER_TYPE_ID, option: SODIUM_ID, negative: true },
		],
	},
}
