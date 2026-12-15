<template>
	<div ref="container" />
</template>

<script setup lang="ts">
import '#ui/utils/ace-theme'

import { useResizeObserver } from '@vueuse/core'
import type { Ace } from 'ace-builds'
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

import ace from '#ui/utils/ace-core'

const model = defineModel<string>({ required: true })

const props = withDefaults(
	defineProps<{
		lang?: string
		readonly?: boolean
		options?: Partial<Ace.EditorOptions>
	}>(),
	{
		lang: 'text',
		readonly: false,
		options: undefined,
	},
)

const emit = defineEmits<{
	init: [editor: Ace.Editor]
}>()

const container = useTemplateRef('container')
let editor: Ace.Editor | null = null
let isSettingValue = false

onMounted(() => {
	if (!container.value) return

	const instance = ace.edit(container.value, {
		value: model.value,
		mode: `ace/mode/${props.lang}`,
		theme: 'ace/theme/modrinth',
		readOnly: props.readonly,
		printMargin: false,
		useWorker: false,
		...props.options,
	})
	instance.on('change', () => {
		if (isSettingValue) return
		model.value = instance.getValue()
	})
	editor = instance
	emit('init', instance)
})

onBeforeUnmount(() => {
	editor?.destroy()
	editor = null
})

useResizeObserver(container, () => editor?.resize())

watch(model, (value) => {
	if (!editor || editor.getValue() === value) return
	isSettingValue = true
	try {
		editor.setValue(value, 1)
	} finally {
		isSettingValue = false
	}
})

watch(
	() => props.lang,
	(lang) => editor?.setOption('mode', `ace/mode/${lang}`),
)

watch(
	() => props.readonly,
	(readonly) => editor?.setReadOnly(readonly),
)

watch(
	() => props.options,
	(options) => {
		if (options) editor?.setOptions(options)
	},
)
</script>
