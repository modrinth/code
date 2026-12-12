<script setup lang="ts">
import { RightArrowIcon, UploadIcon } from '@modrinth/assets'
import { Accordion, Combobox, FileInput, Textarea } from '@modrinth/ui'
import ButtonFrame from '@modrinth/ui/src/components/base/buttons/ButtonFrame.vue'
import { computed, onBeforeUnmount, ref, useId, useTemplateRef, watch } from 'vue'

const props = defineProps<{
	disabled?: boolean
	previewDescription: string
}>()

const ids = defineModel<string[]>({ required: true })
const input = defineModel<string>('input', { required: true })
const inputId = useId()
const textareaRef = useTemplateRef<InstanceType<typeof Textarea>>('textareaRef')
const inputError = ref('')
const selectedColumn = ref('')
let fileRead = 0

const parsed = computed(() => parseProjectIds(input.value))
const columns = computed(() => (Array.isArray(parsed.value) ? null : parsed.value))
const error = computed(() =>
	parsed.value === null
		? 'All items in the array must be of the same type, strings or objects.'
		: inputError.value,
)
const projectIds = computed(() => {
	const output = parsed.value
	if (!output) return []
	const values = Array.isArray(output)
		? output
		: (output[selectedColumn.value] ?? [...Object.keys(output), ...Object.values(output).flat()])
	return [...new Set(values.filter(Boolean))]
})

watch(
	columns,
	(mapped) => {
		if (!mapped || !Object.hasOwn(mapped, selectedColumn.value)) {
			selectedColumn.value = mapped ? (Object.keys(mapped)[0] ?? '') : ''
		}
	},
	{ immediate: true },
)
watch(
	projectIds,
	(value) => {
		ids.value = value
	},
	{ immediate: true },
)

function parseProjectIds(input: string): string[] | Record<string, string[]> | null {
	let json: unknown
	try {
		json = JSON.parse(input)
	} catch {
		// Plain text and delimited files are handled below.
	}
	if (Array.isArray(json)) {
		if (json.every((item) => typeof item === 'string')) return json.map(normalizeId)
		if (!json.every((item) => item && typeof item === 'object' && !Array.isArray(item))) {
			return null
		}

		const output: Record<string, string[]> = Object.create(null)
		for (const item of json) {
			for (const [key, value] of Object.entries(item)) {
				const column = (output[key] ??= [])
				column.push(normalizeId(value))
			}
		}
		return output
	}

	const trimmed = input.trim()
	const text = trimmed.startsWith('[') && trimmed.endsWith(']') ? trimmed.slice(1, -1) : trimmed
	const lines = text.split(/\r?\n/).filter(Boolean)
	const firstLine = lines[0] ?? ''
	const delimiter = firstLine.includes('\t') ? '\t' : ','
	const headers = firstLine.split(delimiter).map((header) => header.trim())
	if (headers.filter(Boolean).length < 2 || lines.length < 2) {
		return text.split(/[,\s]+/).map(normalizeId)
	}

	const output: Record<string, string[]> = Object.create(null)
	for (const line of lines.slice(1)) {
		const values = line.split(delimiter)
		for (const [index, header] of headers.entries()) {
			if (header) (output[header] ??= []).push(normalizeId(values[index]))
		}
	}
	return output
}

function normalizeId(value: unknown): string {
	if (typeof value !== 'string') return ''
	const text = value.trim()
	const url = URL.parse(text)
	if (!url) return text
	return (
		url.searchParams.get('project') ??
		url.pathname.split('/').filter(Boolean).pop() ??
		''
	).trim()
}

function onInput() {
	fileRead++
	inputError.value = ''
}

async function onFileChange([file]: File[]) {
	if (!file || props.disabled) return
	const read = ++fileRead
	try {
		const text = await file.text()
		if (read !== fileRead || props.disabled) return
		if (text && !text.includes('\0')) {
			input.value = text
			inputError.value = ''
		} else {
			inputError.value = 'Upload a text file containing project IDs.'
		}
	} catch {
		if (read === fileRead && !props.disabled) inputError.value = 'Could not read the file.'
	}
}

