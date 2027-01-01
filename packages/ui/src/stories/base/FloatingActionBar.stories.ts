import { DownloadIcon, TrashIcon } from '@modrinth/assets'
import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import AvatarStack from '../../components/base/AvatarStack.vue'
import Button from '../../components/base/buttons/Button.vue'
import FloatingActionBar from '../../components/base/FloatingActionBar.vue'
import FloatingActionBarDivider from '../../components/base/FloatingActionBarDivider.vue'

const projects = [
	{ id: 'AANobbMI', name: 'Sodium', iconUrl: 'https://cdn.modrinth.com/data/AANobbMI/icon.png' },
	{
		id: 'P7dR8mSH',
		name: 'Fabric API',
		iconUrl: 'https://cdn.modrinth.com/data/P7dR8mSH/icon.png',
	},
	{ id: 'gvQqBUqZ', name: 'Lithium', iconUrl: 'https://cdn.modrinth.com/data/gvQqBUqZ/icon.png' },
	{ id: 'YL57xq9U', name: 'Iris Shaders' },
	{ id: 'mOgUt4GM', name: 'Mod Menu' },
]

const meta = {
	title: 'Base/FloatingActionBar',
	component: FloatingActionBar,
	render: (args) => ({
		components: { FloatingActionBar, Button, FloatingActionBarDivider, DownloadIcon, TrashIcon },
		setup() {
			return { args }
		},
		template: /* html */ `
			<FloatingActionBar v-bind="args">
				<div class="ml-auto flex items-center gap-0.5">
					<Button type="quiet">
						<DownloadIcon />
						<span class="bar-label">Download</span>
					</Button>
					<FloatingActionBarDivider />
					<Button type="quiet" color="red" interaction="filled">
						<TrashIcon />
						<span class="bar-label">Delete</span>
					</Button>
				</div>
			</FloatingActionBar>
		`,
	}),
} satisfies Meta<typeof FloatingActionBar>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		shown: true,
		inline: true,
		selectedCount: 3,
	},
}

export const SelectionStates: StoryObj = {
	render: () => ({
		components: { FloatingActionBar, AvatarStack, Button, FloatingActionBarDivider, TrashIcon },
		setup() {
			const selected = ref(projects.slice())
			return { selected, projects }
		},
		template: /* html */ `
			<div class="flex flex-col gap-4">
				<FloatingActionBar shown inline :selected-count="12" />
				<FloatingActionBar
					shown
					inline
					:selected-count="selected.length"
					:selected-label="selected.length + ' projects selected'"
					@clear="selected = selected.length ? [] : projects.slice()"
				>
					<template #selection-prefix>
						<AvatarStack :items="selected" />
					</template>
					<div class="ml-auto">
						<Button type="quiet" color="red" interaction="filled">
							<TrashIcon />
							<span class="bar-label">Delete</span>
						</Button>
					</div>
				</FloatingActionBar>
				<FloatingActionBar shown inline :selected-count="4" clear-disabled />
			</div>
		`,
	}),
}
