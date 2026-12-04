<template>
	<section
		ref="section"
		class="flex min-h-0 min-w-0 flex-col overflow-y-auto"
		:aria-labelledby="headingId"
	>
		<div class="flex shrink-0 flex-col gap-1 px-3 pb-1 pt-3 lg:pt-2 xl:px-4">
			<div class="flex flex-wrap items-center justify-between gap-2 lg:min-h-[38px]">
				<h3 :id="headingId" class="m-0 text-sm font-semibold text-primary">Patterns</h3>
				<div class="ml-auto flex items-center gap-1">
					<RuleInputsJsonModal
						v-model="patterns"
						label="patterns"
						:disabled="disabled"
						:example="patternExample"
						:parse="parsePatterns"
					>
						<p class="m-0 text-sm text-secondary">
							Give each pattern a unique <code>name</code>. The <code>pattern</code> is a regex
							string. Escape backslashes for JSON.
						</p>
					</RuleInputsJsonModal>
					<Button
						type="quiet"
						size="sm"
						aria-label="Add pattern"
						:disabled="disabled"
						@click="addPattern"
					>
						<PlusIcon />
						Add
					</Button>
				</div>
			</div>
			<Input
				v-if="showSearch"
				v-model="search"
				:icon="SearchIcon"
				type="search"
				size="small"
				input-class="[&::-webkit-search-cancel-button]:hidden"
				aria-label="Search patterns"
				placeholder="Search patterns…"
				autocomplete="off"
				clearable
				@keydown.enter.prevent
			/>
		</div>
		<div class="min-h-12 flex-1 overflow-y-auto px-3 pb-3 xl:px-4">
			<p v-if="!patterns.length" class="m-0 text-sm text-secondary">No patterns.</p>
			<p v-else-if="!visibleRows.length" role="status" class="m-0 mt-2 text-sm text-secondary">
				No patterns match your search.
			</p>
			<ul v-else class="m-0 flex list-none flex-col gap-2 p-0">
				<li
					v-for="{ entry, index } in visibleRows"
					:key="rowId(entry)"
					class="overflow-hidden rounded-xl border border-solid border-surface-4 bg-surface-3"
					@focusin="focusedEntry = entry"
					@focusout="onRowFocusOut"
				>
					<Accordion
						:open-by-default="expandedPatterns.has(entry)"
						button-class="flex w-full cursor-pointer items-center gap-2 border-0 bg-surface-3 px-3 py-2 text-left text-sm font-medium text-contrast transition-[filter] hover:brightness-125 focus-visible:-outline-offset-2 focus-visible:brightness-125 motion-reduce:transition-none"
						content-class="flex min-w-0 flex-col gap-3 px-3 pb-3 pt-1"
						@on-open="expandedPatterns.add(entry)"
						@on-close="expandedPatterns.delete(entry)"
					>
						<template #button="{ open }">
							<span class="min-w-0 flex-1 truncate">{{ entry.name.trim() || 'New pattern' }}</span>
							<span v-if="errors[index]?.name || errors[index]?.pattern" class="shrink-0 text-red">
								Error
							</span>
							<ChevronDownIcon
								class="size-4 shrink-0 text-secondary transition-transform duration-300 motion-reduce:transition-none"
								:class="{ 'rotate-180': open }"
								aria-hidden="true"
							/>
						</template>
						<div class="flex min-w-0 flex-col gap-1">
							<label :for="`${rowId(entry)}-name`" class="text-sm font-medium text-secondary"
								>Name</label
							>
							<Input
								:id="`${rowId(entry)}-name`"
								v-model="entry.name"
								:disabled="disabled"
								:aria-describedby="errors[index]?.name ? `${rowId(entry)}-name-error` : undefined"
								placeholder="pattern_name"
								autocomplete="off"
								@keydown.enter.prevent
							/>
							<p
								v-if="errors[index]?.name"
								:id="`${rowId(entry)}-name-error`"
								class="m-0 text-sm text-red"
							>
								{{ errors[index].name }}
							</p>
						</div>
						<div class="flex min-w-0 flex-col gap-1">
							<label :for="`${rowId(entry)}-regex`" class="text-sm font-medium text-secondary"
								>Regex</label
							>
							<Textarea
								:id="`${rowId(entry)}-regex`"
								:model-value="entry.pattern"
								:disabled="disabled"
								:rows="5"
								:aria-describedby="
									errors[index]?.pattern ? `${rowId(entry)}-regex-error` : undefined
								"
								placeholder="(?i)forbidden text"
								input-class="font-mono"
								autocomplete="off"
								:spellcheck="false"
								@update:model-value="entry.pattern = $event ?? ''"
							/>
							<p
								v-if="errors[index]?.pattern"
								:id="`${rowId(entry)}-regex-error`"
								class="m-0 text-sm text-red"
							>
								{{ errors[index].pattern }}
							</p>
						</div>
						<div class="flex min-w-0 items-center gap-1">
							<div class="flex min-w-0 flex-1 flex-col gap-1 text-xs text-secondary">
								<p class="m-0">Matched names appear in</p>
								<pre
									class="m-0 w-fit max-w-full overflow-x-auto rounded-md bg-surface-2 px-2 py-1 text-primary"
								><code>scanned_files[].found_patterns</code></pre>
							</div>
							<IconButton
								class="shrink-0 enabled:hover:text-red"
								type="quiet"
								size="sm"
								:disabled="disabled"
								:label="`Remove pattern ${index + 1}`"
								@click="removePattern(index)"
							>
								<TrashIcon aria-hidden="true" />
							</IconButton>
						</div>
					</Accordion>
				</li>
			</ul>
		</div>
	</section>