function validate() {
	if (projectIds.value.length) return true
	inputError.value = 'Enter at least one project ID.'
	return false
}

onBeforeUnmount(() => {
	fileRead++
})

defineExpose({ focus: () => textareaRef.value?.focus(), validate })
</script>

<template>
	<div class="flex min-w-0 flex-col gap-4">
		<div class="flex flex-col gap-2">
			<div class="flex items-center justify-between gap-2">
				<div class="flex flex-col content-start gap-1">
					<label :for="inputId" class="text-left font-semibold text-contrast">Input IDs</label>
					<span class="text-sm text-secondary">Enter IDs or upload a file containing IDs.</span>
				</div>
				<ButtonFrame
					:as="FileInput"
					size="sm"
					accept="text/csv,text/plain,.csv,.tsv,.json"
					prompt="Upload File"
					:disabled="disabled"
					:aria-disabled="disabled || undefined"
					should-always-reset
					clear-on-change
					class="shrink-0 !gap-1"
					@change="onFileChange"
				>
					<UploadIcon aria-hidden="true" />
				</ButtonFrame>
			</div>

			<Textarea
				:id="inputId"
				ref="textareaRef"
				v-model="input"
				:rows="3"
				:error="!!error"
				:disabled="disabled"
				resize="vertical"
				placeholder="Enter IDs or links, or paste JSON, CSV, or TSV"
				wrapper-class="min-h-48 flex-col !px-0"
				:input-class="$slots.footer ? 'px-3 border-solid border-b border-surface-5' : 'px-3'"
				@input="onInput"
			>
				<template v-if="$slots.footer" #right>
					<slot name="footer" />
				</template>
			</Textarea>

			<span v-if="error" role="alert" class="text-sm font-semibold text-red">{{ error }}</span>
		</div>

		<div v-if="columns" class="flex flex-col gap-2">
			<div class="flex flex-col content-start gap-1">
				<span class="text-left font-semibold text-contrast">Column Mapping</span>
				<span class="text-sm text-secondary">Select columns to use for IDs.</span>
			</div>

			<div
				class="grid grid-cols-[1fr_auto_1fr] items-center gap-2 rounded-xl border border-solid border-surface-5 bg-surface-4 px-3 py-3"
			>
				<ButtonFrame as="span" interaction="none" aria-disabled="true">
					<span class="w-full text-left">id</span>
				</ButtonFrame>
				<RightArrowIcon class="size-5 shrink-0 text-secondary" aria-hidden="true" />
				<Combobox
					v-model="selectedColumn"
					trigger-type="outlined"
					:disabled="disabled"
					:options="[
						{ label: 'Unset', value: '' },
						...Object.keys(columns).map((item) => ({ label: item, value: item })),
					]"
				/>
			</div>
		</div>

		<Accordion button-class="p-0 w-full py-4">
			<template #title>
				<div class="flex flex-col content-start gap-1">
					<span class="text-left font-semibold text-contrast"
						>Preview ({{ projectIds.length }} IDs)</span
					>
					<span class="text-sm text-secondary">{{ previewDescription }}</span>
				</div>
			</template>

			<div class="rounded-xl border border-solid border-surface-5 bg-surface-4 pb-3">
				<div
					class="flex flex-row gap-4 rounded-t-xl border-0 border-b border-solid border-surface-5 bg-surface-4 px-3 py-2"
				>
					<span class="text-sm font-semibold text-contrast">#</span>
					<span class="text-sm font-semibold text-contrast">ID</span>
				</div>
				<div class="flex max-h-32 flex-col overflow-y-auto">
					<div v-if="projectIds.length === 0" class="flex items-center justify-center py-4">
						<span class="text-sm text-secondary">No IDs to preview</span>
					</div>
					<div
						v-for="(id, index) in projectIds"
						:key="id"
						class="flex flex-row gap-4 border-0 border-b border-solid border-surface-5 bg-surface-4 px-3 py-1"
					>
						<span class="text-sm text-secondary">{{ index + 1 }}</span>
						<span class="break-all text-sm text-contrast">{{ id }}</span>
					</div>
				</div>
			</div>
		</Accordion>
	</div>
</template>
