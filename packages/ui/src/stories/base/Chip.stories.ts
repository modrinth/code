import { ClientIcon, getLoaderIcon } from '@modrinth/assets'
import type { Meta, StoryObj } from '@storybook/vue3-vite'

import Chip from '../../components/base/Chip.vue'

const meta = {
	title: 'Base/Chip',
	component: Chip,
	render: (args) => ({
		components: { Chip },
		setup() {
			return { args }
		},
		template: /*html*/ `
			<Chip v-bind="args">1.21.1</Chip>
		`,
	}),
} satisfies Meta<typeof Chip>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {}

export const WithIcon: Story = {
	args: {
		icon: ClientIcon,
	},
}

export const WithColoredIcon: Story = {
	render: () => ({
		components: { Chip },
		setup() {
			return { icon: getLoaderIcon('fabric') }
		},
		template: /*html*/ `
			<Chip :icon="icon" icon-color="var(--color-platform-fabric)">Fabric</Chip>
		`,
	}),
}
