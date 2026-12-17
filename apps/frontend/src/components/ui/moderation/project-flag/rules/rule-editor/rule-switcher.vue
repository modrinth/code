<template>
	<div
		ref="root"
		class="relative min-w-0 max-w-full"
		@focusout="onFocusOut"
		@keydown.esc="onEscape"
	>
		<div class="rule-heading flex items-center">
			<h1 class="m-0 min-w-0 text-lg font-bold text-contrast">
				<button
					ref="trigger"
					type="button"
					class="flex max-w-full items-center gap-1.5 rounded-lg border-0 bg-transparent py-1 pl-2 pr-1 text-left font-[inherit] enabled:cursor-pointer"
					:disabled="disabled"
					:aria-label="`Switch rule. Current rule: ${name}`"
					:aria-expanded="open"
					:aria-controls="open ? panelId : undefined"
					@click="toggle"
				>
					<span class="min-w-0 truncate">{{ name }}</span>
					<ChevronDownIcon class="size-4 shrink-0 text-secondary" aria-hidden="true" />
				</button>
			</h1>
			<button
				ref="editButton"
				v-tooltip="'Edit rule name'"
				type="button"
				aria-label="Edit rule name"
				:disabled="disabled"
				class="edit-name mr-1 grid size-7 shrink-0 place-items-center rounded-lg border-0 bg-transparent p-0 text-secondary enabled:cursor-pointer enabled:hover:bg-surface-4 enabled:hover:text-contrast"
				@click="emit('edit')"
			>
				<EditIcon class="size-4" aria-hidden="true" />
			</button>
		</div>
		<div
			v-if="open"
			:id="panelId"
			ref="panel"
			role="region"
			aria-label="Switch rule"
			class="z-20 flex w-[min(28rem,calc(100vw-1rem))] flex-col gap-2 rounded-xl border border-solid border-surface-4 bg-surface-3 p-2 shadow-lg"
			:style="floatingStyles"
		>
			<Input
				ref="searchInput"
				v-model="search"
				:icon="SearchIcon"
				type="search"
				aria-label="Search rules"
				placeholder="Search by name or ID…"
				input-class="[&::-webkit-search-cancel-button]:hidden"
				autocomplete="off"
				clearable
			/>
			<p v-if="isPending" role="status" class="m-0 p-2 text-sm text-secondary">Loading rules…</p>
			<div
				v-else-if="isError && !data"
				class="flex items-center justify-between gap-2 px-2 text-sm"
			>
				<span role="status">Could not load rules.</span>
				<Button size="sm" :disabled="isFetching" @click="refetch()">Try again</Button>
			</div>
			<p v-else-if="!visibleRules.length" role="status" class="m-0 p-2 text-sm text-secondary">
				{{ rules.length ? 'No rules match your search.' : 'No rules available.' }}
			</p>
			<ul v-else class="m-0 max-h-[min(20rem,45dvh)] list-none overflow-y-auto p-0">
				<li
					v-for="entry in visibleRules"
					:key="entry.id"
					class="flex items-center gap-2 rounded-lg focus-within:bg-surface-4 hover:bg-surface-4"
				>
					<button
						type="button"
						:aria-current="entry.id === ruleId ? 'true' : undefined"
						class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-lg border-0 bg-transparent px-2 py-2 text-left text-sm font-medium text-primary"
						@click="selectRule(entry.id)"
					>
						<span class="min-w-0 flex-1 [overflow-wrap:anywhere]">{{ entry.name }}</span>
						<CheckIcon
							v-if="entry.id === ruleId"
							class="size-4 shrink-0 text-brand"
							aria-hidden="true"
						/>
					</button>
					<CopyCode
						:text="entry.id"
						:aria-label="`Copy rule ID ${entry.id}`"
						title=""
						class="mr-2 shrink-0"
					/>
				</li>
			</ul>
		</div>
	</div>
</template>

<script setup lang="ts">
import { autoUpdate, flip, offset, shift, useFloating } from '@floating-ui/vue'
import { CheckIcon, ChevronDownIcon, EditIcon, SearchIcon } from '@modrinth/assets'
import { Button, CopyCode, Input } from '@modrinth/ui'
import { useEventListener } from '@vueuse/core'
import Fuse from 'fuse.js'
import { computed, nextTick, ref, useId, useTemplateRef, watch } from 'vue'

import { useRuleList } from '../use-rules'

const props = defineProps<{ name: string; ruleId: string; disabled: boolean }>()
const emit = defineEmits<{ edit: []; select: [id: string] }>()
const open = ref(false)
const search = ref('')
const panelId = useId()
const root = useTemplateRef<HTMLElement>('root')
const trigger = useTemplateRef<HTMLButtonElement>('trigger')
const editButton = useTemplateRef<HTMLButtonElement>('editButton')
const panel = useTemplateRef<HTMLElement>('panel')
const searchInput = useTemplateRef<InstanceType<typeof Input>>('searchInput')
const { floatingStyles } = useFloating(trigger, panel, {
	placement: 'bottom-start',
	middleware: [offset(6), flip(), shift({ padding: 8 })],
	whileElementsMounted: autoUpdate,
})
const { data, isPending, isError, isFetching, refetch, rules } = useRuleList(() => open.value)
const collator = new Intl.Collator('en', { sensitivity: 'base' })
const sortedRules = computed(() => rules.value.toSorted((a, b) => collator.compare(a.name, b.name)))
const ruleSearch = computed(
	() => new Fuse(sortedRules.value, { keys: ['name', 'id'], threshold: 0.3, ignoreLocation: true }),
)
const visibleRules = computed(() => {
	const term = search.value.trim()
	return term ? ruleSearch.value.search(term).map(({ item }) => item) : sortedRules.value
})

watch(
	() => props.disabled,
	(disabled) => {
		if (disabled) open.value = false
	},
)

useEventListener(
	computed(() => (open.value ? root.value?.ownerDocument : undefined)),
	'pointerdown',
	(event) => {
		if (root.value && !event.composedPath().includes(root.value)) open.value = false
	},
)

async function toggle() {
	open.value = !open.value
	if (!open.value) return
	search.value = ''
	await nextTick()
	searchInput.value?.focus()
}

function onFocusOut(event: FocusEvent) {
	if (event.relatedTarget && !root.value?.contains(event.relatedTarget as Node)) open.value = false
}

function onEscape(event: KeyboardEvent) {
	if (!open.value || event.isComposing) return
	event.preventDefault()
	event.stopPropagation()
	open.value = false
	trigger.value?.focus()
}

function selectRule(id: string) {
	open.value = false
	trigger.value?.focus()
	if (id !== props.ruleId) emit('select', id)
}

defineExpose({
	focusEdit: () => editButton.value?.focus(),
	focusTrigger: () => trigger.value?.focus(),
})
</script>

<style scoped>
@media (hover: hover) {
	.rule-heading:not(:hover):not(:focus-within) .edit-name {
		opacity: 0;
	}
}
</style>
