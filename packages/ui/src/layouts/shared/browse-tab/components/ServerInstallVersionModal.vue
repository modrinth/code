<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { computed, nextTick, useTemplateRef, watch } from 'vue'

import ContentUpdaterModal from '#ui/layouts/shared/content-tab/components/modals/content-updater-modal/index.vue'

import type { ServerInstall } from '../composables/use-server-install'

const props = defineProps<{
	serverInstall: ServerInstall
}>()

const { target, versions, initialVersionId, loadingChangelog, requestId, platform, isSetup } =
	props.serverInstall.versionPicker

const modal = useTemplateRef('modal')

const project = computed(() => target.value?.project)
const contentType = computed(() => target.value?.request.contentType)
const gameVersion = computed(() => (isSetup.value ? '' : (platform.value.gameVersion ?? '')))
const loader = computed(() => (isSetup.value ? '' : (platform.value.loader ?? '')))

watch(requestId, async () => {
	await nextTick()
	modal.value?.show(initialVersionId.value)
})

function onUpdate(version: Labrinth.Versions.v2.Version) {
	modal.value?.hide()
	void props.serverInstall.versionPicker.install(version)
}
</script>

<template>
	<ContentUpdaterModal
		ref="modal"
		mode="install"
		:versions="versions"
		:current-game-version="gameVersion"
		:current-loader="loader"
		current-version-id=""
		:is-app="false"
		:project-type="contentType"
		:project-icon-url="project?.icon_url ?? undefined"
		:project-name="project?.name || project?.title"
		:loading-changelog="loadingChangelog"
		@version-select="(version) => serverInstall.versionPicker.loadChangelog(version)"
		@version-hover="(version) => serverInstall.versionPicker.loadChangelog(version, false)"
		@cancel="serverInstall.versionPicker.cancel"
		@update="onUpdate"
	/>
</template>
