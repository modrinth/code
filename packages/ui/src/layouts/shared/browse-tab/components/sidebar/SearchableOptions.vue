<script setup lang="ts">
import { CheckIcon, EyeIcon, EyeOffIcon, XIcon } from '@modrinth/assets'
import { useEventListener } from '@vueuse/core'
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'

import Combobox, { type ComboboxOption } from '#ui/components/base/Combobox.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'
import type { FilterOption, FilterType } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'
import { isVersionFilterType } from './filter-kinds'
import ScrollFade from './ScrollFade.vue'

const QUICK_COUNT = 7
const EXPAND_DURATION_MS = 200
const EXPANDED_MAX_HEIGHT = 'min(calc(100vh - var(--top-bar-height, 0px) - 16rem), 30rem)'
const OPTION_CLASS =
	'inline-flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-lg border text-sm font-semibold transition-colors'
const TOGGLE_CLASS =
	'inline-flex h-7 cursor-pointer items-center justify-center whitespace-nowrap rounded-lg border-none bg-transparent px-2 text-sm font-semibold text-secondary transition-colors hover:bg-surface-4 hover:text-contrast'

const props = defineProps<{
	type: FilterType
}>()

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()

const messages = defineMessages({
	more: {
		id: 'browse.filters.more',
		defaultMessage: 'More',
	},
	less: {
		id: 'browse.filters.less',
		defaultMessage: 'Less',
	},
	searchPlaceholder: {
		id: 'browse.filters.search-placeholder',
		defaultMessage: 'Search...',
	},
	noResults: {
		id: 'browse.filters.no-results',
		defaultMessage: 'No results found',
	},
	remove: {
		id: 'browse.filters.remove',
		defaultMessage: 'Remove {option}',
	},
})

const expanded = ref(false)
const open = ref(false)
const content = ref<HTMLElement | null>(null)
const scrollArea = ref<{ $el: HTMLElement } | null>(null)
const collapsedHeight = ref<number>()
const expandedHeight = ref<number>()
const expandedLimit = ref<number>()
const rowHeight = ref(0)
const rowGap = ref(0)
let collapseTimer: number | undefined
let resizeObserver: ResizeObserver | undefined

const grid = computed(() => isVersionFilterType(props.type))
const layoutClass = computed(() =>
	grid.value ? 'grid grid-cols-4 gap-1.5' : 'flex flex-wrap gap-1.5',
)

const selectedIds = computed(() =>
	filters.selected.value
		.filter((filter) => filter.type === props.type.id && !filter.negative)
		.map((filter) => filter.option),
)

const primaryOptions = computed(() => props.type.options.filter((option) => !option.toggle_group))
const quickIds = computed(
	() => new Set(primaryOptions.value.slice(0, QUICK_COUNT).map((option) => option.id)),
)

const pinnedOptions = computed(() =>
	primaryOptions.value.filter(
		(option) => quickIds.value.has(option.id) || selectedIds.value.includes(option.id),
	),
)
const hasMore = computed(() => primaryOptions.value.length > pinnedOptions.value.length)
const visibleOptions = computed(() => (expanded.value ? primaryOptions.value : pinnedOptions.value))

const expandedMaxHeight = computed(() => {
	const full = expandedHeight.value ?? 0
	const limit = expandedLimit.value
	if (limit === undefined || full <= limit || rowHeight.value === 0) return full
	const pitch = rowHeight.value + rowGap.value
	const halfRow = rowHeight.value / 2
	return Math.max(0, Math.floor((limit - halfRow) / pitch)) * pitch + halfRow
})

const heightStyle = computed(() => {
	if (open.value) return { maxHeight: `${expandedMaxHeight.value}px` }
	return collapsedHeight.value === undefined ? {} : { maxHeight: `${collapsedHeight.value}px` }
})

function measureExpanded() {
	const scrollEl = scrollArea.value?.$el
	const contentEl = content.value
	if (!scrollEl || !contentEl) return
	const probe = document.createElement('div')
	probe.style.position = 'absolute'
	probe.style.height = EXPANDED_MAX_HEIGHT
	scrollEl.appendChild(probe)
	expandedLimit.value = probe.offsetHeight
	probe.remove()
	expandedHeight.value = contentEl.offsetHeight
	rowHeight.value = (contentEl.firstElementChild as HTMLElement | null)?.offsetHeight ?? 0
	rowGap.value = parseFloat(getComputedStyle(contentEl).rowGap) || 0
}

useEventListener(window, 'resize', () => {
	if (open.value) measureExpanded()
})

function expand() {
	window.clearTimeout(collapseTimer)
	expanded.value = true
	nextTick(() => {
		measureExpanded()
		requestAnimationFrame(() => {
			open.value = true
		})
	})
}

function collapse() {
	open.value = false
	scrollArea.value?.$el.scrollTo({ top: 0, behavior: 'smooth' })
	collapseTimer = window.setTimeout(() => {
		expanded.value = false
	}, EXPAND_DURATION_MS)
}

