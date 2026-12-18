import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import ComboboxSnapshotToggle from '../../components/base/ComboboxSnapshotToggle.vue'

const meta = {
	title: 'Base/ComboboxSnapshotToggle',
	component: ComboboxSnapshotToggle,
	render: (args) => ({
		components: { ComboboxSnapshotToggle },
		setup() {
			const showAll = ref(args.modelValue ?? false)
			return { args, showAll }
		},
		template: /* html */ `
			<div class="w-72 rounded-xl bg-surface-3">
				<ComboboxSnapshotToggle v-bind="args" v-model="showAll" />
			</div>
		`,
	}),
} satisfies Meta<typeof ComboboxSnapshotToggle>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		modelValue: false,
	},
}

export const AllStates: StoryObj = {
	render: () => ({
		components: { ComboboxSnapshotToggle },
		setup() {
			const hidden = ref(false)
			const shown = ref(true)
			const disabled = ref(false)
			return { hidden, shown, disabled }
		},
		template: /* html */ `
			<div class="flex w-72 flex-col gap-4">
				<div class="rounded-xl bg-surface-3"><ComboboxSnapshotToggle v-model="hidden" /></div>
				<div class="rounded-xl bg-surface-3"><ComboboxSnapshotToggle v-model="shown" /></div>
				<div class="rounded-xl bg-surface-3"><ComboboxSnapshotToggle v-model="disabled" disabled /></div>
			</div>
		`,
	}),
}
