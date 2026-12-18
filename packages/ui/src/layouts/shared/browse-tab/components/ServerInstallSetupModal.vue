<script setup lang="ts">
import { useTemplateRef } from 'vue'

import type { LoaderManifestResolver } from '#ui/components/flows/creation-flow-modal/creation-flow-context'
import CreationFlowModal from '#ui/components/flows/creation-flow-modal/index.vue'

import type { ServerInstall, ServerSetupModalHandle } from '../composables/use-server-install'

const SERVER_LOADERS = ['vanilla', 'fabric', 'neoforge', 'forge', 'quilt', 'paper', 'purpur']

defineProps<{
	serverInstall: ServerInstall
	getProjectVersions?: (projectId: string) => Promise<{ id: string }[]>
	getLoaderManifest?: LoaderManifestResolver
}>()

const modal = useTemplateRef('modal')

defineExpose<ServerSetupModalHandle>({
	show: () => modal.value?.show(),
	hide: () => modal.value?.hide(),
	get ctx() {
		return modal.value?.ctx ?? null
	},
})
</script>

<template>
	<CreationFlowModal
		v-if="serverInstall.from.value !== 'onboarding'"
		ref="modal"
		:type="serverInstall.from.value === 'reset-server' ? 'reset-server' : 'server-onboarding'"
		:available-loaders="SERVER_LOADERS"
		show-snapshot-toggle
		:on-back="serverInstall.onFlowBack"
		:get-project-versions="getProjectVersions"
		:get-loader-manifest="getLoaderManifest"
		@hide="serverInstall.onFlowHide"
		@create="serverInstall.onFlowCreate"
	/>
</template>
