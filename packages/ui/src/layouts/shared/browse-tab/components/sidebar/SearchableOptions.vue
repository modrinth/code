<script setup lang="ts">
import { CheckIcon, EyeIcon, EyeOffIcon, XIcon } from '@modrinth/assets'
import { useEventListener, useMediaQuery } from '@vueuse/core'
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'

import Combobox, { type ComboboxOption } from '#ui/components/base/Combobox.vue'
import ScrollFade from '#ui/components/base/ScrollFade.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'
import type { FilterOption, FilterType } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'
import { filterOptionLabel, isVersionFilterType } from './filter-kinds'

const QUICK_COUNT = 7
const EXPAND_DURATION_MS = 200
const COLLAPSE_FALLBACK_MS = EXPAND_DURATION_MS + 100
const EXPANDED_MAX_HEIGHT_REM = 30
const EXPANDED_VIEWPORT_FRACTION = 0.5
const EXPANDED_MIN_ROWS = 3
const OPTION_CLASS =
	'inline-flex h-7 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-lg border border-solid text-sm font-semibold transition-[color,background-color,border-color,opacity] duration-200 ease-out motion-reduce:transition-none'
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
let scrollFrame: number | undefined
let resizeObserver: ResizeObserver | undefined
let scrollContainer: HTMLElement | null = null
const prefersReducedMotion = useMediaQuery('(prefers-reduced-motion: reduce)')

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
const pinnedIds = computed(() => new Set(pinnedOptions.value.map((option) => option.id)))
const hasMore = computed(() => primaryOptions.value.length > pinnedOptions.value.length)
const visibleOptions = computed(() => (expanded.value ? primaryOptions.value : pinnedOptions.value))

const expandedMaxHeight = computed(() => {
	const full = expandedHeight.value ?? 0
	const limit = expandedLimit.value
	if (limit === undefined || full <= limit || rowHeight.value === 0) return full
	const pitch = rowHeight.value + rowGap.value
	const halfRow = rowHeight.value / 2
	const rows = Math.max(EXPANDED_MIN_ROWS, Math.floor((limit - halfRow) / pitch))
	return Math.min(full, rows * pitch + halfRow)
})

const heightStyle = computed(() => {
	if (open.value) return { maxHeight: `${expandedMaxHeight.value}px` }
	return collapsedHeight.value === undefined ? {} : { maxHeight: `${collapsedHeight.value}px` }
})

function findScrollContainer(element: HTMLElement) {
	for (let parent = element.parentElement; parent; parent = parent.parentElement) {
		const { overflowY } = getComputedStyle(parent)
		if (overflowY === 'auto' || overflowY === 'scroll') return parent
	}
	return document.scrollingElement as HTMLElement | null
}

function observeScrollContainer(container: HTMLElement | null) {
	if (container === scrollContainer) return
	if (scrollContainer) resizeObserver?.unobserve(scrollContainer)
	scrollContainer = container
	if (container) resizeObserver?.observe(container)
}

function measureExpanded() {
	const scrollEl = scrollArea.value?.$el
	const contentEl = content.value
	if (!scrollEl || !contentEl) return
	const container = findScrollContainer(scrollEl)
	observeScrollContainer(container)
	const remPx = parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
	const visibleHeight = container?.clientHeight ?? window.innerHeight
	expandedLimit.value = Math.min(
		EXPANDED_MAX_HEIGHT_REM * remPx,
		visibleHeight * EXPANDED_VIEWPORT_FRACTION,
	)
	expandedHeight.value = contentEl.offsetHeight
	rowHeight.value = (contentEl.firstElementChild as HTMLElement | null)?.offsetHeight ?? 0
	rowGap.value = parseFloat(getComputedStyle(contentEl).rowGap) || 0
}

useEventListener(window, 'resize', () => {
	if (open.value) measureExpanded()
})

function stopCollapse() {
	window.clearTimeout(collapseTimer)
	if (scrollFrame !== undefined) cancelAnimationFrame(scrollFrame)
	scrollFrame = undefined
}

function expand() {
	stopCollapse()
	expanded.value = true
	nextTick(() => {
		measureExpanded()
		requestAnimationFrame(() => {
			open.value = true
		})
	})
}

function scrollToTopWithCollapse(scrollEl: HTMLElement) {
	const start = scrollEl.scrollTop
	if (start === 0) return
	const startTime = performance.now()
	const step = (now: number) => {
		const progress = Math.min(1, (now - startTime) / EXPAND_DURATION_MS)
		scrollEl.scrollTop = start * (1 - progress) ** 3
		scrollFrame = progress < 1 ? requestAnimationFrame(step) : undefined
	}
	scrollFrame = requestAnimationFrame(step)
}

function finishCollapse() {
	if (open.value || !expanded.value) return
	stopCollapse()
	const scrollEl = scrollArea.value?.$el
	if (scrollEl) scrollEl.scrollTop = 0
	expanded.value = false
}

