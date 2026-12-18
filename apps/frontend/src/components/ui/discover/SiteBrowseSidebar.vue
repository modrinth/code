<script setup lang="ts">
import { FilterXIcon, SearchIcon } from '@modrinth/assets'
import {
	BrowseSidebar,
	Button,
	commonMessages,
	defineMessages,
	injectBrowseFilters,
	LegacyBrowseSidebar,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import { useEventListener, useMediaQuery, useResizeObserver, useScroll } from '@vueuse/core'
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue'

defineProps<{
	lockedBy?: string | null
}>()

const menuOpen = defineModel<boolean>('menuOpen', { default: false })

const { formatMessage } = useVIntl()
const flags = useFeatureFlags()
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
const filtersList = useTemplateRef('filtersList')

const VIEWPORT_GAP = 16

const isDesktop = useMediaQuery('(min-width: 1024px)')

const { arrivedState, measure } = useScroll(column)
useResizeObserver([column, filtersList], () => measure())

const columnMaxHeight = ref<number>()
const scrollbarGutter = ref(0)

function updateColumnSize() {
	const columnEl = column.value
	const aside = columnEl?.parentElement
	if (!isDesktop.value || !columnEl || !aside) {
		columnMaxHeight.value = undefined
		return
	}
	scrollbarGutter.value = columnEl.offsetWidth - columnEl.clientWidth
	const style = getComputedStyle(columnEl)
	const stickyTop = parseFloat(style.top) || 0
	const marginTop = parseFloat(style.marginTop) || 0
	const marginBottom = parseFloat(style.marginBottom) || 0
	const columnTop = Math.max(aside.getBoundingClientRect().top + marginTop, stickyTop)
	columnMaxHeight.value = window.innerHeight - VIEWPORT_GAP - marginBottom - columnTop
}

useEventListener('scroll', updateColumnSize, { passive: true })
useEventListener('resize', updateColumnSize, { passive: true })
useResizeObserver(filtersList, updateColumnSize)
watch(isDesktop, () => {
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
		class="hidden flex-col lg:sticky lg:top-[calc(var(--browse-sidebar-top,0px)+0.25rem)] lg:-my-3 lg:-ml-3 lg:mr-[calc((-1.5rem-var(--browse-sidebar-gutter,0px))/2)] lg:flex lg:max-h-[calc(100vh-var(--browse-sidebar-top,0px)-0.5rem)] lg:overflow-y-auto lg:p-3 lg:pr-[calc((1.5rem-var(--browse-sidebar-gutter,0px))/2)] lg:[scrollbar-gutter:stable]"
		:style="{
			maxHeight: columnMaxHeight === undefined ? undefined : `${columnMaxHeight}px`,
			'--browse-sidebar-gutter': `${scrollbarGutter}px`,
		}"
	>
		<div
			aria-hidden="true"
			class="pointer-events-none sticky -top-3 z-10 -mb-6 -ml-3 -mr-[calc((1.5rem-var(--browse-sidebar-gutter,0px))/2)] h-6 shrink-0 bg-gradient-to-b from-surface-1 to-transparent transition-opacity duration-200 motion-reduce:transition-none"
			:class="arrivedState.top ? 'opacity-0' : 'opacity-100'"
		/>
		<slot name="prepend" />
		<BrowseSidebar
			v-if="flags.filterSidebarRedesign"
			ref="filtersList"
			:locked-by="lockedBy"
			variant="cards"
		/>
		<LegacyBrowseSidebar v-else ref="filtersList" layout="cards" />
		<div
			aria-hidden="true"
			class="pointer-events-none sticky -bottom-3 -ml-3 -mr-[calc((1.5rem-var(--browse-sidebar-gutter,0px))/2)] -mt-6 h-6 shrink-0 bg-gradient-to-t from-surface-1 to-transparent transition-opacity duration-200 motion-reduce:transition-none"
			:class="arrivedState.bottom ? 'opacity-0' : 'opacity-100'"
		/>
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
		<BrowseSidebar v-if="flags.filterSidebarRedesign" :locked-by="lockedBy" variant="flat" />
		<LegacyBrowseSidebar v-else layout="flat" />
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
