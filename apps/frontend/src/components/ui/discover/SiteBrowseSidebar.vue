<script setup lang="ts">
import { FilterXIcon, SearchIcon } from '@modrinth/assets'
import {
	BrowseSidebar,
	Button,
	commonMessages,
	defineMessages,
	injectBrowseFilters,
	NewModal,
	useScrollIndicator,
	useVIntl,
} from '@modrinth/ui'
import { useEventListener } from '@vueuse/core'
import { computed, onMounted, ref, useTemplateRef, watch } from 'vue'

const FADE_SIZE_PX = 24
const PAGE_SCROLL_SETTLE_MS = 1000

defineProps<{
	lockedBy?: string | null
}>()

const menuOpen = defineModel<boolean>('menuOpen', { default: false })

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
	clearAll: {
		id: 'discover.filters.clear-all',
		defaultMessage: 'Clear all',
	},
})

const stickyRoot = ref<HTMLElement | null>(null)
const filtersScroller = ref<HTMLElement | null>(null)
const filtersModal = useTemplateRef('filtersModal')
const { showTopFade, showBottomFade } = useScrollIndicator(filtersScroller)

const filtersFadeMask = computed(() => {
	const top = showTopFade.value ? `${FADE_SIZE_PX}px` : '0px'
	const bottom = showBottomFade.value ? `${FADE_SIZE_PX}px` : '0px'
	const mask = `linear-gradient(to bottom, transparent, #000 ${top}, #000 calc(100% - ${bottom}), transparent)`
	return { maskImage: mask, WebkitMaskImage: mask }
})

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

let lastPageScrollY = 0
let pageScrollSettleTimer: ReturnType<typeof setTimeout> | undefined
let followingPageScroll = true

function pushedBy(root: HTMLElement) {
	const stickyTop = Number.parseFloat(getComputedStyle(root).top)
	return Number.isFinite(stickyTop) ? stickyTop - root.getBoundingClientRect().top : Number.NaN
}

function followPageScroll() {
	const delta = window.scrollY - lastPageScrollY
	lastPageScrollY = window.scrollY
	const root = stickyRoot.value
	const scroller = filtersScroller.value
	if (!followingPageScroll || !root || !scroller || !(pushedBy(root) >= -1)) return
	scroller.scrollTop += delta
}

function resumeFollowingPageScroll() {
	clearTimeout(pageScrollSettleTimer)
	followingPageScroll = true
}

function scrollPageBy(top: number) {
	followingPageScroll = false
	clearTimeout(pageScrollSettleTimer)
	pageScrollSettleTimer = setTimeout(resumeFollowingPageScroll, PAGE_SCROLL_SETTLE_MS)
	window.addEventListener('scrollend', resumeFollowingPageScroll, { once: true })
	window.scrollBy({ top, behavior: 'smooth' })
}

function scrollFiltersTo(section: HTMLElement, scroller: HTMLElement) {
	const sectionRect = section.getBoundingClientRect()
	const top = sectionRect.top - scroller.getBoundingClientRect().top + scroller.scrollTop
	const bottom = top + sectionRect.height
	const visibleTop = scroller.scrollTop + FADE_SIZE_PX
	const visibleBottom = scroller.scrollTop + scroller.clientHeight - FADE_SIZE_PX
	if (top >= visibleTop && bottom <= visibleBottom) return
	const alignTop = top < visibleTop || bottom - top > visibleBottom - visibleTop
	scroller.scrollTo({
		top: alignTop ? top - FADE_SIZE_PX : bottom - scroller.clientHeight + FADE_SIZE_PX,
		behavior: 'smooth',
	})
}

function revealSection(section: HTMLElement) {
	const root = stickyRoot.value
	const scroller = filtersScroller.value
	if (!root || !scroller) return
	const offset = pushedBy(root)
	if (offset > 1) scrollPageBy(-offset)
	scrollFiltersTo(section, scroller)
}

onMounted(() => {
	lastPageScrollY = window.scrollY
})

useEventListener('scroll', followPageScroll, { passive: true })
</script>

<template>
	<div
		ref="stickyRoot"
		class="hidden flex-col lg:sticky lg:top-[calc(var(--browse-sidebar-top,0px)+1rem)] lg:flex lg:max-h-[calc(100vh-var(--browse-sidebar-top,0px)-2rem)]"
	>
		<div class="shrink-0">
			<slot name="prepend" />
		</div>

		<div
			ref="filtersScroller"
			class="-mx-1 flex min-h-0 flex-col overflow-y-auto px-1 pb-1"
			:style="filtersFadeMask"
		>
			<BrowseSidebar :locked-by="lockedBy" variant="cards" :reveal-section="revealSection" />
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
					{{ formatMessage(messages.clearAll) }}
				</Button>
				<Button type="colored" color="brand" class="flex-1" @click="filtersModal?.hide()">
					<SearchIcon aria-hidden="true" />
					{{ showResultsLabel }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>
