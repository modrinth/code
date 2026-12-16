<script setup lang="ts">
import { CompassIcon, PlusIcon, RefreshCwIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	type DropdownFilterBarQuickFilter,
	type FilterPillOption,
	IconButton,
	ListToolbar,
	type ToolbarTab,
	ToolbarTabs,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import { quickplayMessages } from '../messages'
import type { QuickplayTab } from '../types'

const props = defineProps<{
	worldCount: number
	filterOptions: FilterPillOption[]
	showServerActions: boolean
	refreshing: boolean
}>()

const activeTab = defineModel<QuickplayTab>('tab', { required: true })
const search = defineModel<string>('search', { required: true })
const filters = defineModel<string[]>('filters', { required: true })

const emit = defineEmits<{
	addServer: [event: MouseEvent]
	browseServers: []
	refresh: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	tabsLabel: {
		id: 'app.instance.worlds.tabs-label',
		defaultMessage: 'Quickplay types',
	},
	worldsTab: {
		id: 'app.instance.worlds.tab.worlds',
		defaultMessage: 'Worlds',
	},
	searchServersLabel: {
		id: 'app.instance.worlds.search-servers-label',
		defaultMessage: 'Search servers',
	},
	searchWorldsLabel: {
		id: 'app.instance.worlds.search-worlds-label',
		defaultMessage: 'Search worlds',
	},
	searchServersPlaceholder: {
		id: 'app.instance.worlds.search-servers-placeholder',
		defaultMessage: 'Search {count, number} servers...',
	},
	searchWorldsPlaceholder: {
		id: 'app.instance.worlds.search-worlds-placeholder',
		defaultMessage: 'Search {count, number} worlds...',
	},
})

const tabs = computed<ToolbarTab<QuickplayTab>[]>(() => [
	{ value: 'servers', label: formatMessage(commonMessages.serversLabel) },
	{ value: 'worlds', label: formatMessage(messages.worldsTab) },
])

const isServersTab = computed(() => activeTab.value === 'servers')

const showQuickFilters = computed(() => isServersTab.value && props.filterOptions.length > 0)

const FILTER_KEY = 'type'

const quickFilters = computed<DropdownFilterBarQuickFilter[]>(() =>
	showQuickFilters.value
		? props.filterOptions.map((option) => ({
				key: FILTER_KEY,
				value: option.id,
				label: option.label,
			}))
		: [],
)

const toolbarFilters = computed<Record<string, string[]>>({
	get: () => (filters.value.length > 0 ? { [FILTER_KEY]: filters.value } : {}),
	set: (value) => {
		filters.value = value[FILTER_KEY] ?? []
	},
})

const searchLabel = computed(() =>
	formatMessage(isServersTab.value ? messages.searchServersLabel : messages.searchWorldsLabel),
)

const searchPlaceholder = computed(() =>
	formatMessage(
		isServersTab.value ? messages.searchServersPlaceholder : messages.searchWorldsPlaceholder,
		{ count: props.worldCount },
	),
)

const refreshLabel = computed(() =>
	formatMessage(props.refreshing ? commonMessages.refreshingLabel : commonMessages.refreshButton),
)
</script>

<template>
	<div class="flex flex-col gap-4">
		<div class="flex items-center justify-between gap-2">
			<ToolbarTabs v-model="activeTab" :tabs="tabs" :label="formatMessage(messages.tabsLabel)" />
			<div v-if="isServersTab && showServerActions" class="ml-auto flex gap-2">
				<Button type="outlined" size="lg" @click="emit('browseServers')">
					<CompassIcon aria-hidden="true" />
					{{ formatMessage(quickplayMessages.browseServers) }}
				</Button>
				<Button type="colored" color="brand" size="lg" @click="emit('addServer', $event)">
					<PlusIcon aria-hidden="true" />
					{{ formatMessage(quickplayMessages.addServer) }}
				</Button>
			</div>
		</div>
		<ListToolbar
			v-if="worldCount > 0"
			v-model:search="search"
			v-model:filters="toolbarFilters"
			:search-label="searchLabel"
			:search-placeholder="searchPlaceholder"
			:quick-filters="quickFilters"
		>
			<template #actions>
				<IconButton
					v-tooltip="refreshLabel"
					type="outlined"
					size="lg"
					:label="refreshLabel"
					:disabled="refreshing"
					@click="emit('refresh')"
				>
					<RefreshCwIcon :class="{ 'animate-spin': refreshing }" aria-hidden="true" />
				</IconButton>
			</template>
		</ListToolbar>
	</div>
</template>
