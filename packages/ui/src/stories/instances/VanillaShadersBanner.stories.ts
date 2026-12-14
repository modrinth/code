import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import { Button } from '../../components/base/buttons'
import VanillaShadersBanner from '../../layouts/shared/content-tab/components/banners/VanillaShadersBanner.vue'

const meta = {
	title: 'Instances/VanillaShadersBanner',
	component: VanillaShadersBanner,
	parameters: {
		layout: 'padded',
	},
} satisfies Meta<typeof VanillaShadersBanner>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	render: () => ({
		components: { VanillaShadersBanner, Button },
		setup() {
			const visible = ref(true)
			return { visible }
		},
		template: /* html */ `
			<div class="flex max-w-3xl flex-col gap-4">
				<VanillaShadersBanner v-if="visible" @dismiss="visible = false" />
				<div v-else>
					<Button type="outlined" @click="visible = true">Show again</Button>
				</div>
			</div>
		`,
	}),
}
