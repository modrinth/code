<template>
	<li ref="row" class="module-row flex min-w-0 items-center gap-1">
		<div class="flex min-w-0 flex-1 items-center">
			<InlineEditableText
				v-show="isEditing"
				ref="nameInput"
				:model-value="module.name"
				placeholder="Untitled module"
				edit-label="Edit module name"
				activation-mode="manual"
				input-class="!rounded-none"
				class="w-full min-w-0 font-mono text-sm text-primary"
				:on-change="commitName"
			/>
			<button
				v-if="!isEditing"
				type="button"
				class="custom-focus-indicator min-w-0 cursor-pointer break-all border-0 bg-transparent px-0 py-0.5 text-left font-mono text-sm text-link hover:underline focus-visible:underline focus-visible:decoration-brand focus-visible:decoration-2 focus-visible:underline-offset-2"
				:disabled="disabled"
				@click="emit('open')"
			>
				{{ label }}
			</button>
		</div>
		<TeleportOverflowMenu
			type="quiet"
			size="xs"
			class="module-actions !size-6 shrink-0"
			:label="`Actions for ${label}`"
			:disabled="disabled"
			:options="menuOptions"
		>
			<MoreHorizontalIcon aria-hidden="true" />
		</TeleportOverflowMenu>
		<slot name="preview" />
	</li>
</template>

<script setup lang="ts">
import type { SaveProjectFlagModuleRequest } from '@modrinth/api-client'
import { EditIcon, MoreHorizontalIcon, TrashIcon } from '@modrinth/assets'
import { type ButtonMenuOption, InlineEditableText, TeleportOverflowMenu } from '@modrinth/ui'
import { computed, nextTick, useTemplateRef } from 'vue'

export interface ModuleListEntry extends SaveProjectFlagModuleRequest {
	id: number
}

const props = defineProps<{
	module: ModuleListEntry
	disabled?: boolean
	rename: (name: string) => Promise<boolean>
}>()
const emit = defineEmits<{ open: []; delete: [] }>()
const row = useTemplateRef<HTMLElement>('row')
const nameInput = useTemplateRef<InstanceType<typeof InlineEditableText>>('nameInput')
const moduleId = computed(() => props.module.id)
const label = computed(() => props.module.name || 'Untitled module')
const isEditing = computed(() => Boolean(nameInput.value?.isEditing))
const menuOptions: ButtonMenuOption[] = [
	{ id: 'rename', label: 'Rename', icon: EditIcon, action: () => void startEditing() },
	{ id: 'delete', label: 'Delete', icon: TrashIcon, tone: 'red', action: () => emit('delete') },
]
let pendingRename: Promise<boolean> | undefined

async function startEditing() {
	if (props.disabled) return
	await nameInput.value?.startEditing()
	row.value?.scrollIntoView({ block: 'nearest' })
}

async function finishEditing() {
	row.value?.querySelector('input')?.blur()
	const accepted = await pendingRename
	await nextTick()
	return accepted !== false && !isEditing.value
}

async function commitName(name: string) {
	pendingRename = props.rename(name)
	try {
		return await pendingRename
	} finally {
		pendingRename = undefined
	}
}

defineExpose({ moduleId, isEditing, startEditing, finishEditing })
</script>

<style scoped>
@media (hover: hover) {
	.module-row:not(:hover):not(:focus-within) .module-actions:not([aria-expanded='true']) {
		opacity: 0;
	}
}
</style>
