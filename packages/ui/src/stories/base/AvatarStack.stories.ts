import type { Meta, StoryObj } from '@storybook/vue3-vite'

import AvatarStack from '../../components/base/AvatarStack.vue'

const items = [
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
	title: 'Base/AvatarStack',
	component: AvatarStack,
} satisfies Meta<typeof AvatarStack>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		items,
	},
}

export const AllCounts: StoryObj = {
	render: () => ({
		components: { AvatarStack },
		setup() {
			return { items }
		},
		template: /* html */ `
			<div class="flex flex-col gap-4">
				<AvatarStack :items="items.slice(0, 1)" />
				<AvatarStack :items="items.slice(0, 3)" />
				<AvatarStack :items="items" />
			</div>
		`,
	}),
}