</template>

<script setup lang="ts">
import { ChevronDownIcon, PlusIcon, SearchIcon, TrashIcon } from '@modrinth/assets'
import { Accordion, Button, IconButton, Input, Textarea } from '@modrinth/ui'
import { nextTick, reactive, useId, useTemplateRef } from 'vue'

import RuleInputsJsonModal from './rule-inputs-json-modal.vue'
import { parsePatterns } from './rule-inputs'
import { useDraftRowSearch } from './use-draft-row-search'
import { useUndoableDraftRemoval } from './use-undoable-draft-removal'

export interface FileScanPattern {
	name: string
	pattern: string
}

const patterns = defineModel<FileScanPattern[]>({ required: true })
const props = defineProps<{ disabled?: boolean; errors: FileScanPattern[] }>()
const patternExample = { name: 'example_domain', pattern: String.raw`(?i)example\.com` }
const { search, showSearch, visibleRows, focusedEntry, onRowFocusOut } = useDraftRowSearch(
	patterns,
	['name'],
)
const removePattern = useUndoableDraftRemoval(
	patterns,
	() => props.disabled,
	({ name }) => ({ title: 'File scan pattern removed', text: name.trim() || undefined }),
)

const id = useId()
const headingId = `${id}-heading`
const section = useTemplateRef<HTMLElement>('section')
const expandedPatterns = reactive(new WeakSet(patterns.value.slice(0, 1)))
const rowIds = new WeakMap<FileScanPattern, string>()
let nextRowId = 0

function rowId(entry: FileScanPattern) {
	let row = rowIds.get(entry)
	if (!row) {
		row = `${id}-pattern-${nextRowId++}`
		rowIds.set(entry, row)
	}
	return row
}

async function addPattern() {
	search.value = ''
	patterns.value.push({ name: '', pattern: '' })
	const entry = patterns.value[patterns.value.length - 1]
	expandedPatterns.add(entry)
	const nameId = `${rowId(entry)}-name`
	await nextTick()
	section.value?.querySelector<HTMLInputElement>(`[id="${nameId}"]`)?.focus()
}
</script>
