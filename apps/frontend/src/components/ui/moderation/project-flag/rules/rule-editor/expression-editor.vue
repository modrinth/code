<template>
	<div
		class="relative overflow-hidden"
		:class="{
			'rounded-[20px] border border-solid border-surface-4': !frameless,
			'source-editor bg-surface-2': variant === 'source',
			'bg-surface-1': variant !== 'source',
		}"
		:style="{ height }"
	>
		<component
			:is="resolvedRuntime.component"
			v-if="resolvedRuntime"
			v-model="model"
			lang="rhai"
			:options="editorOptions"
			:style="{ fontSize: variant === 'source' ? '13px' : '0.875rem' }"
			class="ace-modrinth h-full"
			@init="onEditorInit"
		/>
		<div
			v-else-if="loadFailed"
			role="alert"
			class="flex h-full flex-col items-center justify-center gap-3"
		>
			<p class="m-0 text-red">The Rhai editor could not be loaded.</p>
			<Button @click="loadEditor">Try again</Button>
		</div>
		<div v-else role="status" class="flex h-full items-center justify-center gap-2 text-secondary">
			<LoaderCircleIcon class="animate-spin" />
			Loading Rhai editor…
		</div>
		<RhaiFindBar v-if="editorInstance" :editor="editorInstance" />
	</div>
</template>

<script setup lang="ts">
import type { SaveProjectFlagModuleRequest } from '@modrinth/api-client'
import { LoaderCircleIcon } from '@modrinth/assets'
import { Button } from '@modrinth/ui'
import type { Ace } from 'ace-builds'
import { computed, onMounted, ref, shallowRef, watch, watchEffect } from 'vue'

import { loadRhaiEditor, type RhaiEditorRuntime } from './rhai-editor-runtime'
import RhaiFindBar from './rhai-find-bar.vue'

const model = defineModel<string>({ required: true })
const props = withDefaults(
	defineProps<{
		id: string
		disabled?: boolean
		errorId?: string
		frameless?: boolean
		height?: string
		label?: string
		lineNumberDigits?: number
		variant?: 'default' | 'source'
		wordWrap?: boolean
		modules?: SaveProjectFlagModuleRequest[]
		runtime?: RhaiEditorRuntime
	}>(),
	{ wordWrap: true, label: 'Rhai expression' },
)
const localRuntime = shallowRef<RhaiEditorRuntime>()
const resolvedRuntime = computed(() => props.runtime ?? localRuntime.value)
const loadFailed = ref(false)
const editorInput = shallowRef<HTMLTextAreaElement>()
const renderer = shallowRef<Ace.VirtualRenderer>()
const editorInstance = shallowRef<Ace.Editor>()
const rhaiOptions = computed(() => resolvedRuntime.value?.createOptions(() => props.modules ?? []))
const editorOptions = computed(() => ({
	...rhaiOptions.value,
	enableKeyboardAccessibility: true,
	readOnly: props.disabled ?? false,
	wrap: props.wordWrap,
}))

async function loadEditor() {
	loadFailed.value = false
	try {
		localRuntime.value = await loadRhaiEditor()
	} catch {
		loadFailed.value = true
	}
}

function onEditorInit(editor: Ace.Editor) {
	editorInstance.value = editor
	if (props.variant === 'source') {
		editor.session.gutterRenderer = {
			getText: (_session: Ace.EditSession, row: number) => row + 1,
			getWidth: (
				_session: Ace.EditSession,
				lastLine: number | string,
				config: Ace.VirtualRenderer['layerConfig'],
			) => Math.max(String(lastLine).length, props.lineNumberDigits ?? 1) * config.characterWidth,
		}
		renderer.value = editor.renderer
		editor.renderer.setPadding(16)
		editor.renderer.setScrollMargin(12, 12)
		editor.resize(true)
	}
	const input = editor.textInput.getElement()
	input.id = props.id
	input.setAttribute('aria-label', props.label)
	editorInput.value = input
}

watch(
	() => props.lineNumberDigits,
	() => renderer.value?.updateFull(),
	{ flush: 'post' },
)

watchEffect(() => {
	const input = editorInput.value
	if (!input) return
	if (props.errorId) {
		input.setAttribute('aria-describedby', props.errorId)
		input.setAttribute('aria-invalid', 'true')
	} else {
		input.removeAttribute('aria-describedby')
		input.removeAttribute('aria-invalid')
	}
})

onMounted(() => {
	if (!props.runtime) void loadEditor()
})
</script>

<style scoped>
.source-editor :deep(.ace-modrinth) {
	background: var(--surface-2);
	line-height: 1.6;
}

.source-editor :deep(.ace_gutter) {
	border-right: 1px solid var(--surface-3);
	background: var(--surface-2);
	color: var(--color-text-secondary);
}

.source-editor :deep(.ace_gutter-cell) {
	padding-inline: 1rem;
}

.source-editor :deep(.ace_marker-layer .ace_active-line),
.source-editor :deep(.ace_gutter-active-line) {
	background: var(--surface-3);
}
</style>