onMounted(() => {
	resizeObserver = new ResizeObserver(() => {
		if (!expanded.value) collapsedHeight.value = content.value?.offsetHeight
		else if (open.value) measureExpanded()
	})
	if (content.value) resizeObserver.observe(content.value)
})

onBeforeUnmount(() => {
	window.clearTimeout(collapseTimer)
	resizeObserver?.disconnect()
})

const selectedExtraOptions = computed(() =>
	props.type.options.filter(
		(option) => option.toggle_group && selectedIds.value.includes(option.id),
	),
)

const showAllSearchOptions = ref(false)
const hasExtraOptions = computed(() => props.type.options.some((option) => option.toggle_group))

const searchOptions = computed<ComboboxOption<string>[]>(() =>
	props.type.options
		.filter(
			(option) =>
				!selectedIds.value.includes(option.id) &&
				(showAllSearchOptions.value || !option.toggle_group),
		)
		.map((option) => ({ value: option.id, label: optionLabel(option) })),
)

function optionLabel(option: FilterOption) {
	return option.formatted_name ?? option.id
}

function optionClass(option: FilterOption) {
	return [
		grid.value ? 'px-1' : 'px-2',
		selectedIds.value.includes(option.id)
			? 'border-brand bg-brand-highlight text-brand'
			: 'border-surface-5 bg-transparent text-primary hover:bg-surface-4 hover:text-contrast',
	]
}

function toggle(optionId: string) {
	filters.setIncluded(
		props.type.id,
		selectedIds.value.includes(optionId)
			? selectedIds.value.filter((id) => id !== optionId)
			: [...selectedIds.value, optionId],
	)
}
</script>

<template>
	<div class="flex flex-col gap-2">
		<Combobox
			:options="searchOptions"
			:listbox="false"
			:sync-with-selection="false"
			:show-chevron="false"
			search-input-size="small"
			:min-search-length-to-open="1"
			:placeholder="formatMessage(messages.searchPlaceholder)"
			:search-placeholder="formatMessage(messages.searchPlaceholder)"
			:no-options-message="formatMessage(messages.noResults)"
			:search-input-attrs="{ 'aria-label': type.formatted_name }"
			searchable
			show-search-icon
			@select="toggle($event.value)"
		>
			<template v-if="hasExtraOptions" #dropdown-footer>
				<button
					type="button"
					class="flex w-full cursor-pointer items-center justify-center gap-1.5 border-0 border-t border-solid border-surface-5 bg-transparent py-3 text-center text-sm font-semibold text-secondary transition-colors hover:text-contrast"
					@mousedown.prevent
					@click="showAllSearchOptions = !showAllSearchOptions"
				>
					<EyeOffIcon v-if="showAllSearchOptions" class="size-4" aria-hidden="true" />
					<EyeIcon v-else class="size-4" aria-hidden="true" />
					{{
						formatMessage(
							showAllSearchOptions
								? commonMessages.hideSnapshotsButton
								: commonMessages.showAllVersionsButton,
						)
					}}
				</button>
			</template>
		</Combobox>

		<ScrollFade
			ref="scrollArea"
			class="-mr-1 pr-1 transition-[max-height] duration-200 ease-out"
			:style="heightStyle"
		>
			<div ref="content" :class="layoutClass">
				<button
					v-for="option in visibleOptions"
					:key="option.id"
					type="button"
					:class="[OPTION_CLASS, optionClass(option)]"
					:aria-pressed="selectedIds.includes(option.id)"
					@click="toggle(option.id)"
				>
					<CheckIcon
						v-if="!grid && selectedIds.includes(option.id)"
						class="size-4 shrink-0"
						:stroke-width="3"
						aria-hidden="true"
					/>
					<span class="truncate">{{ optionLabel(option) }}</span>
				</button>
				<button
					v-if="hasMore && !expanded"
					type="button"
					:class="TOGGLE_CLASS"
					aria-expanded="false"
					@click="expand"
				>
					{{ formatMessage(messages.more) }}
				</button>
			</div>
		</ScrollFade>
		<button
			v-if="expanded"
			type="button"
			class="self-start"
			:class="TOGGLE_CLASS"
			aria-expanded="true"
			@click="collapse"
		>
			{{ formatMessage(messages.less) }}
		</button>

		<ul v-if="selectedExtraOptions.length" class="m-0 flex list-none flex-wrap gap-1.5 p-0">
			<li v-for="option in selectedExtraOptions" :key="option.id">
				<button
					type="button"
					class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-lg border border-brand bg-brand-highlight pl-2 pr-1.5 text-sm font-semibold text-brand"
					:aria-label="formatMessage(messages.remove, { option: optionLabel(option) })"
					@click="toggle(option.id)"
				>
					{{ optionLabel(option) }}
					<XIcon class="size-4" aria-hidden="true" />
				</button>
			</li>
		</ul>
	</div>
</template>
