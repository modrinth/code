import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import GroupMenu, { type GroupOption } from '../../components/base/GroupMenu.vue'

const meta = {
	title: 'Base/GroupMenu',
	component: GroupMenu,
} satisfies Meta<typeof GroupMenu>

export default meta

export const Default: StoryObj = {
	render: () => ({
		components: { GroupMenu },
		setup() {
			const options: GroupOption[] = [
				{ value: 'custom', label: 'Custom groups' },
				{ value: 'environment', label: 'Environment' },
				{ value: 'none', label: 'No grouping' },
			]
			const groupBy = ref('none')
			return { options, groupBy }
		},
		template: /* html */ `
			<div class="flex justify-end">
				<GroupMenu v-model="groupBy" :options="options" />
			</div>
		`,
	}),
}
