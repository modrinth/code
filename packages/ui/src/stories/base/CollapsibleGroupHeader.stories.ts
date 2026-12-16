import { EditIcon, TrashIcon } from '@modrinth/assets'
import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import IconButton from '../../components/base/buttons/IconButton.vue'
import CollapsibleGroupHeader from '../../components/base/CollapsibleGroupHeader.vue'

const meta = {
	title: 'Base/CollapsibleGroupHeader',
	component: CollapsibleGroupHeader,
	render: (args) => ({
		components: { CollapsibleGroupHeader },
		setup() {
			const open = ref(true)
			return { args, open }
		},
		template: /* html */ `
			<CollapsibleGroupHeader v-bind="args" :open="open" @toggle="open = !open" />
		`,
	}),
} satisfies Meta<typeof CollapsibleGroupHeader>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		title: 'My group',
		count: 12,
	},
}

export const AllVariants: StoryObj = {
	render: () => ({
		components: { CollapsibleGroupHeader, IconButton, EditIcon, TrashIcon },
		setup() {
			const open = ref(true)
			return { open }
		},
		template: /* html */ `
			<div class="flex flex-col gap-4">
				<CollapsibleGroupHeader title="Plain toggle" :count="4" :open="open" @toggle="open = !open" />
				<CollapsibleGroupHeader
					title="Icon button toggle"
					:count="8"
					:open="open"
					toggle-variant="icon-button"
					@toggle="open = !open"
				/>
				<CollapsibleGroupHeader title="Editable with actions" :count="2" :open="open" editable @toggle="open = !open">
					<template #actions="{ startEditing }">
						<IconButton label="Edit group name" type="quiet" size="sm" @click.stop="startEditing">
							<EditIcon />
						</IconButton>
						<IconButton label="Delete group" type="quiet" size="sm" @click.stop>
							<TrashIcon />
						</IconButton>
					</template>
				</CollapsibleGroupHeader>
				<CollapsibleGroupHeader title="" :count="0" :open="open" @toggle="open = !open">
					<template #title>
						<span class="text-base font-semibold text-primary">Custom title slot</span>
					</template>
				</CollapsibleGroupHeader>
			</div>
		`,
	}),
}
