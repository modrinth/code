import type { Meta, StoryObj } from '@storybook/vue3-vite'

import Chip from '../../components/base/Chip.vue'
import ChipOverflowList from '../../components/base/ChipOverflowList.vue'

const pinned = ['26.4.1-rc-1', '26.4', '26.3', '26.2', '26.1.x', '1.21.x', '1.20.x', '1.19.x']
const extra = ['1.18.x', '1.17.x', '1.16.x', '1.15.x', '1.14.x']

const meta = {
	title: 'Base/ChipOverflowList',
	component: ChipOverflowList,
	render: (args) => ({
		components: { Chip, ChipOverflowList },
		setup() {
			return { args, pinned, extra }
		},
		template: /*html*/ `
			<div style="max-width: 268px">
				<ChipOverflowList v-bind="args">
					<Chip v-for="version in pinned" :key="version">{{ version }}</Chip>
					<template #extra>
						<Chip v-for="version in extra" :key="version">{{ version }}</Chip>
					</template>
				</ChipOverflowList>
			</div>
		`,
	}),
} satisfies Meta<typeof ChipOverflowList>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		hiddenCount: extra.length,
		moreLabel: `${extra.length} more`,
		lessLabel: 'Less',
	},
}
