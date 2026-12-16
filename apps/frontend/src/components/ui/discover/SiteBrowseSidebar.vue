<script setup lang="ts">
import { FilterXIcon, SearchIcon } from '@modrinth/assets'
import {
	BrowseSidebar,
	Button,
	commonMessages,
	defineMessages,
	injectBrowseFilters,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useEventListener, useMediaQuery, useResizeObserver, useScroll } from '@vueuse/core'
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue'

defineProps<{
	lockedBy?: string | null
}>()

const menuOpen = defineModel<boolean>('menuOpen', { default: false })
const reservedHeight = defineModel<number>('reservedHeight', { default: 0 })

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()

const messages = defineMessages({
	showResults: {
		id: 'discover.filters.show-results',
		defaultMessage: 'Show {count, plural, one {# result} other {# results}}',
	},
	showResultsUncounted: {
		id: 'discover.filters.show-results-uncounted',
		defaultMessage: 'Show results',
	},
})

const filtersModal = useTemplateRef('filtersModal')
const column = useTemplateRef('column')
const header = useTemplateRef('header')
const filtersScroller = useTemplateRef('filtersScroller')
const filtersList = useTemplateRef('filtersList')

const VIEWPORT_GAP = 16
const RESERVED_HEIGHT_RATIO = 0.25

const isDesktop = useMediaQuery('(min-width: 1024px)')
const isTallViewport = useMediaQuery('(min-height: 800px)')
const activeScroller = computed(() => (isTallViewport.value ? filtersScroller.value : column.value))

const { arrivedState, measure } = useScroll(activeScroller)
useResizeObserver([column, filtersScroller, filtersList], () => measure())

const columnMaxHeight = ref<number>()

function updateColumnSize() {
	const columnEl = column.value
	const aside = columnEl?.parentElement
	if (!isDesktop.value || !columnEl || !aside || !filtersScroller.value) {
		columnMaxHeight.value = undefined
		reservedHeight.value = 0
		return
	}
	const stickyTop = parseFloat(getComputedStyle(columnEl).top) || 0
	const columnTop = Math.max(aside.getBoundingClientRect().top, stickyTop)
	columnMaxHeight.value = window.innerHeight - VIEWPORT_GAP - columnTop
	const naturalHeight = (header.value?.offsetHeight ?? 0) + filtersScroller.value.scrollHeight
	const stuckHeight = Math.min(naturalHeight, window.innerHeight - VIEWPORT_GAP - stickyTop)
	reservedHeight.value = Math.round(stuckHeight * RESERVED_HEIGHT_RATIO)
}

useEventListener(window, 'scroll', updateColumnSize, { passive: true })
useEventListener(window, 'resize', updateColumnSize, { passive: true })
useResizeObserver([header, filtersList], updateColumnSize)
watch([isDesktop, isTallViewport], () => {
	updateColumnSize()
	measure()
})
onMounted(updateColumnSize)

const showResultsLabel = computed(() =>
	filters.isServerType.value
		? formatMessage(messages.showResultsUncounted)
		: formatMessage(messages.showResults, { count: filters.resultCount.value }),
)

let filtersWhenOpened = ''

function filtersSnapshot() {
	return JSON.stringify(filters.selected.value)
}

watch(menuOpen, (open) => {
	if (!open) return
	filtersWhenOpened = filtersSnapshot()
	filtersModal.value?.show()
})

function onFiltersModalHide() {
	menuOpen.value = false
	if (filtersSnapshot() !== filtersWhenOpened) {
		window.scrollTo({ top: 0, behavior: 'instant' })
	}
}
</script>

<template>
	<div
		ref="column"
		class="hidden flex-col lg:sticky lg:top-[calc(var(--browse-sidebar-top,0px)+1rem)] lg:flex lg:max-h-[calc(100vh-var(--browse-sidebar-top,0px)-2rem)] lg:overflow-y-auto lg:[@media(min-height:800px)]:overflow-y-hidden"
		:style="{ maxHeight: columnMaxHeight === undefined ? undefined : `${columnMaxHeight}px` }"
	>
		<div ref="header" class="flex shrink-0 flex-col">
			<slot name="prepend" />
		</div>
		<div
			ref="filtersScroller"
			class="flex flex-col [@media(min-height:800px)]:min-h-0 [@media(min-height:800px)]:flex-1 [@media(min-height:800px)]:overflow-y-auto"
		>
			<div
				aria-hidden="true"
				class="pointer-events-none sticky top-0 z-10 -mb-6 h-6 shrink-0 bg-gradient-to-b from-surface-1 to-transparent transition-opacity duration-200 motion-reduce:transition-none"
				:class="arrivedState.top ? 'opacity-0' : 'opacity-100'"
			/>
			<BrowseSidebar ref="filtersList" :locked-by="lockedBy" variant="cards" />
			<div
				aria-hidden="true"
				class="pointer-events-none sticky bottom-0 -mt-6 h-6 shrink-0 bg-gradient-to-t from-surface-1 to-transparent transition-opacity duration-200 motion-reduce:transition-none"
				:class="arrivedState.bottom ? 'opacity-0' : 'opacity-100'"
			/>
		</div>
	</div>

	<NewModal
		ref="filtersModal"
		:header="formatMessage(commonMessages.filtersLabel)"
		:on-hide="onFiltersModalHide"
		mobile-sheet
		scrollable
		no-padding
		actions-divider
		max-content-height="none"
		width="30rem"
	>
		<BrowseSidebar :locked-by="lockedBy" variant="flat" />
		<template #actions>
			<div class="flex gap-2">
				<Button :disabled="filters.activeCount.value === 0" @click="filters.clearAll()">
					<FilterXIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.clearAllButton) }}
				</Button>
				<Button type="colored" color="brand" class="flex-1" @click="filtersModal?.hide()">
					<SearchIcon aria-hidden="true" />
					{{ showResultsLabel }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
