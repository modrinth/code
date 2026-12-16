import type { Meta, StoryObj } from '@storybook/vue3-vite'

import Avatar from '../../components/base/Avatar.vue'

const meta = {
	title: 'Base/Avatar',
	component: Avatar,
} satisfies Meta<typeof Avatar>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {}

export const WithImage: Story = {
	args: {
		src: 'https://cdn.modrinth.com/data/AANobbMI/icon.png',
		alt: 'Project icon',
	},
}

export const Circle: Story = {
	args: {
		src: 'https://cdn.modrinth.com/data/AANobbMI/icon.png',
		circle: true,
	},
}

export const AllSizes: Story = {
	render: () => ({
		components: { Avatar },
		template: /*html*/ `
			<div style="display: flex; gap: 1rem; align-items: center;">
				<Avatar src="https://cdn.modrinth.com/data/AANobbMI/icon.png" size="1.5rem" />
				<Avatar src="https://cdn.modrinth.com/data/AANobbMI/icon.png" size="2rem" />
				<Avatar src="https://cdn.modrinth.com/data/AANobbMI/icon.png" size="3rem" />
				<Avatar src="https://cdn.modrinth.com/data/AANobbMI/icon.png" size="4rem" />
			</div>
		`,
	}),
}

export const Placeholder: Story = {
	args: {
		size: '3rem',
	},
}

export const WithIcon: Story = {
	render: () => ({
		components: { Avatar },
		template: /*html*/ `
			<div style="display: flex; gap: 1rem; align-items: center;">
				<Avatar size="xs" no-shadow>
					<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
						<path d="M12 22c1.1 0 2-.9 2-2h-4a2 2 0 0 0 2 2m6-6v-5c0-3.07-1.64-5.64-4.5-6.32V4a1.5 1.5 0 0 0-3 0v.68C7.63 5.36 6 7.92 6 11v5l-2 2v1h16v-1z" />
					</svg>
				</Avatar>
				<Avatar size="3rem" circle raised>
					<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
						<path d="M12 22c1.1 0 2-.9 2-2h-4a2 2 0 0 0 2 2m6-6v-5c0-3.07-1.64-5.64-4.5-6.32V4a1.5 1.5 0 0 0-3 0v.68C7.63 5.36 6 7.92 6 11v5l-2 2v1h16v-1z" />
					</svg>
				</Avatar>
			</div>
		`,
	}),
}
