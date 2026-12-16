import type { Meta, StoryObj } from '@storybook/vue3-vite'

import DragPreviewStack from '../../components/base/DragPreviewStack.vue'

const meta = {
	title: 'Base/DragPreviewStack',
	component: DragPreviewStack,
	render: (args) => ({
		components: { DragPreviewStack },
		setup() {
			return { args }
		},
		template: /* html */ `
			<div class="p-6">
				<DragPreviewStack v-bind="args" class="w-80">
					<div class="relative rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4 shadow-lg">
						Dragged item
					</div>
				</DragPreviewStack>
			</div>
		`,
	}),
} satisfies Meta<typeof DragPreviewStack>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		count: 3,
	},
}

export const AllCounts: StoryObj = {
	render: () => ({
		components: { DragPreviewStack },
		template: /* html */ `
			<div class="flex flex-wrap gap-8 p-6">
				<DragPreviewStack v-for="count in [1, 2, 12]" :key="count" :count="count" rounded="rounded-xl" class="w-60">
					<div class="relative aspect-video rounded-xl border border-solid border-surface-5 bg-surface-2 shadow-lg" />
				</DragPreviewStack>
			</div>
		`,
	}),
}
