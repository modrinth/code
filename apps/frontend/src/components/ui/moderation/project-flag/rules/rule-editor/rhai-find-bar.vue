<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, SearchIcon, XIcon } from '@modrinth/assets'
import { IconButton } from '@modrinth/ui'
import { useEventListener } from '@vueuse/core'
import type { Ace } from 'ace-builds'
import { computed, nextTick, onBeforeUnmount, ref, useId, watch } from 'vue'

const props = defineProps<{ editor: Ace.Editor }>()

const open = ref(false)
const query = ref('')
const options = ref({ matchCase: false, wholeWord: false, regex: false })
const current = ref(0)
const total = ref(0)
const root = ref<HTMLElement>()
const input = ref<HTMLInputElement>()
const errorId = useId()

const searchOptions = [
	{ key: 'matchCase', text: 'Aa', label: 'Match case' },
	{ key: 'wholeWord', text: 'ab', label: 'Match whole word' },
	{ key: 'regex', text: '.*', label: 'Use regular expression' },
] as const

const error = computed(() => {
	if (!options.value.regex || !query.value) return ''
	try {
		new RegExp(query.value)
		return ''
	} catch (e) {
		return e instanceof Error ? e.message : 'Invalid regular expression'
	}
})
const counterText = computed(() =>
	total.value && query.value ? `${current.value} of ${total.value}` : 'No results',
)

function highlight(re?: RegExp) {
	props.editor.session.highlight(re as RegExp)
	props.editor.renderer.updateBackMarkers()
}

/** Mirrors Ace's own search box counter, treating the match at the selection start as current. */
function updateCounter() {
	const re = props.editor.getLastSearchOptions().re
	if (!open.value || !query.value || error.value || !(re instanceof RegExp)) {
		current.value = total.value = 0
		return
	}
	const { doc } = props.editor.session
	const value = props.editor.getValue()
	const selectionStart = doc.positionToIndex(props.editor.getSelectionRange().start)
	let count = 0
	let before = 0
	re.lastIndex = 0
	for (let match = re.exec(value); match; match = re.exec(value)) {
		if (!match[0]) {
			re.lastIndex++
			continue
		}
		count++
		if (match.index <= selectionStart) before = count
	}
	total.value = count
	current.value = before || (count ? 1 : 0)
}

function find(skipCurrent = false, backwards = false) {
	if (!query.value || error.value) {
		highlight()
		updateCounter()
		return
	}
	props.editor.find(query.value, {
		skipCurrent,
		backwards,
		wrap: true,
		caseSensitive: options.value.matchCase,
		wholeWord: options.value.wholeWord,
		regExp: options.value.regex,
	})
	highlight(props.editor.getLastSearchOptions().re)
	updateCounter()
}

async function show() {
	const selected = props.editor.getSelectedText()
	if (
		!root.value?.contains(props.editor.container.ownerDocument.activeElement) &&
		selected &&
		!selected.includes('\n')
	)
		query.value = selected
	open.value = true
	await nextTick()
	input.value?.focus()
	input.value?.select()
	find()
}

function close() {
	open.value = false
	highlight()
	props.editor.focus()
}

watch([query, options], () => find(), { deep: true })

const onEditorChange = () => {
	if (open.value) updateCounter()
}
props.editor.on('change', onEditorChange)
props.editor.on('changeSelection', onEditorChange)
for (const name of ['find', 'replace']) {
	props.editor.commands.addCommand({
		name,
		bindKey:
			name === 'find'
				? { win: 'Ctrl-F', mac: 'Command-F' }
				: { win: 'Ctrl-H', mac: 'Command-Option-F' },
		readOnly: true,
		exec: () => void show(),
	})
}

props.editor.commands.addCommand({
	name: 'closeFind',
	bindKey: 'Esc',
	readOnly: true,
	exec: () => {
		if (!open.value) return false
		close()
	},
})

function onKeydown(event: KeyboardEvent) {
	if (event.isComposing) return
	if (event.key === 'Escape') {
		event.preventDefault()
		event.stopPropagation()
		close()
	}
}

