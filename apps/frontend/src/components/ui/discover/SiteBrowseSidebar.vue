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
import { computed, useTemplateRef, watch } from 'vue'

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

const filtersModal = useTemplateRef('filtersModal')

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
		class="hidden flex-col lg:sticky lg:top-[calc(var(--browse-sidebar-top,0px)+1rem)] lg:flex lg:max-h-[calc(100vh-var(--browse-sidebar-top,0px)-2rem)] lg:overflow-y-auto"
	>
		<slot name="prepend" />
		<BrowseSidebar :locked-by="lockedBy" variant="cards" />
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
