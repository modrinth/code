<script setup lang="ts">
import { PlusIcon, SquarePlusIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	groupingMessages,
	ListToolbar,
	type ToolbarTab,
	ToolbarTabs,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import { injectInstanceCreation } from '@/features/instances/instance-creation-context'

import {
	injectLibraryActions,
	injectLibrarySelection,
	injectLibraryView,
} from '../../library-context'
import type { LibraryTab } from '../../types'
import GroupMenu from './group-menu.vue'
import SortMenu from './sort-menu.vue'
import { useLibraryFilterCategories } from './use-library-filter-categories'

const { search, filters, activeTab, tabInstances, groupsLoaded } = injectLibraryView()

const showingEmptyStateCta = computed(
	() => groupsLoaded.value && activeTab.value !== 'available' && tabInstances.value.length === 0,
)
const { selectedInstanceIds } = injectLibrarySelection()
const instanceCreation = injectInstanceCreation()
const { openNewGroupModal } = injectLibraryActions()
const filterCategories = useLibraryFilterCategories()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	tabsLabel: { id: 'app.library.tabs.label', defaultMessage: 'Library sections' },
	availableTab: { id: 'app.library.tabs.cloud', defaultMessage: 'Cloud' },
	searchLabel: { id: 'app.library.search.label', defaultMessage: 'Search instances' },
	searchPlaceholder: {
		id: 'app.library.search.instances-placeholder',
		defaultMessage: 'Search {count, plural, one {# instance} other {# instances}}...',
	},
})

const tabs = computed<ToolbarTab<LibraryTab>[]>(() => [
	{ value: 'installed', label: formatMessage(commonMessages.installedLabel) },
	{ value: 'available', label: formatMessage(messages.availableTab) },
])

const searchPlaceholder = computed(() =>
	formatMessage(messages.searchPlaceholder, { count: tabInstances.value.length }),
)

function openNewGroup(event: MouseEvent) {
	openNewGroupModal(selectedInstanceIds.value, event)
}
</script>

<template>
	<div class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<ToolbarTabs v-model="activeTab" :tabs="tabs" :label="formatMessage(messages.tabsLabel)" />
			<div class="ml-auto flex gap-2">
				<Button
					v-if="activeTab === 'installed' && tabInstances.length > 0"
					type="outlined"
					size="lg"
					@click="openNewGroup"
				>
					<SquarePlusIcon aria-hidden="true" />
					{{ formatMessage(groupingMessages.newGroup) }}
				</Button>
				<Button
					v-if="!showingEmptyStateCta"
					type="colored"
					color="brand"
					size="lg"
					@click="instanceCreation.showCreationModal()"
				>
					<PlusIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.newInstanceButton) }}
				</Button>
			</div>
		</div>
		<ListToolbar
			v-if="tabInstances.length > 0"
			v-model:search="search"
			v-model:filters="filters"
			:search-label="formatMessage(messages.searchLabel)"
			:search-placeholder="searchPlaceholder"
			:filter-categories="filterCategories"
		>
			<template #controls>
				<SortMenu />
				<GroupMenu />
			</template>
		</ListToolbar>
	</div>
</template>
