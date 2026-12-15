<script setup lang="ts">
import { DropdownIcon, InfoIcon, RefreshCwIcon, TriangleAlertIcon } from '@modrinth/assets'
import type { Component } from 'vue'
import { computed, ref } from 'vue'

import Accordion from '#ui/components/base/Accordion.vue'
import IconButton from '#ui/components/base/buttons/IconButton.vue'
import Collapsible from '#ui/components/base/Collapsible.vue'
import TagItem from '#ui/components/base/TagItem.vue'
import Toggle from '#ui/components/base/Toggle.vue'
import SearchSidebarFilter from '#ui/components/search/SearchSidebarFilter.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'
import type { FilterOption, FilterType, FilterValue } from '#ui/utils/search'

import { type BrowseFilterSection, injectBrowseFilters } from '../../providers/browse-filters'
import AdvancedFiltersPersistenceNote from '../AdvancedFiltersPersistenceNote.vue'
import {
	filterPriority,
	filterSectionKind,
	isCategoryFilterType,
	isLoaderFilterType,
} from './filter-kinds'
import FilterChip from './FilterChip.vue'
import FilterSection from './FilterSection.vue'
import LockedValue from './LockedValue.vue'
import NestedFilterChips from './NestedFilterChips.vue'
import SearchableOptions from './SearchableOptions.vue'

const CHIP_QUICK_COUNT = 8
const TOGGLE_CLASS =
	'inline-flex h-7 cursor-pointer items-center whitespace-nowrap rounded-lg border-none bg-transparent px-2 text-sm font-semibold text-secondary transition-colors hover:bg-surface-4 hover:text-contrast'
const CARD_CLASS = 'shadow-card flex flex-col rounded-2xl border border-surface-4 bg-surface-3 py-2'
const ADVANCED_FILTER_ID = 'advanced'
const GAME_VERSION_FILTER_ID = 'game_version'

type SidebarGroup = { key: string; lead: boolean; sections: BrowseFilterSection[] }

const props = withDefaults(
	defineProps<{
		lockedBy?: string | null
		variant?: 'flat' | 'cards'
		showTitle?: boolean
	}>(),
	{
		lockedBy: null,
		variant: 'flat',
		showTitle: false,
	},
)

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()
const { sections, toggles, serverEnvironment, lockedMessages, resultCount } = filters

const messages = defineMessages({
	lockedBy: {
		id: 'browse.filters.locked-by',
		defaultMessage: 'Locked to match {name}',
	},
	mayNotRun: {
		id: 'browse.filters.may-not-run',
		defaultMessage: 'Results may not run in {name}',
	},
	showMore: {
		id: 'browse.filters.show-more',
		defaultMessage: '{count} more',
	},
	showFewer: {
		id: 'browse.filters.show-fewer',
		defaultMessage: 'Less',
	},
})

const expandedTypes = ref<string[]>([])

const visibleSections = computed(() =>
	[...sections.value]
		.filter(
			(section) =>
				section.locked || section.type.options.length > 0 || !!section.type.allows_custom_options,
		)
		.sort((a, b) => filterPriority(b.type) - filterPriority(a.type)),
)

const compatibilitySections = computed(() =>
	visibleSections.value.filter(
		(section) => filterPriority(section.type) > 0 && filterSectionKind(section.type) !== 'nested',
	),
)
const contentSections = computed(() =>
	visibleSections.value.filter(
		(section) =>
			filterPriority(section.type) === 0 &&
			!['nested', 'project'].includes(filterSectionKind(section.type)),
	),
)
const projectSections = computed(() =>
	visibleSections.value.filter((section) => filterSectionKind(section.type) === 'project'),
)
const nestedSections = computed(() =>
	visibleSections.value.filter((section) => filterSectionKind(section.type) === 'nested'),
)

const cards = computed(() => props.variant === 'cards')

const hasLead = computed(() => toggles.value.length > 0 || serverEnvironment.shown.value)

const groups = computed<SidebarGroup[]>(() => {
	const sectionGroups = [
		{ key: 'compatibility', sections: compatibilitySections.value },
		{ key: 'content', sections: contentSections.value },
		{ key: 'project', sections: projectSections.value },
		{ key: 'nested', sections: nestedSections.value },
	].filter((group) => group.sections.length > 0)
	const leadsOwnGroup = hasLead.value && compatibilitySections.value.length === 0

	return [...(leadsOwnGroup ? [{ key: 'lead', sections: [] }] : []), ...sectionGroups].map(
		(group, index) => ({ ...group, lead: hasLead.value && index === 0 }),
	)
})

