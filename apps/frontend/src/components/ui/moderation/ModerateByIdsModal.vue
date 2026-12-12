<script setup lang="ts">
import { CheckIcon, XIcon } from '@modrinth/assets'
import { Button, Checkbox, NewModal } from '@modrinth/ui'
import { nextTick, ref, useId, useTemplateRef } from 'vue'

import ProjectIdsInput from './ProjectIdsInput.vue'

const props = defineProps<{
	skipProcessedIds?: boolean
}>()

const emit = defineEmits<{
	apply: [projectIds: string[], skipProcessedIds: boolean]
}>()

const modalRef = useTemplateRef<InstanceType<typeof NewModal>>('modalRef')
const projectIdsInput = useTemplateRef<InstanceType<typeof ProjectIdsInput>>('projectIdsInput')
const projectIds = ref<string[]>([])
const input = ref('')
const skipProcessedIds = ref(props.skipProcessedIds ?? true)
const skipProcessedIdsId = useId()

async function show() {
	input.value = ''
	modalRef.value?.show()
	await nextTick()
	projectIdsInput.value?.focus()
}

function hide() {
	modalRef.value?.hide()
}

function apply() {
	if (!projectIdsInput.value?.validate()) return
	emit('apply', projectIds.value, skipProcessedIds.value)
	hide()
}

defineExpose({ show, hide })
</script>

<template>
	<NewModal ref="modalRef" header="Moderate by IDs" width="36rem" max-width="calc(100vw - 2rem)">
		<div class="flex flex-col gap-4">
			<ProjectIdsInput
				ref="projectIdsInput"
				v-model="projectIds"
				v-model:input="input"
				preview-description="Preview the IDs that will be moderated."
			>
				<template #footer>
					<div class="flex items-center gap-2 px-3">
						<Checkbox :id="skipProcessedIdsId" v-model="skipProcessedIds" />
						<label class="text-xs text-secondary" :for="skipProcessedIdsId">
							Skip IDs that have already been processed
						</label>
					</div>
				</template>
			</ProjectIdsInput>

			<div class="flex justify-end gap-2">
				<Button @click="hide">
					<XIcon aria-hidden="true" />
					Cancel
				</Button>
				<Button type="colored" color="brand" @click="apply">
					<CheckIcon aria-hidden="true" />
					Apply
				</Button>
			</div>
		</div>
	</NewModal>
</template>
