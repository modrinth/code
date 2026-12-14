import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import { Button } from '../../components/base/buttons'
import OptiFineRequiredModal from '../../layouts/shared/content-tab/components/modals/OptiFineRequiredModal.vue'
import type {
	ContentCardTableItem,
	OptiFineFile,
	OptiFineFileCheck,
} from '../../layouts/shared/content-tab/types'

const GAME_VERSION = '1.12.2'

const complementaryItem: ContentCardTableItem = {
	id: 'complementary-reimagined',
	project: {
		id: 'HVnmMxH1',
		slug: 'complementary-reimagined',
		title: 'Complementary Shaders - Reimagined',
		icon_url:
			'https://cdn.modrinth.com/data/HVnmMxH1/79cb7c8123bbc54945305b2ebad6b8881efdf5f8_96.webp',
	},
	projectType: 'shader',
	projectLink: '/project/complementary-reimagined',
	version: {
		id: 'complementary-version',
		version_number: 'r5.4',
		file_name: 'ComplementaryReimagined_r5.4.zip',
	},
	owner: {
		id: 'emingt',
		name: 'EminGT',
		type: 'user',
		link: '/user/EminGT',
	},
}

async function validateByFileName(file: OptiFineFile): Promise<OptiFineFileCheck> {
	await new Promise((resolve) => setTimeout(resolve, 800))
	const match = /^OptiFine_(.+)_HD_U_(\w+)\.jar$/.exec(file.name)
	if (!match) return { status: 'not-optifine' }
	const [, gameVersion, edition] = match
	if (gameVersion !== GAME_VERSION) return { status: 'wrong-version', gameVersion }
	return { status: 'valid', edition: `HD U ${edition}` }
}

function requiredStory(trigger: string, shader?: ContentCardTableItem): Story {
	return {
		render: () => ({
			components: { OptiFineRequiredModal, Button },
			setup() {
				const modalRef = ref<InstanceType<typeof OptiFineRequiredModal> | null>(null)
				const result = ref<string | null>(null)
				function handleConfirm(file: OptiFineFile) {
					result.value = `Confirmed with ${file.name}`
				}
				return {
					modalRef,
					result,
					handleConfirm,
					trigger,
					shader,
					gameVersion: GAME_VERSION,
					validateByFileName,
				}
			},
			template: /* html */ `
				<div class="flex flex-col items-center gap-4">
					<Button type="colored" color="brand" @click="modalRef?.show()">{{ trigger }}</Button>
					<p class="m-0 max-w-md text-center text-sm text-secondary">
						The story checks file names: OptiFine_1.12.2_HD_U_G5.jar is accepted, OptiFine_1.20.1_HD_U_I6.jar is the wrong version, and any other .jar isn't OptiFine.
					</p>
					<p v-if="result" class="m-0 text-sm text-secondary">{{ result }}</p>
					<OptiFineRequiredModal
						ref="modalRef"
						:game-version="gameVersion"
						:shader="shader"
						:validate-file="validateByFileName"
						@confirm="handleConfirm"
					/>
				</div>
			`,
		}),
	}
}

const meta = {
	title: 'Instances/OptiFineRequiredModal',
	component: OptiFineRequiredModal,
	parameters: {
		layout: 'centered',
	},
} satisfies Meta<typeof OptiFineRequiredModal>

export default meta
type Story = StoryObj<typeof meta>

export const InstallShader: Story = requiredStory(
	'Install shader on Forge 1.12.2',
	complementaryItem,
)

export const AddOptiFine: Story = requiredStory('Add OptiFine from the Shaders tab banner')
