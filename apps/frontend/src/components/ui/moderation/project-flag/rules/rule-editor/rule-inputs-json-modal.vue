<template>
	<Button
		type="quiet"
		size="sm"
		:aria-label="`Edit JSON for ${label}`"
		:disabled="disabled"
		@click="open"
	>
		<CodeXmlIcon aria-hidden="true" />
		Edit JSON
	</Button>
	<NewModal ref="modal" :header="`Edit ${label} JSON`" width="1200px" max-width="1200px" scrollable>
		<div
			class="grid min-w-0 items-start gap-4 [--json-editor-height:clamp(12rem,62dvh,1000px)] sm:grid-cols-[300px_minmax(0,1fr)]"
		>
			<aside
				aria-label="JSON schema"
				tabindex="0"
				class="max-h-56 min-w-0 space-y-3 overflow-y-auto sm:max-h-[var(--json-editor-height)]"
			>
				<h3 class="m-0 text-sm font-semibold text-contrast">Schema</h3>
				<div
					role="region"
					aria-label="Example JSON"
					tabindex="0"
					class="min-w-0 overflow-x-auto whitespace-nowrap rounded-lg border border-solid border-surface-4 bg-surface-1 p-3 font-mono text-xs leading-relaxed text-primary"
				>
					<code>[</code>
					<div class="min-w-max pl-3">
						<code>{{ '{' }}</code>
						<div class="pl-3">
							<SchemaField
								v-for="([name, value], index) in exampleFields"
								:key="name"
								:name="name"
								:value="value"
								:trailing-comma="index < exampleFields.length - 1"
								open-by-default
							/>
						</div>
						<code>{{ '}' }}</code>
					</div>
					<code>]</code>
				</div>
				<slot />
			</aside>
			<div class="flex min-w-0 flex-col gap-2">
				<JsonEditor
					v-model="json"
					:label="`${label} JSON`"
					height="var(--json-editor-height)"
					:disabled="Boolean(disabled)"
					:error="typeof parsed === 'string'"
				/>
				<p v-if="typeof parsed === 'string'" role="alert" class="m-0 break-words text-sm text-red">
					{{ parsed }}
				</p>
			</div>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button @click="modal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="disabled || typeof parsed === 'string'"
					@click="apply"
				>
					Apply changes
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts" generic="T">
import type { ProjectFlagValue } from '@modrinth/api-client'
import { CodeXmlIcon } from '@modrinth/assets'
import { Button, NewModal } from '@modrinth/ui'
import { computed, ref, useTemplateRef } from 'vue'

import JsonEditor from '~/components/copyright-archives/components/JsonEditor.vue'

import SchemaField from './input-schema/field.vue'

const rows = defineModel<T[]>({ required: true })
const props = defineProps<{
	label: string
	disabled?: boolean
	example: Record<string, ProjectFlagValue>
	parse: (value: unknown) => T[] | string
}>()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const json = ref('')
let initialJson = ''
const exampleFields = computed(() => Object.entries(props.example))
const parsed = computed(() => {
	let value: unknown
	try {
		value = JSON.parse(json.value)
	} catch (error) {
		return error instanceof SyntaxError ? error.message : 'Enter valid JSON.'
	}
	return props.parse(value)
})

function open() {
	initialJson = JSON.stringify(rows.value, null, '\t')
	json.value = initialJson
	modal.value?.show()
}

function apply() {
	const value = parsed.value
	if (props.disabled || typeof value === 'string') return
	if (JSON.stringify(value, null, '\t') !== initialJson) rows.value = value
	modal.value?.hide()
}
</script>