const lockedText = computed(() =>
	props.lockedBy
		? formatMessage(messages.lockedBy, { name: props.lockedBy })
		: (lockedMessages.value?.providedBy ?? ''),
)

function showsShaderNote(section: BrowseFilterSection) {
	return (
		!!lockedMessages.value?.gameVersionShaderMessage &&
		filters.projectType.value === 'shader' &&
		section.type.id === GAME_VERSION_FILTER_ID
	)
}

function includedOptionIds(values: FilterValue[], typeId: string) {
	return new Set(
		values
			.filter((filter) => filter.type === typeId && !filter.negative)
			.map((filter) => filter.option),
	)
}

function differsFromProvided(section: BrowseFilterSection) {
	const selected = includedOptionIds(filters.selected.value, section.type.id)
	const provided = includedOptionIds(filters.provided.value, section.type.id)
	return selected.size !== provided.size || [...provided].some((id) => !selected.has(id))
}

function lockedLabels(type: FilterType) {
	return filters.provided.value
		.filter((filter) => filter.type === type.id && !filter.negative)
		.map((filter) => {
			const option = type.options.find((candidate) => candidate.id === filter.option)
			return option ? optionLabel(option) : filter.option
		})
}

function isExpanded(type: FilterType) {
	return expandedTypes.value.includes(type.id)
}

function toggleExpanded(type: FilterType) {
	expandedTypes.value = isExpanded(type)
		? expandedTypes.value.filter((id) => id !== type.id)
		: [...expandedTypes.value, type.id]
}

function isQuickOption(type: FilterType, option: FilterOption, index: number) {
	return type.display === 'expandable'
		? type.default_values.includes(option.id)
		: index < CHIP_QUICK_COUNT
}

function isPinnedOption(type: FilterType, option: FilterOption, index: number) {
	return (
		isQuickOption(type, option, index) ||
		(!isExpanded(type) && filters.optionState(type, option) !== 'off')
	)
}

function pinnedOptions(type: FilterType) {
	return type.options.filter((option, index) => isPinnedOption(type, option, index))
}

