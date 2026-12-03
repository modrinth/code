<script setup lang="ts">
import { UpdatedIcon } from '@modrinth/assets'
import type { BrowseFilterSection, FilterOption, FilterType } from '@modrinth/ui'
import {
	AdvancedFiltersPersistenceNote,
	commonMessages,
	defineMessages,
	injectBrowseFilters,
	SearchSidebarFilter,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import type { Component } from 'vue'
import { computed, ref } from 'vue'

import FilterChip from './filter-chip.vue'
import { filterPriority, filterSectionKind, isLoaderFilterType } from './filter-kinds'
import FilterRow from './filter-row.vue'
import LockedTooltip from './locked-tooltip.vue'
import VersionSelect from './version-select.vue'

const props = defineProps<{
	lockedBy?: string | null
}>()

const ACTION_CLASS =
	'inline-flex cursor-pointer items-center gap-1 border-none bg-transparent p-0 text-sm font-semibold text-secondary transition-colors hover:text-contrast'

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()
const { sections, toggles, serverEnvironment, lockedMessages, resultCount } = filters

const messages = defineMessages({
	lockedBy: {
		id: 'app.browse.filters.locked-by',
		defaultMessage: 'This filter is set by {name}',
	},
	showMore: {
		id: 'app.browse.filters.show-more',
		defaultMessage: '+{count} more',
	},
	showFewer: {
		id: 'app.browse.filters.show-fewer',
		defaultMessage: 'Show fewer',
	},
})

const expandedTypes = ref<string[]>([])

const visibleSections = computed(() =>
	[...sections.value]
		.filter((section) => section.locked || section.type.options.length > 0)
		.sort((a, b) => filterPriority(b.type) - filterPriority(a.type)),
)
const inlineSections = computed(() =>
	visibleSections.value.filter((section) => filterSectionKind(section.type) !== 'accordion'),
)
const accordionSections = computed(() =>
	visibleSections.value.filter((section) => filterSectionKind(section.type) === 'accordion'),
)

const lockedText = computed(() =>
	props.lockedBy
		? formatMessage(messages.lockedBy, { name: props.lockedBy })
		: (lockedMessages.value?.providedBy ?? ''),
)

function lockedOptions(type: FilterType): FilterOption[] {
	return filters.provided.value
		.filter((filter) => filter.type === type.id && !filter.negative)
		.map<FilterOption>(
			(filter) =>
				type.options.find((option) => option.id === filter.option) ?? {
					id: filter.option,
					method: 'or',
					value: filter.option,
				},
		)
}

function isExpanded(type: FilterType) {
	return expandedTypes.value.includes(type.id)
}

function toggleExpanded(type: FilterType) {
	expandedTypes.value = isExpanded(type)
		? expandedTypes.value.filter((id) => id !== type.id)
		: [...expandedTypes.value, type.id]
}

function chipOptions(type: FilterType) {
	if (type.display !== 'expandable' || isExpanded(type)) return type.options
	const defaults = type.default_values
	return type.options.filter(
		(option) => defaults.includes(option.id) || filters.optionState(type, option) !== 'off',
	)
}

function hiddenOptionCount(type: FilterType) {
	return type.options.length - chipOptions(type).length
}

function optionLabel(option: FilterOption) {
	return option.formatted_name ?? option.id
}

function optionIcon(option: FilterOption): Component | undefined {
	return option.icon && typeof option.icon !== 'string' ? option.icon : undefined
}

function optionIconColor(type: FilterType, option: FilterOption) {
	return isLoaderFilterType(type) ? `var(--color-platform-${option.id})` : undefined
}

function selectRadio(section: BrowseFilterSection, option: FilterOption) {
	const included = filters.optionState(section.type, option) === 'included'
	filters.setIncluded(section.type.id, included ? [] : [option.id])
}

function selectServerEnvironment(option: FilterOption) {
	serverEnvironment.selection.value = [
		{ type: serverEnvironment.filterType.value.id, option: option.id, negative: false },
	]
}

function isServerEnvironmentSelected(option: FilterOption) {
	return serverEnvironment.selection.value.some((filter) => filter.option === option.id)
}

function setAdvancedCollapsed(section: BrowseFilterSection, collapsed: boolean) {
	if (section.type.id === 'advanced') filters.advancedCollapsed.value = collapsed
}
</script>

<template>
	<div class="flex flex-col">
		<div class="flex flex-col gap-4 p-4">
			<div v-if="toggles.length" class="flex flex-col gap-2">
				<label
					v-for="toggle in toggles"
					:key="toggle.id"
					class="flex cursor-pointer items-center justify-between gap-3 text-sm font-semibold text-contrast"
				>
					{{ toggle.label }}
					<Toggle
						v-model="toggle.model.value"
						small
						class="shrink-0"
						@update:model-value="filters.notifyChange()"
					/>
				</label>
			</div>

			<section v-if="serverEnvironment.shown.value" class="flex flex-col gap-1.5">
				<h3 class="m-0 text-sm font-semibold text-secondary">
					{{ serverEnvironment.filterType.value.formatted_name }}
				</h3>
				<div role="radiogroup" class="flex flex-col gap-0.5">
					<FilterRow
						v-for="option in serverEnvironment.filterType.value.options"
						:key="option.id"
						variant="radio"
						:label="optionLabel(option)"
						:state="isServerEnvironmentSelected(option) ? 'included' : 'off'"
						@toggle="selectServerEnvironment(option)"
					/>
				</div>
			</section>

			<section
				v-for="section in inlineSections"
				:key="section.type.id"
				class="flex flex-col gap-1.5"
			>
				<div class="flex items-baseline justify-between gap-2">
					<h3 class="m-0 text-sm font-semibold text-secondary">
						{{ section.type.formatted_name }}
					</h3>
					<button
						v-if="section.overridden && lockedMessages?.syncButton"
						type="button"
						:class="ACTION_CLASS"
						@click="filters.relock(section.type.id)"
					>
						<UpdatedIcon class="size-4" aria-hidden="true" />
						{{ lockedMessages.syncButton }}
					</button>
					<button
						v-else-if="section.selectedCount > 0"
						type="button"
						:class="ACTION_CLASS"
						@click="filters.clearSection(section.type.id)"
					>
						{{ formatMessage(commonMessages.clearButton) }}
					</button>
				</div>

				<template v-if="section.locked">
					<div v-if="filterSectionKind(section.type) === 'rows'" class="flex flex-col gap-0.5">
						<LockedTooltip
							v-for="option in lockedOptions(section.type)"
							:key="option.id"
							:text="lockedText"
							class="flex w-full"
							@unlock="filters.unlock(section.type.id)"
						>
							<FilterRow
								variant="check"
								state="locked"
								:label="optionLabel(option)"
								:icon="optionIcon(option)"
							/>
						</LockedTooltip>
					</div>
					<div v-else class="flex flex-wrap gap-1.5">
						<LockedTooltip
							v-for="option in lockedOptions(section.type)"
							:key="option.id"
							:text="lockedText"
							class="inline-flex max-w-full"
							@unlock="filters.unlock(section.type.id)"
						>
							<FilterChip
								state="locked"
								:label="optionLabel(option)"
								:icon="optionIcon(option)"
								:icon-color="optionIconColor(section.type, option)"
							/>
						</LockedTooltip>
					</div>
				</template>

				<VersionSelect
					v-else-if="filterSectionKind(section.type) === 'select'"
					:type="section.type"
				/>

				<div
					v-else-if="filterSectionKind(section.type) === 'rows'"
					class="flex flex-col gap-0.5"
				>
					<FilterRow
						v-for="option in section.type.options"
						:key="option.id"
						variant="check"
						:label="optionLabel(option)"
						:icon="optionIcon(option)"
						:state="filters.optionState(section.type, option)"
						@toggle="filters.toggleOption(section.type, option)"
					/>
				</div>

				<div
					v-else-if="filterSectionKind(section.type) === 'radio'"
					role="radiogroup"
					class="flex flex-col gap-0.5"
				>
					<FilterRow
						v-for="option in section.type.options"
						:key="option.id"
						variant="radio"
						:label="optionLabel(option)"
						:state="filters.optionState(section.type, option)"
						@toggle="selectRadio(section, option)"
					/>
				</div>

				<div v-else class="flex flex-wrap gap-1.5">
					<FilterChip
						v-for="option in chipOptions(section.type)"
						:key="option.id"
						:label="optionLabel(option)"
						:state="filters.optionState(section.type, option)"
						:excludable="section.type.supports.includes('exclude')"
						:icon="optionIcon(option)"
						:icon-color="optionIconColor(section.type, option)"
						@toggle="filters.toggleOption(section.type, option)"
						@exclude="filters.toggleExcluded(section.type, option)"
					/>
					<button
						v-if="section.type.display === 'expandable' && hiddenOptionCount(section.type) > 0"
						type="button"
						class="inline-flex cursor-pointer items-center rounded-full border border-dashed border-surface-5 bg-transparent px-2.5 py-1 text-sm font-semibold text-secondary transition-colors hover:text-contrast"
						@click="toggleExpanded(section.type)"
					>
						{{ formatMessage(messages.showMore, { count: hiddenOptionCount(section.type) }) }}
					</button>
					<button
						v-else-if="section.type.display === 'expandable' && isExpanded(section.type)"
						type="button"
						class="inline-flex cursor-pointer items-center rounded-full border border-dashed border-surface-5 bg-transparent px-2.5 py-1 text-sm font-semibold text-secondary transition-colors hover:text-contrast"
						@click="toggleExpanded(section.type)"
					>
						{{ formatMessage(messages.showFewer) }}
					</button>
				</div>
			</section>
		</div>

		<SearchSidebarFilter
			v-for="section in accordionSections"
			:key="section.type.id"
			v-model:selected-filters="filters.selected.value"
			v-model:toggled-groups="filters.toggledGroups.value"
			v-model:overridden-provided-filter-types="filters.overriddenTypes.value"
			:provided-filters="filters.provided.value"
			:filter-type="section.type"
			:project-type="filters.projectType.value"
			dropdown-direction="up"
			:result-count="filters.isServerType.value ? undefined : resultCount"
			:loading="filters.isServerType.value ? undefined : filters.loading.value"
			:refreshing="filters.isServerType.value ? undefined : filters.refreshing.value"
			class="border-0 border-t border-solid border-surface-5"
			button-class="button-animation flex flex-col gap-1 px-4 py-3 w-full bg-transparent cursor-pointer border-none hover:bg-surface-4"
			content-class="mt-2 mb-3"
			inner-panel-class="ml-2 mr-3"
			selected-project-class="bg-surface-4 border border-solid border-surface-5"
			:open-by-default="
				section.type.id === 'advanced' ? !filters.advancedCollapsed.value : true
			"
			@on-open="setAdvancedCollapsed(section, false)"
			@on-close="setAdvancedCollapsed(section, true)"
		>
			<template #header>
				<h3 class="m-0 text-sm font-semibold text-secondary">
					{{ section.type.formatted_name }}
				</h3>
			</template>
			<template v-if="section.type.id === 'advanced'" #prefix>
				<AdvancedFiltersPersistenceNote />
			</template>
		</SearchSidebarFilter>
	</div>
</template>
