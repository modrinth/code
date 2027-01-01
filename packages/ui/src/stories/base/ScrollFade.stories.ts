import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { expect } from 'storybook/test'

import ScrollFade from '../../components/base/ScrollFade.vue'

const meta = {
	title: 'Base/ScrollFade',
	component: ScrollFade,
	args: { disabled: false, size: '1.5rem' },
	render: (args) => ({
		components: { ScrollFade },
		setup() {
			return { args }
		},
		template: /*html*/ `
			<div class="max-w-sm rounded-xl bg-surface-2 p-2">
				<ScrollFade v-bind="args" class="max-h-48">
					<div class="flex flex-col gap-2 p-2">
						<p v-for="i in 20" :key="i" class="m-0">Item {{ i }}</p>
					</div>
				</ScrollFade>
			</div>
		`,
	}),
	play: async ({ canvasElement }) => {
		const container = canvasElement.querySelector<HTMLElement>('.scroll-fade')!
		await expect(container.scrollHeight).toBeGreaterThan(container.clientHeight)
	},
} satisfies Meta<typeof ScrollFade>

export default meta
type Story = StoryObj<typeof meta>

export const Overflowing: Story = {}

export const LargeFade: Story = {
	args: { size: '3rem' },
}

export const Disabled: Story = {
	args: { disabled: true },
}

export const FitsContent: Story = {
	render: (args) => ({
		components: { ScrollFade },
		setup() {
			return { args }
		},
		template: /*html*/ `
			<div class="max-w-sm rounded-xl bg-surface-2 p-2">
				<ScrollFade v-bind="args" class="max-h-48">
					<div class="flex flex-col gap-2 p-2">
						<p v-for="i in 3" :key="i" class="m-0">Item {{ i }}</p>
					</div>
				</ScrollFade>
			</div>
		`,
	}),
	play: async ({ canvasElement }) => {
		const container = canvasElement.querySelector<HTMLElement>('.scroll-fade')!
		await expect(container.scrollHeight).toBe(container.clientHeight)
	},
}