function extraOptions(type: FilterType) {
	return type.options.filter((option, index) => !isPinnedOption(type, option, index))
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

function chipState(type: FilterType, option: FilterOption) {
	const state = filters.optionState(type, option)
	return state === 'locked' ? 'included' : state
}

function selectRadio(section: BrowseFilterSection, option: FilterOption) {
	const included = filters.optionState(section.type, option) === 'included'
	filters.setIncluded(section.type.id, included ? [] : [option.id])
}

function selectServerEnvironment(option: FilterOption) {
	serverEnvironment.selection.value = isServerEnvironmentSelected(option)
		? []
		: [{ type: serverEnvironment.filterType.value.id, option: option.id, negative: false }]
}

function isServerEnvironmentSelected(option: FilterOption) {
	return serverEnvironment.selection.value.some((filter) => filter.option === option.id)
}

function isSectionOpen(section: BrowseFilterSection) {
	return section.type.id === ADVANCED_FILTER_ID ? !filters.advancedCollapsed.value : true
}

function revealOpenedSection(section: BrowseFilterSection, event: TransitionEvent) {
	if (event.propertyName !== 'grid-template-rows' || !isSectionOpen(section)) return
	const sectionElement = event.currentTarget as HTMLElement
	sectionElement.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
}

function setSectionOpen(section: BrowseFilterSection, open: boolean) {
	if (section.type.id === ADVANCED_FILTER_ID) filters.advancedCollapsed.value = !open
}
</script>

<template>
	<div :class="cards ? 'flex flex-col gap-3' : 'flex flex-col pb-2 pt-1'">
		<h2
			v-if="showTitle"
			class="m-0 box-content flex h-7 items-center px-4 pt-2 text-lg font-semibold text-contrast"
		>
			{{ formatMessage(commonMessages.filtersLabel) }}
		</h2>

		<template v-for="(group, groupIndex) in groups" :key="group.key">
			<div v-if="!cards && groupIndex > 0" class="mx-4 my-2 border-0 border-t border-surface-5" />
			<div :class="cards ? CARD_CLASS : 'contents'">
				<template v-if="group.lead">
					<div v-if="toggles.length" class="flex flex-col gap-2 px-4 py-2">
						<label
							v-for="toggle in toggles"
							:key="toggle.id"
							class="flex h-6 cursor-pointer items-center justify-between gap-3 text-base font-semibold text-contrast"
						>
							{{ toggle.label }}
							<Toggle
								v-model="toggle.model.value"
								class="shrink-0"
								@update:model-value="filters.notifyChange()"
							/>
						</label>
					</div>

					<FilterSection
						v-if="serverEnvironment.shown.value"
						:label="serverEnvironment.filterType.value.formatted_name"
					>
						<div role="radiogroup" class="flex flex-wrap gap-1.5">
							<FilterChip
								v-for="option in serverEnvironment.filterType.value.options"
								:key="option.id"
								role="radio"
								:aria-checked="isServerEnvironmentSelected(option)"
								:label="optionLabel(option)"
								:icon="optionIcon(option)"
								:state="isServerEnvironmentSelected(option) ? 'included' : 'off'"
								@toggle="selectServerEnvironment(option)"
							/>
						</div>
					</FilterSection>
				</template>

				<template v-for="section in group.sections" :key="section.type.id">
					<SearchSidebarFilter
						v-if="filterSectionKind(section.type) === 'project'"
						v-model:selected-filters="filters.selected.value"
						v-model:toggled-groups="filters.toggledGroups.value"
						v-model:overridden-provided-filter-types="filters.overriddenTypes.value"
						:provided-filters="filters.provided.value"
						:filter-type="section.type"
						:project-type="filters.projectType.value"
						:dropdown-direction="cards ? 'down' : 'up'"
						:result-count="filters.isServerType.value ? undefined : resultCount"
						:loading="filters.isServerType.value ? undefined : filters.loading.value"
						:refreshing="filters.isServerType.value ? undefined : filters.refreshing.value"
						button-class="flex w-full cursor-pointer flex-col gap-1 border-none bg-transparent px-4 py-2"
						content-class="mb-2"
						inner-panel-class="mx-4"
						:selected-project-class="
							cards
								? 'bg-surface-3 border border-solid border-surface-5'
								: 'bg-transparent border border-solid border-surface-5'
						"
						open-by-default
						overflow-visible
					>
						<template #header>
							<h3 class="m-0 text-base font-semibold text-contrast">
								{{ section.type.formatted_name }}
							</h3>
						</template>
					</SearchSidebarFilter>

					<div v-else-if="filterSectionKind(section.type) === 'nested'" class="relative">
						<Accordion
							:open-by-default="isSectionOpen(section)"
							class="px-4 py-2"
							button-class="group flex w-full cursor-pointer flex-col border-none bg-transparent p-0 text-left"
							content-class="flex flex-col gap-2 pt-2"
							@on-open="setSectionOpen(section, true)"
							@on-close="setSectionOpen(section, false)"
							@transitionend="revealOpenedSection(section, $event)"
						>
							<template #button="{ open }">
								<div class="flex w-full items-center gap-1 text-contrast">
									<h3
										class="m-0 flex min-w-0 flex-1 items-center gap-1.5 text-base font-semibold text-contrast"
									>
										<span class="truncate">{{ section.type.formatted_name }}</span>
										<Transition
											enter-active-class="transition-opacity duration-200"
											leave-active-class="transition-opacity duration-200"
											enter-from-class="opacity-0"
											leave-to-class="opacity-0"
										>
											<TagItem
												v-if="section.selectedCount > 0 && !open"
												class="tabular-nums"
												:style="{
													'--_bg-color': 'var(--color-red-bg)',
													'--_color': 'var(--color-red)',
												}"
											>
												{{ section.selectedCount }}
											</TagItem>
										</Transition>
									</h3>
									<span
										v-if="section.selectedCount > 0"
										aria-hidden="true"
										class="invisible shrink-0 px-1 text-sm font-medium"
									>
										{{ formatMessage(commonMessages.clearButton) }}
									</span>
									<DropdownIcon
										class="ml-auto size-5 shrink-0 text-primary transition-transform duration-300 group-hover:text-contrast"
										:class="{ 'rotate-180': open }"
									/>
								</div>
							</template>
							<AdvancedFiltersPersistenceNote
								v-if="section.type.id === ADVANCED_FILTER_ID"
								class="!mb-0 !px-0"
							/>
							<NestedFilterChips :type="section.type" />
						</Accordion>
						<button
							v-if="section.selectedCount > 0"
							type="button"
							class="absolute right-10 top-2 flex h-6 cursor-pointer items-center rounded border-none bg-transparent px-1 text-sm font-medium text-secondary transition-colors hover:text-contrast"
							@click="filters.clearSection(section.type.id)"
						>
							{{ formatMessage(commonMessages.clearButton) }}
						</button>
					</div>

					<FilterSection
						v-else
						:label="section.type.formatted_name"
						:clearable="!section.overridden && section.selectedCount > 0"
						@clear="filters.clearSection(section.type.id)"
					>
						<template v-if="section.overridden && lockedMessages?.syncButton" #action>
							<IconButton
								v-tooltip="lockedMessages.syncButton"
								:label="lockedMessages.syncButton"
								type="quiet"
								size="xs"
								class="-my-0.5"
								@click="filters.relock(section.type.id)"
							>
								<RefreshCwIcon aria-hidden="true" />
							</IconButton>
						</template>

						<p
							v-if="section.overridden && lockedBy && differsFromProvided(section)"
							class="m-0 mb-2 flex gap-2 text-sm text-secondary opacity-80"
						>
							<TriangleAlertIcon
								class="mt-0.5 size-4 shrink-0 text-brand-orange"
								aria-hidden="true"
							/>
							<span>{{ formatMessage(messages.mayNotRun, { name: lockedBy }) }}</span>
						</p>

						<p v-if="showsShaderNote(section)" class="m-0 mb-2 flex gap-2 text-sm text-secondary">
							<InfoIcon class="mt-0.5 size-4 shrink-0 text-blue" aria-hidden="true" />
							<span>{{ lockedMessages?.gameVersionShaderMessage }}</span>
						</p>

						<LockedValue
							v-if="section.locked"
							:labels="lockedLabels(section.type)"
							:locked-text="lockedText"
							@unlock="filters.unlock(section.type.id)"
						/>

						<SearchableOptions
							v-else-if="filterSectionKind(section.type) === 'select'"
							:type="section.type"
						/>

						<div
							v-else-if="filterSectionKind(section.type) === 'radio'"
							role="radiogroup"
							class="flex flex-wrap gap-1.5"
						>
							<FilterChip
								v-for="option in section.type.options"
								:key="option.id"
								role="radio"
								:aria-checked="chipState(section.type, option) === 'included'"
								:label="optionLabel(option)"
								:icon="optionIcon(option)"
								:state="chipState(section.type, option)"
								@toggle="selectRadio(section, option)"
							/>
						</div>

						<div v-else class="flex flex-col">
							<div class="flex flex-wrap gap-1.5">
								<FilterChip
									v-for="option in pinnedOptions(section.type)"
									:key="option.id"
									:label="optionLabel(option)"
									:icon="isCategoryFilterType(section.type) ? undefined : optionIcon(option)"
									:icon-color="optionIconColor(section.type, option)"
									:state="chipState(section.type, option)"
									:excludable="section.type.supports.includes('exclude')"
									@toggle="filters.toggleOption(section.type, option)"
									@exclude="filters.toggleExcluded(section.type, option)"
								/>
								<button
									v-if="!isExpanded(section.type) && extraOptions(section.type).length > 0"
									type="button"
									:class="TOGGLE_CLASS"
									aria-expanded="false"
									@click="toggleExpanded(section.type)"
								>
									{{
										formatMessage(messages.showMore, { count: extraOptions(section.type).length })
									}}
								</button>
							</div>
							<Collapsible
								:collapsed="!isExpanded(section.type)"
								:duration-ms="200"
								fade
								class="flex flex-wrap gap-1.5 pt-1.5"
							>
								<FilterChip
									v-for="option in extraOptions(section.type)"
									:key="option.id"
									:label="optionLabel(option)"
									:icon="isCategoryFilterType(section.type) ? undefined : optionIcon(option)"
									:icon-color="optionIconColor(section.type, option)"
									:state="chipState(section.type, option)"
									:excludable="section.type.supports.includes('exclude')"
									@toggle="filters.toggleOption(section.type, option)"
									@exclude="filters.toggleExcluded(section.type, option)"
								/>
								<button
									type="button"
									:class="TOGGLE_CLASS"
									aria-expanded="true"
									@click="toggleExpanded(section.type)"
								>
									{{ formatMessage(messages.showFewer) }}
								</button>
							</Collapsible>
						</div>
					</FilterSection>
				</template>
			</div>
		</template>
	</div>
</template>
