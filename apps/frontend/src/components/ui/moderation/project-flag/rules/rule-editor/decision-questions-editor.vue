<template>
	<section
		ref="section"
		class="flex min-h-0 min-w-0 flex-col overflow-y-auto"
		:aria-labelledby="headingId"
	>
		<div class="flex shrink-0 flex-col gap-1 px-3 pb-1 xl:px-4">
			<div class="flex min-h-[38px] flex-wrap items-center justify-between gap-2">
				<div class="flex items-center gap-1.5">
					<h3 :id="headingId" class="m-0 text-sm font-semibold text-primary">Questions</h3>
					<button
						v-tooltip="{
							text: decisionQuestionsHelp,
							class: 'max-w-[min(22rem,calc(100vw-2rem))] whitespace-normal',
						}"
						type="button"
						aria-label="About decision questions"
						:aria-describedby="helpId"
						class="inline-flex cursor-help rounded-full border-0 bg-transparent p-0 text-secondary hover:text-contrast focus-visible:text-contrast"
					>
						<InfoIcon class="size-4" aria-hidden="true" />
					</button>
					<span :id="helpId" hidden>{{ decisionQuestionsHelp }}</span>
				</div>
				<div class="ml-auto flex items-center gap-1">
					<RuleInputsJsonModal
						v-model="entries"
						label="questions"
						:disabled="disabled"
						:example="questionExample"
						:parse="parseQuestions"
					>
						<p class="m-0 text-sm text-secondary">
							Give each question a unique <code>key</code>. Add one or more of the following values
							to <code>include_context</code>.
						</p>
						<ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-xs">
							<li
								v-for="field in contextFields"
								:key="field.value"
								class="flex flex-wrap items-baseline gap-x-2"
							>
								<code class="text-green">{{ JSON.stringify(field.value) }}</code>
								<span class="text-secondary">{{ field.label }}</span>
							</li>
						</ul>
					</RuleInputsJsonModal>
					<Button
						type="quiet"
						size="sm"
						aria-label="Add question"
						:disabled="disabled"
						@click="addQuestion"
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
				aria-label="Search questions"
				placeholder="Search questions…"
				autocomplete="off"
				clearable
				@keydown.enter.prevent
			/>
		</div>
		<div class="min-h-12 flex-1 overflow-y-auto px-3 pb-3 xl:px-4 xl:pb-4">
			<p v-if="!entries.length" class="m-0 text-sm text-secondary">No questions.</p>
			<p v-else-if="!visibleRows.length" role="status" class="m-0 mt-2 text-sm text-secondary">
				No questions match your search.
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
						:open-by-default="expandedQuestions.has(entry)"
						button-class="flex w-full cursor-pointer items-center gap-2 border-0 bg-surface-3 px-3 py-2 text-left text-sm font-medium text-contrast transition-[filter] hover:brightness-125 focus-visible:-outline-offset-2 focus-visible:brightness-125 motion-reduce:transition-none"
						content-class="flex min-w-0 flex-col gap-3 px-3 pb-3 pt-1"
						@on-open="expandedQuestions.add(entry)"
						@on-close="expandedQuestions.delete(entry)"
					>
						<template #button="{ open }">
							<span class="min-w-0 flex-1 truncate">{{ entry.key.trim() || 'New question' }}</span>
							<span v-if="errors[index]" class="shrink-0 text-red">Error</span>
							<ChevronDownIcon
								class="size-4 shrink-0 text-secondary transition-transform duration-300 motion-reduce:transition-none"
								:class="{ 'rotate-180': open }"
								aria-hidden="true"
							/>
						</template>
						<div class="flex min-w-0 flex-col gap-1">
							<label :for="`${rowId(entry)}-key`" class="text-sm font-medium text-secondary"
								>Key</label
							>
							<Input
								:id="`${rowId(entry)}-key`"
								v-model="entry.key"
								:disabled="disabled"
								placeholder="endorses_cheating"
								autocomplete="off"
								:spellcheck="false"
								@keydown.enter.prevent
							/>
						</div>
						<div class="flex min-w-0 flex-col gap-1">
							<label :for="`${rowId(entry)}-question`" class="text-sm font-medium text-secondary">
								Question
							</label>
							<Textarea
								:id="`${rowId(entry)}-question`"
								:model-value="entry.question"
								:disabled="disabled"
								:rows="5"
								placeholder="Does this text endorse cheating in any way?"
								autocomplete="off"
								@update:model-value="entry.question = $event ?? ''"
							/>
						</div>
						<div class="flex min-w-0 flex-col gap-1">
							<span :id="`${rowId(entry)}-context`" class="text-sm font-medium text-secondary">
								Include context
							</span>
							<MultiSelect
								v-model="entry.include_context"
								:options="contextFields"
								:max-tag-rows="3"
								:disabled="disabled"
								:aria-labelledby="`${rowId(entry)}-context`"
								role="group"
								placeholder="Select context fields"
								searchable
								search-placeholder="Search context fields"
							/>
						</div>
						<p v-if="errors[index]" role="alert" class="m-0 text-sm text-red">
							{{ errors[index] }}
						</p>
						<div class="flex min-w-0 items-center gap-1">
							<div class="flex min-w-0 flex-1 flex-col gap-1 text-xs text-secondary">
								<p class="m-0">Answers appear by key as confidence values from 0 to 1 in</p>
								<pre
									class="m-0 w-fit max-w-full overflow-x-auto rounded-md bg-surface-2 px-2 py-1 text-primary"
								><code>ai.decisions</code></pre>
							</div>
							<IconButton
								class="shrink-0 enabled:hover:text-red"
								type="quiet"
								size="sm"
								:disabled="disabled"
								:label="`Remove question ${index + 1}`"
								@click="removeQuestion(index)"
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
import type { ProjectFlagDecisionQuestion } from '@modrinth/api-client'
import { ChevronDownIcon, InfoIcon, PlusIcon, SearchIcon, TrashIcon } from '@modrinth/assets'
import { Accordion, Button, IconButton, Input, MultiSelect, Textarea } from '@modrinth/ui'
import { nextTick, reactive, useId, useTemplateRef } from 'vue'

