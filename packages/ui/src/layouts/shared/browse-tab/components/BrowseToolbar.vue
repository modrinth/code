<script setup lang="ts">
import {
	ArrowUpDownIcon,
	FilterIcon,
	GridIcon,
	ImageIcon,
	ListIcon,
	ListOrderedIcon,
	RotateCounterClockwiseIcon,
	SearchIcon,
} from '@modrinth/assets'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button, IconButton } from '#ui/components/base/buttons'
import Combobox, { type ComboboxOption } from '#ui/components/base/Combobox.vue'
import Input from '#ui/components/base/inputs/Input.vue'
import ListToolbar from '#ui/components/base/ListToolbar.vue'
import Pagination from '#ui/components/base/Pagination.vue'
import SelectMenu, { type SelectMenuOption } from '#ui/components/base/SelectMenu.vue'
import ToolbarTabs, { type ToolbarTab } from '#ui/components/base/tabs/ToolbarTabs.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages, formatProjectTypeSentence } from '#ui/utils/common-messages'
import { MAX_SEARCH_QUERY_LENGTH, type SortType } from '#ui/utils/search'

import { browseMessages } from '../messages'
import { injectBrowseManager } from '../providers/browse-manager'

defineProps<{
	stacked?: boolean
}>()

const ctx = injectBrowseManager()
const { view } = ctx
const route = useRoute()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	searchPlaceholder: {
		id: 'browse.search.placeholder',
		defaultMessage: 'Search {projectType}...',
	},
	resultsPerPage: {
		id: 'browse.results-per-page',
		defaultMessage: 'Results per page',
	},
	resultsPerPageCurrent: {
		id: 'browse.results-per-page.current',
		defaultMessage: 'Results per page: {count}',
	},
	viewPrefix: {
		id: 'browse.view-prefix',
		defaultMessage: 'View:',
	},
	sortCurrent: {
		id: 'browse.sort.current',
		defaultMessage: 'Sort: {mode}',
	},
	filterResults: {
		id: 'browse.filter-results',
		defaultMessage: 'Filter results...',
	},
	changeDisplayMode: {
		id: 'browse.change-display-mode',
		defaultMessage: 'Change display mode',
	},
	linkOverridingPreferences: {
		id: 'browse.advanced-filters.link-overriding-preferences',
		defaultMessage: "This link's filters differ from your saved advanced exclusions",
	},
	applySavedPreferences: {
		id: 'browse.advanced-filters.apply-saved-preferences',
		defaultMessage: 'Apply saved preferences',
	},
})

function hrefPath(href: string) {
	return decodeURIComponent(href.split('?')[0])
}

const projectTypeTabs = computed<ToolbarTab[]>(() =>
	(ctx.projectTypes?.value ?? [])
		.filter((link) => link.shown ?? true)
		.map((link) => ({ value: hrefPath(link.href), label: link.label, to: link.href })),
)

const activeProjectTypeTab = computed(() => {
	const path = decodeURIComponent(route.path)
	return projectTypeTabs.value.find((tab) => path === tab.value || path.startsWith(`${tab.value}/`))
		?.value
})

const sortOptions = computed<SelectMenuOption[]>(() =>
	view.sortTypes.value.map((sortType) => ({ value: sortType.name, label: sortType.display })),
)

const sortName = computed<string>({
	get: () => view.sort.value.name,
	set: (name) => {
		const sortType = view.sortTypes.value.find((candidate) => candidate.name === name)
		if (sortType) view.sort.value = sortType
	},
})

const maxResultsOptions = computed<SelectMenuOption<number>[]>(() =>
	view.maxResultsOptions.value.map((count) => ({ value: count, label: String(count) })),
)

const sortComboboxOptions = computed<ComboboxOption<SortType>[]>(() =>
	view.sortTypes.value.map((sortType) => ({ value: sortType, label: sortType.display })),
)

const maxResultsComboboxOptions = computed<ComboboxOption<number>[]>(() =>
	view.maxResultsOptions.value.map((count) => ({
		value: count,
		label: formatMessage(commonMessages.itemCountLabel, { count }),
	})),
)

const displayModeIcon = computed(() => {
	const mode = ctx.display?.mode.value
	return mode === 'grid' ? GridIcon : mode === 'gallery' ? ImageIcon : ListIcon
})

const searchPlaceholder = computed(() =>
	formatMessage(messages.searchPlaceholder, {
		projectType: formatProjectTypeSentence(formatMessage, ctx.projectType.value, 2),
	}),
)
</script>

