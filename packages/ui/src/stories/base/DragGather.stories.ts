import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import Button from '../../components/base/buttons/Button.vue'
import DragGather from '../../components/base/DragGather.vue'
import DragPreviewStack from '../../components/base/DragPreviewStack.vue'
import { useDragGather } from '../../composables/drag-gather'

const meta = {
	title: 'Base/DragGather',
	// @ts-ignore
	component: DragGather,
} satisfies Meta<typeof DragGather>

export default meta

export const Default: StoryObj = {
	render: () => ({
		components: { Button, DragGather, DragPreviewStack },
		setup() {
			const cards = ['Alpha', 'Beta', 'Gamma', 'Delta']
			const cardElements = ref<HTMLElement[]>([])
			const gather = useDragGather<string>()

			function play(event: MouseEvent) {
				const pointer = { x: event.clientX, y: event.clientY - 120 }
				gather.start(pointer, () => ({
					source: cardElements.value[0],
					entries: cards.map((label, index) => ({
						key: label,
						data: label,
						element: cardElements.value[index],
					})),
				}))
			}

			return { cards, cardElements, gather, play }
		},
		template: /* html */ `
			<div class="flex flex-col gap-6 p-6">
				<div class="flex gap-4">
					<div
						v-for="label in cards"
						:key="label"
						ref="cardElements"
						class="w-40 rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4"
					>
						{{ label }}
					</div>
				</div>
				<div>
					<Button @click="play">Gather</Button>
				</div>
				<DragGather
					v-if="gather.items.value.length > 0"
					:items="gather.items.value"
					:target="gather.target.value"
					match-source-size
					@complete="gather.finish()"
				>
					<template #default="{ item }">
						<DragPreviewStack class="w-full">
							<div class="rounded-2xl border border-solid border-surface-5 bg-surface-2 p-4 shadow-lg">
								{{ item.data }}
							</div>
						</DragPreviewStack>
					</template>
				</DragGather>
			</div>
		`,
	}),
}
