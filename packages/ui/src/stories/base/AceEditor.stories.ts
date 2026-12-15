import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import AceEditor from '../../components/base/AceEditor.vue'

const meta = {
	title: 'Base/AceEditor',
	component: AceEditor,
	args: {
		modelValue: '',
		lang: 'json',
		readonly: false,
	},
	render: (args) => ({
		components: { AceEditor },
		setup() {
			const value = ref('{\n\t"name": "Modrinth",\n\t"open_source": true\n}\n')
			return { args, value }
		},
		template: /*html*/ `
			<AceEditor
				v-model="value"
				:lang="args.lang"
				:readonly="args.readonly"
				class="ace-modrinth rounded-[20px]"
				style="height: 16rem; font-size: 0.875rem"
			/>
		`,
	}),
} satisfies Meta<typeof AceEditor>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	beforeEach: async () => {
		await import('ace-builds/src-noconflict/mode-json')
	},
}

export const ReadOnly: Story = {
	args: {
		readonly: true,
	},
	beforeEach: async () => {
		await import('ace-builds/src-noconflict/mode-json')
	},
}