<template>
	<div class="flex flex-col gap-4">
		<ToolbarTabs
			v-if="projectTypeTabs.length > 1"
			:model-value="activeProjectTypeTab"
			:tabs="projectTypeTabs"
			:label="formatMessage(browseMessages.projectTypes)"
			replace
			class="self-start"
		/>

		<div v-if="stacked" class="flex flex-col gap-2">
			<div class="flex flex-col gap-4">
				<Input
					v-model="view.query.value"
					:icon="SearchIcon"
					type="text"
					autocomplete="off"
					:spellcheck="false"
					:maxlength="MAX_SEARCH_QUERY_LENGTH"
					:placeholder="searchPlaceholder"
					clearable
					wrapper-class="w-full"
					size="large"
					@clear="view.clearSearch()"
				/>

				<div class="flex flex-wrap items-center gap-2">
					<Combobox
						v-model="view.sort.value"
						:options="sortComboboxOptions"
						trigger-type="base"
						class="!w-[16rem] min-w-max max-w-full flex-grow md:flex-grow-0"
					>
						<template #prefix>
							<span class="font-semibold text-primary">
								{{ formatMessage(commonMessages.sortByLabel) }}
							</span>
						</template>
					</Combobox>

					<Combobox
						v-model="view.maxResults.value"
						:options="maxResultsComboboxOptions"
						trigger-type="base"
						class="!w-[11rem] min-w-max max-w-full flex-grow md:flex-grow-0"
					>
						<template #prefix>
							<span class="font-semibold text-primary">{{
								formatMessage(messages.viewPrefix)
							}}</span>
						</template>
					</Combobox>

					<Button
						v-if="ctx.filtersMenuOpen"
						class="lg:hidden"
						@click="ctx.filtersMenuOpen.value = true"
					>
						{{ formatMessage(messages.filterResults) }}
					</Button>

					<IconButton
						v-if="ctx.display"
						:label="formatMessage(messages.changeDisplayMode)"
						@click="ctx.display.cycle()"
					>
						<component :is="displayModeIcon" aria-hidden="true" />
					</IconButton>

					<Pagination
						:page="view.page.value"
						:count="view.pageCount.value"
						class="mx-auto sm:ml-auto sm:mr-0"
						@switch-page="view.setPage"
					/>
				</div>
			</div>
		</div>

		<ListToolbar
			v-else
			v-model:search="view.query.value"
			:search-placeholder="searchPlaceholder"
			:search-maxlength="MAX_SEARCH_QUERY_LENGTH"
			:page="view.page.value"
			:page-count="view.pageCount.value"
			@clear-search="view.clearSearch()"
			@switch-page="view.setPage"
		>
			<template #controls>
				<IconButton
					v-if="ctx.filtersMenuOpen"
					v-tooltip="formatMessage(messages.filterResults)"
					type="outlined"
					size="lg"
					class="lg:hidden"
					:label="formatMessage(messages.filterResults)"
					@click="ctx.filtersMenuOpen.value = true"
				>
					<FilterIcon aria-hidden="true" />
				</IconButton>

				<SelectMenu
					v-model="view.maxResults.value"
					:options="maxResultsOptions"
					:icon="ListOrderedIcon"
					:label="formatMessage(messages.resultsPerPageCurrent, { count: view.maxResults.value })"
					:tooltip="formatMessage(messages.resultsPerPage)"
				/>

				<SelectMenu
					v-model="sortName"
					:options="sortOptions"
					:icon="ArrowUpDownIcon"
					:label="formatMessage(messages.sortCurrent, { mode: view.sort.value.display })"
				/>

				<IconButton
					v-if="ctx.display"
					v-tooltip="formatMessage(messages.changeDisplayMode)"
					type="outlined"
					size="lg"
					:label="formatMessage(messages.changeDisplayMode)"
					@click="ctx.display.cycle()"
				>
					<component :is="displayModeIcon" aria-hidden="true" />
				</IconButton>
			</template>
		</ListToolbar>

		<Admonition
			v-if="view.linkOverridesAdvancedPrefs.value"
			type="info"
			:header="formatMessage(messages.linkOverridingPreferences)"
			inline-actions
			center-content
		>
			<template #actions>
				<Button type="colored" color="blue" @click="view.applySavedAdvancedPrefs()">
					<RotateCounterClockwiseIcon aria-hidden="true" />
					{{ formatMessage(messages.applySavedPreferences) }}
				</Button>
			</template>
		</Admonition>
	</div>
</template>
