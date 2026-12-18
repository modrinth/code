<template>
	<span v-if="scalar" :class="[scalarClass, { 'col-span-full': subgrid }]">
		<a
			v-if="scalar.kind === 'link'"
			:href="scalar.href"
			target="_blank"
			rel="noopener noreferrer"
			class="text-link"
			>{{ scalar.text }}</a
		>
		<template v-else>{{ scalar.text }}</template>
	</span>
	<div
		v-else-if="scalarEntries.length || nestedBlocks.length"
		class="min-w-0"
		:class="
			subgrid ? 'col-span-full grid grid-cols-subgrid [row-gap:inherit]' : 'flex flex-col gap-1'
		"
	>
		<dl
			v-if="scalarEntries.length"
			class="m-0 min-w-0"
			:class="subgrid ? 'contents' : 'grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-1'"
		>
			<template v-for="[key, entry] in scalarEntries" :key="key">
				<dt class="text-secondary">{{ evidenceLabel(key) }}</dt>
				<dd class="m-0 min-w-0 text-primary [overflow-wrap:anywhere]">
					<!-- eslint-disable-next-line vue/no-undef-components -- recursive self-reference -->
					<EvidenceValue :value="entry" :name="key" />
				</dd>
			</template>
		</dl>
		<section
			v-for="block in nestedBlocks"
			:key="block.key"
			class="flex min-w-0 flex-col gap-1.5"
			:class="{ 'col-span-full': subgrid }"
		>
			<h5 class="m-0 text-xs font-normal text-secondary">{{ evidenceLabel(block.key) }}</h5>
			<div
				class="relative min-w-0 overflow-hidden rounded-lg bg-surface-3 p-2"
				:class="{ 'pb-7': expanded.has(block.key) }"
			>
				<pre
					class="!m-0 w-full whitespace-pre-wrap break-words !rounded-none !border-0 !bg-transparent !p-0 font-mono !text-primary"
					>{{ expanded.has(block.key) ? block.json : block.preview }}</pre
				>
				<div
					v-if="block.clipped && !expanded.has(block.key)"
					class="pointer-events-none absolute inset-x-0 bottom-0 h-12 bg-gradient-to-b from-transparent to-surface-3"
					aria-hidden="true"
				/>
				<button
					v-if="block.clipped && expanded.has(block.key)"
					type="button"
					class="absolute right-2 top-2 border-0 bg-transparent p-0 text-xs text-secondary hover:underline"
					:aria-expanded="true"
					@click="toggle(block.key)"
				>
					Show less
				</button>
				<button
					v-if="block.clipped"
					type="button"
					class="absolute bottom-2 right-2 border-0 bg-transparent p-0 text-xs text-secondary hover:underline"
					:aria-expanded="expanded.has(block.key)"
					@click="toggle(block.key)"
				>
					{{ expanded.has(block.key) ? 'Show less' : `Show all (${block.lines} lines)` }}
				</button>
			</div>
		</section>
	</div>
	<span v-else class="text-secondary" :class="{ 'col-span-full': subgrid }">None</span>
</template>

<script setup lang="ts">
import type { ProjectFlagValue } from '@modrinth/api-client'
import { computed, ref } from 'vue'

import { displayScalar, evidenceLabel, isScalar } from './evidence-format'

defineOptions({ name: 'EvidenceValue' })

const PREVIEW_LINES = 5

const props = defineProps<{
	value: ProjectFlagValue
	name?: string
	/** Lays the entries out on the parent grid's two columns, so labels align with sibling rows. */
	subgrid?: boolean
}>()

const scalar = computed(() =>
	isScalar(props.value) ? displayScalar(props.value, props.name) : undefined,
)
const scalarClass = computed(() => {
	switch (scalar.value?.kind) {
		case 'code':
			return 'font-mono text-xs [overflow-wrap:anywhere]'
		case 'percent':
			return 'font-medium text-contrast'
		default:
			return '[overflow-wrap:anywhere]'
	}
})
const objectEntries = computed(() =>
	props.value !== null && typeof props.value === 'object' && !Array.isArray(props.value)
		? Object.entries(props.value)
		: [],
)
const scalarEntries = computed(() => objectEntries.value.filter(([, entry]) => isScalar(entry)))
const nestedBlocks = computed(() => {
	const nested: [string, ProjectFlagValue][] = Array.isArray(props.value)
		? [[props.name ?? 'value', props.value]]
		: objectEntries.value.filter(([, entry]) => !isScalar(entry))
	return nested.map(([key, entry]) => {
		const json = JSON.stringify(entry, null, 2)
		const lines = json.split('\n')
		const clipped = lines.length > PREVIEW_LINES
		return {
			key,
			json,
			lines: lines.length,
			clipped,
			preview: clipped ? lines.slice(0, PREVIEW_LINES).join('\n') : json,
		}
	})
})

const expanded = ref(new Set<string>())
function toggle(key: string) {
	const next = new Set(expanded.value)
	if (!next.delete(key)) next.add(key)
	expanded.value = next
}
</script>
