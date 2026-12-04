<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'

import IconEditorModal from '@/components/ui/instance_settings/InstanceIconEditorModal.vue'
import ConfirmDeleteInstanceModal from '@/components/ui/modal/ConfirmDeleteInstanceModal.vue'
import { remove } from '@/helpers/instance'
import type { GameInstance } from '@/helpers/types'

import { useInstanceRemovalError } from './use-instance-removal-error'

const handleInstanceRemovalError = useInstanceRemovalError()

const deleteModal = ref<InstanceType<typeof ConfirmDeleteInstanceModal>>()
const iconEditorModal = ref<InstanceType<typeof IconEditorModal>>()
const instanceToDelete = ref<GameInstance | null>(null)
const iconEditorInstance = ref<GameInstance | null>(null)
const instancesToDelete = computed(() => (instanceToDelete.value ? [instanceToDelete.value] : []))

function confirmDelete(instance: GameInstance) {
	instanceToDelete.value = instance
	deleteModal.value?.show()
}

async function deleteInstance(permanently: boolean) {
	const instance = instanceToDelete.value
	if (!instance) return

	await remove(instance.id, permanently).catch((error) =>
		handleInstanceRemovalError(error, instance.name),
	)
	instanceToDelete.value = null
}

async function editIcon(instance: GameInstance) {
	iconEditorInstance.value = instance
	await nextTick()
	iconEditorModal.value?.show()
}

defineExpose({ confirmDelete, editIcon })
</script>

<template>
	<ConfirmDeleteInstanceModal
		ref="deleteModal"
		:instances="instancesToDelete"
		@delete="deleteInstance"
	/>
	<IconEditorModal
		ref="iconEditorModal"
		:instance-id="iconEditorInstance?.id"
		:config="iconEditorInstance?.icon_config"
	/>
</template>