function collapse() {
	open.value = false
	stopCollapse()
	if (prefersReducedMotion.value) {
		finishCollapse()
		return
	}
	const scrollEl = scrollArea.value?.$el
	if (scrollEl) scrollToTopWithCollapse(scrollEl)
	collapseTimer = window.setTimeout(finishCollapse, COLLAPSE_FALLBACK_MS)
}

function onScrollAreaTransitionEnd(event: TransitionEvent) {
	if (event.target === event.currentTarget && event.propertyName === 'max-height') {
		finishCollapse()
	}
}

onMounted(() => {
	resizeObserver = new ResizeObserver(() => {
		if (!expanded.value) collapsedHeight.value = content.value?.offsetHeight
		else if (open.value) measureExpanded()
	})
	if (content.value) resizeObserver.observe(content.value)
})

onBeforeUnmount(() => {
	stopCollapse()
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
		.map((option) => ({ value: option.id, label: filterOptionLabel(option) })),
)

function optionClass(option: FilterOption) {
	return [
		grid.value ? 'px-1' : 'px-2',
		!open.value && !pinnedIds.value.has(option.id) && 'opacity-0',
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

const rangeAnchor = ref<string | null>(null)

function selectRange(anchorId: string, targetId: string) {
	const ids = visibleOptions.value.map((option) => option.id)
	const anchorIndex = ids.indexOf(anchorId)
	const targetIndex = ids.indexOf(targetId)
	if (anchorIndex === -1 || targetIndex === -1) return false

	const range = ids.slice(
		Math.min(anchorIndex, targetIndex),
		Math.max(anchorIndex, targetIndex) + 1,
	)
	filters.setIncluded(
		props.type.id,
		selectedIds.value.includes(targetId)
			? selectedIds.value.filter((id) => !range.includes(id))
			: [...selectedIds.value, ...range.filter((id) => !selectedIds.value.includes(id))],
	)
	return true
}

function onOptionClick(optionId: string, event: MouseEvent) {
	if (
		grid.value &&
		event.shiftKey &&
		rangeAnchor.value &&
		selectRange(rangeAnchor.value, optionId)
	) {
		rangeAnchor.value = null
		return
	}
	toggle(optionId)
	rangeAnchor.value = optionId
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

		<div>
			<ScrollFade
				ref="scrollArea"
				class="-mr-1 pr-1"
				:disabled="!open"
				:style="heightStyle"
				@transitionend="onScrollAreaTransitionEnd"
			>
				<div ref="content" class="select-none" :class="layoutClass">
					<button
						v-for="option in visibleOptions"
						:key="option.id"
						type="button"
						:class="[OPTION_CLASS, optionClass(option)]"
						:aria-pressed="selectedIds.includes(option.id)"
						@click="onOptionClick(option.id, $event)"
					>
						<CheckIcon
							v-if="!grid && selectedIds.includes(option.id)"
							class="size-4 shrink-0"
							:stroke-width="3"
							aria-hidden="true"
						/>
						<span class="truncate">{{ filterOptionLabel(option) }}</span>
					</button>
					<Transition
						enter-from-class="opacity-0"
						enter-active-class="transition-opacity duration-200 ease-out motion-reduce:transition-none"
					>
						<button
							v-if="hasMore && !expanded"
							type="button"
							:class="TOGGLE_CLASS"
							aria-expanded="false"
							@click="expand"
						>
							{{ formatMessage(messages.more) }}
						</button>
					</Transition>
				</div>
			</ScrollFade>
			<div
				v-if="expanded"
				class="grid transition-[grid-template-rows] duration-200 ease-out motion-reduce:transition-none"
				:class="open ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'"
				:inert="!open"
			>
				<div class="-mx-1 -mb-1 min-h-0 overflow-hidden px-1 pb-1">
					<div class="pt-2">
						<button type="button" :class="TOGGLE_CLASS" aria-expanded="true" @click="collapse">
							{{ formatMessage(messages.less) }}
						</button>
					</div>
				</div>
			</div>
		</div>

		<ul v-if="selectedExtraOptions.length" class="m-0 flex list-none flex-wrap gap-1.5 p-0">
			<li v-for="option in selectedExtraOptions" :key="option.id">
				<button
					type="button"
					class="inline-flex h-7 cursor-pointer items-center gap-1 rounded-lg border border-solid border-brand bg-brand-highlight pl-2 pr-1.5 text-sm font-semibold text-brand"
					:aria-label="formatMessage(messages.remove, { option: filterOptionLabel(option) })"
					@click="toggle(option.id)"
				>
					{{ filterOptionLabel(option) }}
					<XIcon class="size-4" aria-hidden="true" />
				</button>
			</li>
		</ul>
	</div>
</template>
