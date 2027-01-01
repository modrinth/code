import { ArrowUpDownIcon, ListOrderedIcon, ListTreeIcon } from '@modrinth/assets'
import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import SelectMenu, { type SelectMenuOption } from '../../components/base/SelectMenu.vue'

const meta = {
	title: 'Base/SelectMenu',
	// @ts-ignore - generic component
	component: SelectMenu,
} satisfies Meta<typeof SelectMenu>

export default meta

export const Default: StoryObj = {
	render: () => ({
		components: { SelectMenu },
		setup() {
			const options: SelectMenuOption[] = [
				{ value: 'relevance', label: 'Relevance' },
				{ value: 'downloads', label: 'Downloads' },
				{ value: 'follows', label: 'Follow count' },
				{ value: 'newest', label: 'Date published' },
				{ value: 'updated', label: 'Date updated' },
			]
			const sort = ref('relevance')
			return { options, sort, ArrowUpDownIcon }
		},
		template: /* html */ `
			<div class="flex justify-end">
				<SelectMenu v-model="sort" :options="options" :icon="ArrowUpDownIcon" label="Sort" />
			</div>
		`,
	}),
}

export const AllVariants: StoryObj = {
	render: () => ({
		components: { SelectMenu },
		setup() {
			const countOptions: SelectMenuOption<number>[] = [5, 10, 15, 20, 50, 100].map((count) => ({
				value: count,
				label: String(count),
			}))
			const count = ref(20)
			const groupOptions: SelectMenuOption[] = [
				{ value: 'custom', label: 'Custom groups' },
				{ value: 'none', label: 'No grouping' },
			]
			const group = ref('none')
			return { countOptions, count, groupOptions, group, ListOrderedIcon, ListTreeIcon }
		},
		template: /* html */ `
			<div class="flex justify-end gap-2">
				<SelectMenu
					v-model="count"
					:options="countOptions"
					:icon="ListOrderedIcon"
					label="Results per page"
					tooltip="Results per page"
				/>
				<SelectMenu
					v-model="group"
					:options="groupOptions"
					:icon="ListTreeIcon"
					label="Group by"
					remain-open
				>
					<template #footer>
						<div class="px-2 pb-1 pt-2 text-sm text-secondary">Footer content</div>
					</template>
				</SelectMenu>
			</div>
		`,
	}),
}
