import type { Meta, StoryObj } from '@storybook/vue3-vite'

import ModerationProjectIdsInput from '~/components/ui/moderation/ModerationProjectIdsInput.vue'

const meta = {
	title: 'Website/Moderation/ModerationProjectIdsInput',
	component: ModerationProjectIdsInput,
} satisfies Meta<typeof ModerationProjectIdsInput>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	args: {
		modelValue: [],
		input: '',
		previewDescription: 'Preview the IDs that will be moderated.',
	},
}
