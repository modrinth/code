import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import OptiFineMissingBanner from '../../layouts/shared/content-tab/components/banners/OptiFineMissingBanner.vue'
import OptiFineRequiredModal from '../../layouts/shared/content-tab/components/modals/OptiFineRequiredModal.vue'
import type { OptiFineFile, OptiFineFileCheck } from '../../layouts/shared/content-tab/types'

const GAME_VERSION = '1.12.2'

async function validateByFileName(file: OptiFineFile): Promise<OptiFineFileCheck> {
	await new Promise((resolve) => setTimeout(resolve, 800))
	const match = /^OptiFine_(.+)_HD_U_(\w+)\.jar$/.exec(file.name)
	if (!match) return { status: 'not-optifine' }
	const [, gameVersion, edition] = match
	if (gameVersion !== GAME_VERSION) return { status: 'wrong-version', gameVersion }
	return { status: 'valid', edition: `HD U ${edition}` }
}

const meta = {
	title: 'Instances/OptiFineMissingBanner',
	component: OptiFineMissingBanner,
	parameters: {
		layout: 'padded',
	},
	args: {
		gameVersion: GAME_VERSION,
	},
} satisfies Meta<typeof OptiFineMissingBanner>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	render: (args) => ({
		components: { OptiFineMissingBanner, OptiFineRequiredModal },
		setup() {
			const modalRef = ref<InstanceType<typeof OptiFineRequiredModal> | null>(null)
			const added = ref<string | null>(null)
			function handleConfirm(file: OptiFineFile) {
				added.value = file.name
			}
			return { args, modalRef, added, handleConfirm, validateByFileName }
		},
		template: /* html */ `
			<div class="flex max-w-3xl flex-col gap-4">
				<OptiFineMissingBanner v-if="!added" v-bind="args" @add="modalRef?.show()" />
				<p v-else class="m-0 text-sm text-secondary">Added {{ added }}</p>
				<OptiFineRequiredModal
					ref="modalRef"
					:game-version="args.gameVersion"
					:validate-file="validateByFileName"
					@confirm="handleConfirm"
				/>
			</div>
		`,
	}),
}
