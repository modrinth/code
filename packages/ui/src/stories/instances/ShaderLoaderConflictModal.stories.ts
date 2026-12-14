import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { ref } from 'vue'

import { Button } from '../../components/base/buttons'
import ShaderLoaderConflictModal from '../../layouts/shared/content-tab/components/modals/ShaderLoaderConflictModal.vue'
import type {
	ContentCardTableItem,
	ShaderLoaderConflictVariant,
} from '../../layouts/shared/content-tab/types'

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

const irisItem: ContentCardTableItem = {
	id: 'iris',
	project: {
		id: 'YL57xq9U',
		slug: 'iris',
		title: 'Iris Shaders',
		icon_url:
			'https://cdn.modrinth.com/data/YL57xq9U/18d0e7f076d3d6ed5bedd472b853909aac5da202_96.webp',
	},
	projectLink: '/project/iris',
	version: {
		id: 'iris-version',
		version_number: '1.8.14-beta.1+1.21.1-fabric',
		file_name: 'iris-fabric-1.8.14-beta.1+mc1.21.1.jar',
	},
	owner: {
		id: 'coderbot',
		name: 'coderbot',
		type: 'user',
		link: '/user/coderbot',
	},
}

const sodiumItem: ContentCardTableItem = {
	id: 'sodium',
	project: {
		id: 'AANobbMI',
		slug: 'sodium',
		title: 'Sodium',
		icon_url:
			'https://cdn.modrinth.com/data/AANobbMI/295862f4724dc3f78df3447ad6072b2dcd3ef0c9_96.webp',
	},
	projectLink: '/project/sodium',
	version: {
		id: 'sodium-version',
		version_number: 'mc1.21.1-0.6.13-fabric',
		file_name: 'sodium-fabric-0.6.13+mc1.21.1.jar',
	},
	owner: {
		id: 'jellysquid3',
		name: 'jellysquid3',
		type: 'user',
		link: '/user/jellysquid3',
	},
}

const oculusItem: ContentCardTableItem = {
	id: 'oculus',
	project: {
		id: 'GchcoXML',
		slug: 'oculus',
		title: 'Oculus',
		icon_url:
			'https://cdn.modrinth.com/data/GchcoXML/09ef853cdfd3d467dead4faef37102535a2185d5_96.webp',
	},
	projectLink: '/project/oculus',
	version: {
		id: 'oculus-version',
		version_number: '1.20.1-1.8.0',
		file_name: 'oculus-mc1.20.1-1.8.0.jar',
	},
}

const embeddiumItem: ContentCardTableItem = {
	id: 'embeddium',
	project: {
		id: 'sk9rgfiA',
		slug: 'embeddium',
		title: 'Embeddium',
		icon_url:
			'https://cdn.modrinth.com/data/sk9rgfiA/55f9c50284f8abbbe2a485abfd6a16209201e451_96.webp',
	},
	projectLink: '/project/embeddium',
	version: {
		id: 'embeddium-version',
		version_number: '0.3.31+mc1.20.1',
		file_name: 'embeddium-0.3.31+mc1.20.1.jar',
	},
}

const optifineItem: ContentCardTableItem = {
	id: 'optifine',
	project: {
		id: 'optifine',
		slug: 'optifine',
		title: 'OptiFine',
		icon_url: null,
	},
	version: {
		id: 'optifine-file',
		version_number: 'HD U J1',
		file_name: 'OptiFine_1.21.1_HD_U_J1.jar',
	},
	external: true,
}

const optifineForgeItem: ContentCardTableItem = {
	...optifineItem,
	version: {
		id: 'optifine-forge-file',
		version_number: 'HD U I6',
		file_name: 'OptiFine_1.20.1_HD_U_I6.jar',
	},
}

const optifabricItem: ContentCardTableItem = {
	id: 'optifabric',
	project: {
		id: 'optifabric',
		slug: 'optifabric',
		title: 'OptiFabric',
		icon_url: null,
	},
	version: {
		id: 'optifabric-file',
		version_number: '1.14.3',
		file_name: 'optifabric-1.14.3.jar',
	},
	external: true,
}

interface ConflictStoryArgs {
	variant: ShaderLoaderConflictVariant
	trigger: string
	loader: ContentCardTableItem
	renderer: ContentCardTableItem
	optifine?: ContentCardTableItem
	optifabric?: ContentCardTableItem
}

function conflictStory({
	variant,
	trigger,
	loader,
	renderer,
	optifine = optifineItem,
	optifabric,
}: ConflictStoryArgs): Story {
	return {
		render: () => ({
			components: { ShaderLoaderConflictModal, Button },
			setup() {
				const modalRef = ref<InstanceType<typeof ShaderLoaderConflictModal> | null>(null)
				const confirmed = ref(false)
				return {
					modalRef,
					confirmed,
					variant,
					trigger,
					loader,
					renderer,
					optifine,
					optifabric,
					complementaryItem,
				}
			},
			template: /* html */ `
				<div class="flex flex-col items-center gap-4">
					<Button type="colored" color="orange" @click="modalRef?.show()">{{ trigger }}</Button>
					<p v-if="confirmed" class="m-0 text-sm text-secondary">Conflict resolved</p>
					<ShaderLoaderConflictModal
						ref="modalRef"
						:variant="variant"
						:shader="complementaryItem"
						:loader="loader"
						:renderer="renderer"
						:optifine="optifine"
						:optifabric="optifabric"
						@confirm="confirmed = true"
					/>
				</div>
			`,
		}),
	}
}

const meta = {
	title: 'Instances/ShaderLoaderConflictModal',
	component: ShaderLoaderConflictModal,
	parameters: {
		layout: 'centered',
	},
} satisfies Meta<typeof ShaderLoaderConflictModal>

export default meta
type Story = StoryObj<typeof meta>

export const InstallShaderOnFabric: Story = conflictStory({
	variant: 'install-shader',
	trigger: 'Install shader with OptiFine on Fabric',
	loader: irisItem,
	renderer: sodiumItem,
	optifabric: optifabricItem,
})

export const InstallShaderOnForge: Story = conflictStory({
	variant: 'install-shader',
	trigger: 'Install shader with OptiFine on Forge',
	loader: oculusItem,
	renderer: embeddiumItem,
	optifine: optifineForgeItem,
})

export const EnableOptiFine: Story = conflictStory({
	variant: 'enable-optifine',
	trigger: 'Turn OptiFine back on',
	loader: irisItem,
	renderer: sodiumItem,
	optifabric: optifabricItem,
})

export const EnableIrisAndSodium: Story = conflictStory({
	variant: 'enable-loader',
	trigger: 'Turn Iris Shaders and Sodium back on',
	loader: irisItem,
	renderer: sodiumItem,
	optifabric: optifabricItem,
})

export const EnableOculusAndEmbeddium: Story = conflictStory({
	variant: 'enable-loader',
	trigger: 'Turn Oculus and Embeddium back on',
	loader: oculusItem,
	renderer: embeddiumItem,
	optifine: optifineForgeItem,
})