import { contextFields, parseQuestions } from './rule-inputs'
import RuleInputsJsonModal from './rule-inputs-json-modal.vue'
import { useDraftRowSearch } from './use-draft-row-search'
import { useUndoableDraftRemoval } from './use-undoable-draft-removal'

export interface DecisionQuestionEntry extends ProjectFlagDecisionQuestion {
	key: string
}

const decisionQuestionsHelp =
	'Each question uses only its selected project context. Each uncached question makes an independent AI call, including in the tester.'
const questionExample = {
	key: 'mentions_dependencies',
	question: 'Does the project mention any dependencies?',
	include_context: ['summary', 'description'],
}

const entries = defineModel<DecisionQuestionEntry[]>({ required: true })
const props = defineProps<{ disabled?: boolean; errors: string[] }>()
const { search, showSearch, visibleRows, focusedEntry, onRowFocusOut } = useDraftRowSearch(
	entries,
	['key', 'question'],
)
const removeQuestion = useUndoableDraftRemoval(
	entries,
	() => props.disabled,
	({ key }) => {
		const trimmedKey = key.trim()
		return { title: trimmedKey ? `Question “${trimmedKey}” removed` : 'Question removed' }
	},
)

const id = useId()
const headingId = `${id}-heading`
const helpId = `${id}-help`
const section = useTemplateRef<HTMLElement>('section')
const expandedQuestions = reactive(new WeakSet<DecisionQuestionEntry>())
const rowIds = new WeakMap<DecisionQuestionEntry, string>()
let nextRowId = 0

function rowId(entry: DecisionQuestionEntry) {
	let row = rowIds.get(entry)
	if (!row) {
		row = `${id}-question-${nextRowId++}`
		rowIds.set(entry, row)
	}
	return row
}

async function addQuestion() {
	search.value = ''
	entries.value.push({
		key: '',
		question: '',
		include_context: ['title', 'summary', 'description'],
	})
	const entry = entries.value[entries.value.length - 1]
	expandedQuestions.add(entry)
	const keyId = `${rowId(entry)}-key`
	await nextTick()
	section.value?.querySelector<HTMLInputElement>(`[id="${keyId}"]`)?.focus()
}
</script>