/** Takes over the browser's find shortcut while this editor is on screen, even when it is not focused. */
useEventListener(
	() => props.editor.container.ownerDocument.defaultView,
	'keydown',
	(event: KeyboardEvent) => {
		const { container } = props.editor
		if (
			event.isComposing ||
			event.key.toLowerCase() !== 'f' ||
			!(event.metaKey || event.ctrlKey) ||
			event.altKey ||
			event.shiftKey ||
			!container.isConnected ||
			!container.getClientRects().length ||
			container.closest('[inert], [hidden]')
		)
			return
		event.preventDefault()
		event.stopPropagation()
		void show()
	},
	{ capture: true },
)

onBeforeUnmount(() => {
	props.editor.commands.removeCommand('closeFind')
	props.editor.off('change', onEditorChange)
	props.editor.off('changeSelection', onEditorChange)
})
</script>

<template>
	<div
		v-if="open"
		ref="root"
		role="search"
		aria-label="Find in editor"
		class="absolute right-5 top-2 z-30 flex w-[28rem] max-w-[calc(100%_-_2rem)] flex-wrap items-center gap-0.5 rounded-xl border border-surface-5 bg-surface-3 p-1 shadow-lg"
		@keydown="onKeydown"
	>
		<div class="flex h-7 min-w-40 flex-1 items-center gap-px rounded-lg bg-surface-3 px-0">
			<SearchIcon class="ml-1 size-4 shrink-0 text-secondary" aria-hidden="true" />
			<input
				ref="input"
				v-model="query"
				type="text"
				class="h-7 min-w-0 flex-1 rounded-lg border-0 bg-transparent px-1.5 py-0 text-sm text-primary !outline-none placeholder:text-secondary focus:!shadow-none focus-visible:!outline-none"
				placeholder="Find"
				aria-label="Find"
				:aria-invalid="!!error"
				:aria-describedby="error ? errorId : undefined"
				spellcheck="false"
				@keydown.enter.exact.prevent="find(true)"
				@keydown.shift.enter.prevent="find(true, true)"
			/>
			<IconButton
				v-for="option in searchOptions"
				:key="option.key"
				v-tooltip="option.label"
				type="quiet"
				size="xs"
				:circular="false"
				class="!size-[22px] shrink-0 !p-0 font-sans !text-[11px] font-semibold"
				:class="{ '!bg-surface-4': options[option.key] }"
				:label="option.label"
				:aria-pressed="options[option.key]"
				@click="options[option.key] = !options[option.key]"
			>
				<span :class="{ underline: option.key === 'wholeWord' }">{{ option.text }}</span>
			</IconButton>
		</div>
		<span aria-hidden="true" class="-my-1 ml-0.5 mr-1.5 w-px shrink-0 self-stretch bg-surface-5" />
		<span role="status" class="grid whitespace-nowrap text-xs tabular-nums text-secondary">
			<span aria-hidden="true" class="invisible col-start-1 row-start-1">No results</span>
			<span class="col-start-1 row-start-1">{{ counterText }}</span>
		</span>
		<IconButton
			v-tooltip="'Previous match (Shift+Enter)'"
			type="quiet"
			size="xs"
			label="Previous match"
			:disabled="!total"
			@click="find(true, true)"
		>
			<ArrowUpIcon />
		</IconButton>
		<IconButton
			v-tooltip="'Next match (Enter)'"
			type="quiet"
			size="xs"
			label="Next match"
			:disabled="!total"
			@click="find(true)"
		>
			<ArrowDownIcon />
		</IconButton>
		<IconButton
			v-tooltip="'Close (Escape)'"
			type="quiet"
			size="xs"
			label="Close find"
			@click="close"
		>
			<XIcon />
		</IconButton>
		<p v-if="error" :id="errorId" role="alert" class="m-0 w-full text-xs text-red">{{ error }}</p>
	</div>
</template>
