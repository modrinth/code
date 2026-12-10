<script setup lang="ts">
import { MinusIcon, PlusIcon } from '@modrinth/assets'
import { ref, watch } from 'vue'

import { IconButton } from '#ui/components/base/buttons'
import { Input } from '#ui/components/base/inputs'

defineOptions({ inheritAttrs: false })

const props = defineProps<{ modelValue: number }>()

const emit = defineEmits<{
	'update:modelValue': [value: number]
}>()

const draft = ref(`${props.modelValue}%`)

watch(() => props.modelValue, restore)

function restore() {
	draft.value = `${props.modelValue}%`
}

function update(value: number) {
	const normalized = Math.min(200, Math.max(50, Math.round(value)))
	draft.value = `${normalized}%`
	if (normalized !== props.modelValue) emit('update:modelValue', normalized)
}

function commit() {
	const text = draft.value.replace(/%$/, '').trim()
	if (text && Number.isFinite(Number(text))) update(Number(text))
	else restore()
}
</script>

<template>
	<div
		class="inline-flex items-center [&>*:not(:first-child)]:rounded-l-none [&>*:not(:last-child)]:rounded-r-none"
	>
		<IconButton
			label="Zoom out"
			:circular="false"
			:disabled="modelValue <= 50"
			@mousedown.prevent
			@click="update(modelValue - 10)"
		>
			<MinusIcon aria-hidden="true" />
		</IconButton>
		<Input
			v-bind="$attrs"
			v-model="draft"
			type="text"
			inputmode="decimal"
			appearance="button"
			class="w-20 !border-y-surface-5 focus-within:relative focus-within:z-10"
			input-class="text-center"
			:aria-label="$attrs['aria-labelledby'] ? undefined : 'App zoom'"
			@blur="commit"
			@keydown.enter.prevent="commit"
			@keydown.esc.prevent.stop="restore"
		/>
		<IconButton
			label="Zoom in"
			:circular="false"
			:disabled="modelValue >= 200"
			@mousedown.prevent
			@click="update(modelValue + 10)"
		>
			<PlusIcon aria-hidden="true" />
		</IconButton>
	</div>
</template>
