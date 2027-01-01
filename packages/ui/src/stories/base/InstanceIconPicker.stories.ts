import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import InstanceIconPicker from '../../components/base/InstanceIconPicker.vue'

const meta = {
	title: 'Base/InstanceIconPicker',
	component: InstanceIconPicker,
	parameters: { layout: 'padded' },
} satisfies Meta<typeof InstanceIconPicker>

export default meta

type Story = StoryObj<typeof meta>

export const Empty: Story = {
	render: () => ({
		components: { InstanceIconPicker },
		setup() {
			const src = ref<string | null>(null)
			const randomizing = ref(false)
			return { src, randomizing }
		},
		template: `
			<InstanceIconPicker
				:src="src"
				:randomizing="randomizing"
				@remove="src = null"
			/>
		`,
	}),
}

export const WithIcon: Story = {
	render: () => ({
		components: { InstanceIconPicker },
		setup() {
			const src = ref<string | null>('https://cdn.modrinth.com/data/AANobbMI/icon.png')
			const randomizing = ref(false)
			return { src, randomizing }
		},
		template: `
			<InstanceIconPicker
				:src="src"
				:randomizing="randomizing"
				@remove="src = null"
			/>
		`,
	}),
}

export const Randomizing: Story = {
	args: {
		src: 'https://cdn.modrinth.com/data/AANobbMI/icon.png',
		randomizing: true,
	},
}
