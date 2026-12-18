<script setup lang="ts">
import { FunnelPlusIcon, SearchIcon } from '@modrinth/assets'
import { computed, useSlots } from 'vue'

import Collapsible from '#ui/components/base/Collapsible.vue'
import DropdownFilterBar, {
	type DropdownFilterBarCategory,
	type DropdownFilterBarQuickFilter,
} from '#ui/components/base/DropdownFilterBar.vue'
import Input from '#ui/components/base/inputs/Input.vue'
import Pagination from '#ui/components/base/Pagination.vue'
import { useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

export type ListToolbarValue = Record<string, string[]>

const props = withDefaults(
	defineProps<{
		searchPlaceholder?: string
		searchLabel?: string
		searchMaxlength?: number
		filterCategories?: DropdownFilterBarCategory[]
		quickFilters?: DropdownFilterBarQuickFilter[]
		page?: number
		pageCount?: number
		pageLink?: (page: number) => string | undefined
		filtersShown?: boolean
		inlineFilters?: boolean
	}>(),
	{
		searchPlaceholder: undefined,
		searchLabel: undefined,
		searchMaxlength: undefined,
		filterCategories: () => [],
		quickFilters: () => [],
		page: 1,
		pageCount: 0,
		pageLink: undefined,
		filtersShown: undefined,
		inlineFilters: false,
	},
)

const search = defineModel<string>('search')
const filters = defineModel<ListToolbarValue>('filters', { default: () => ({}) })

const emit = defineEmits<{
	clearSearch: []
	switchPage: [page: number]
	filterOptionHover: [categoryKey: string, value: string]
}>()

const slots = useSlots()
const { formatMessage } = useVIntl()

const addFilterButtonClass =
	'!h-8 !gap-1.5 !rounded-xl !px-3 !font-medium !text-primary [&>svg]:!size-4'

const showToolbarPagination = computed(
	() => props.pageCount > 1 && !(props.inlineFilters && showFilterRow.value),
)

const showFilterRow = computed(
	() =>
		props.filtersShown ??
		(props.filterCategories.length > 0 || props.quickFilters.length > 0 || !!slots.filters),
)
</script>

<template>
	<div class="flex flex-col">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<slot name="leading">
				<Input
					v-if="search !== undefined"
					v-model="search"
					:icon="SearchIcon"
					type="text"
					autocomplete="off"
					:spellcheck="false"
					:maxlength="searchMaxlength"
					size="medium"
					wrapper-class="min-w-[12rem] flex-1"
					clearable
					:clear-label="formatMessage(commonMessages.clearButton)"
					:aria-label="searchLabel ?? searchPlaceholder"
					:placeholder="searchPlaceholder"
					@clear="emit('clearSearch')"
				/>
			</slot>
			<div
				v-if="showToolbarPagination || $slots.controls || $slots.actions"
				class="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-2"
			>
				<slot name="controls" />
				<slot name="actions" />
				<Pagination
					v-if="showToolbarPagination"
					:page="page"
					:count="pageCount"
					:link-function="pageLink"
					animate-width
					@switch-page="(nextPage) => emit('switchPage', nextPage)"
				/>
			</div>
		</div>

		<Collapsible :collapsed="!showFilterRow" :duration-ms="200" overflow-visible fade>
			<div class="flex flex-wrap items-center gap-2 pt-4">
				<slot name="filters">
					<DropdownFilterBar
						v-model="filters"
						:categories="filterCategories"
						:quick-filters="quickFilters"
						:show-label="false"
						:inline="inlineFilters"
						:add-label="formatMessage(commonMessages.addFilterButton)"
						:add-button-class="addFilterButtonClass"
						:add-button-icon="FunnelPlusIcon"
						:show-clear-button="false"
						add-button-size="sm"
						compact
						checkbox-position="right"
						apply-immediately
						@option-hover="(categoryKey, value) => emit('filterOptionHover', categoryKey, value)"
					>
						<template v-if="$slots['filter-footer']" #category-footer="{ category }">
							<slot name="filter-footer" :category="category" />
						</template>
						<template v-if="$slots['filter-footer']" #preview-footer="{ category }">
							<slot name="filter-footer" :category="category" />
						</template>
					</DropdownFilterBar>
				</slot>
				<Pagination
					v-if="inlineFilters && pageCount > 1"
					class="ml-auto"
					:page="page"
					:count="pageCount"
					:link-function="pageLink"
					animate-width
					@switch-page="(nextPage) => emit('switchPage', nextPage)"
				/>
			</div>
		</Collapsible>
	</div>
</template>
