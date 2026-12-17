<script setup lang="ts">
import { DropdownIcon, InfoIcon, RefreshCwIcon, TriangleAlertIcon } from '@modrinth/assets'
import { computed, ref } from 'vue'

import Accordion from '#ui/components/base/Accordion.vue'
import IconButton from '#ui/components/base/buttons/IconButton.vue'
import ChipOverflowList from '#ui/components/base/ChipOverflowList.vue'
import TagItem from '#ui/components/base/TagItem.vue'
import Toggle from '#ui/components/base/Toggle.vue'
import SearchSidebarFilter from '#ui/components/search/SearchSidebarFilter.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'
import type { FilterOption, FilterType, FilterValue } from '#ui/utils/search'

import { type BrowseFilterSection, injectBrowseFilters } from '../../providers/browse-filters'
import AdvancedFiltersPersistenceNote from '../AdvancedFiltersPersistenceNote.vue'
import {
	filterOptionIcon,
	filterOptionLabel,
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
const CHIP_MIN_HIDDEN_COUNT = 3
const CARD_CLASS = 'card-surface flex flex-col py-2'
const ADVANCED_FILTER_ID = 'advanced'
const COUNT_BADGE_CLASS = '!px-1.5 !py-0.5 !text-xs font-semibold tabular-nums'
const GAME_VERSION_FILTER_ID = 'game_version'

type SidebarGroup = { key: string; lead: boolean; sections: BrowseFilterSection[] }

const props = withDefaults(
	defineProps<{
		lockedBy?: string | null
		variant?: 'flat' | 'cards'
	}>(),
	{
		lockedBy: null,
		variant: 'flat',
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
	advanced: {
		id: 'browse.filters.advanced',
		defaultMessage: 'Advanced',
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

const mainSections = computed(() =>
	visibleSections.value.filter((section) => !section.type.advanced),
)
const advancedSections = computed(() =>
	visibleSections.value.filter((section) => section.type.advanced),
)

const compatibilitySections = computed(() =>
	mainSections.value.filter((section) => filterPriority(section.type) > 0),
)
const contentSections = computed(() =>
	mainSections.value.filter(
		(section) =>
			filterPriority(section.type) === 0 && filterSectionKind(section.type) !== 'project',
	),
)
const projectSections = computed(() =>
	mainSections.value.filter((section) => filterSectionKind(section.type) === 'project'),
)

const advancedTypeIds = computed(() => new Set(advancedSections.value.map((s) => s.type.id)))
const advancedIncludedCount = computed(
	() =>
		filters.selected.value.filter(
			(filter) => advancedTypeIds.value.has(filter.type) && !filter.negative,
		).length,
)
const advancedExcludedCount = computed(
	() =>
		filters.selected.value.filter(
			(filter) => advancedTypeIds.value.has(filter.type) && filter.negative,
		).length,
)

const cards = computed(() => props.variant === 'cards')

const hasLead = computed(() => toggles.value.length > 0 || serverEnvironment.shown.value)

const groups = computed<SidebarGroup[]>(() => {
	const sectionGroups = [
		{ key: 'compatibility', sections: compatibilitySections.value },
		{ key: 'content', sections: [...contentSections.value, ...projectSections.value] },
		{ key: 'advanced', sections: advancedSections.value },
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
			return option ? filterOptionLabel(option) : filter.option
		})
}

function isExpanded(type: FilterType) {
	return expandedTypes.value.includes(type.id)
}

function setExpanded(type: FilterType, expanded: boolean) {
	expandedTypes.value = expanded
		? [...expandedTypes.value.filter((id) => id !== type.id), type.id]
		: expandedTypes.value.filter((id) => id !== type.id)
}

function isQuickOption(type: FilterType, option: FilterOption, index: number) {
	return type.display === 'expandable'
		? type.default_values.includes(option.id)
		: index < CHIP_QUICK_COUNT
}

function isCollapsible(type: FilterType) {
	return (
		type.options.filter(
			(option, index) =>
				!isQuickOption(type, option, index) && filters.optionState(type, option) === 'off',
		).length >= CHIP_MIN_HIDDEN_COUNT
	)
}

function isPinnedOption(type: FilterType, option: FilterOption, index: number) {
	return (
		!isCollapsible(type) ||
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

function revealOpenedAdvanced(event: TransitionEvent) {
	if (event.propertyName !== 'grid-template-rows' || filters.advancedCollapsed.value) return
	const sectionElement = event.currentTarget as HTMLElement
	sectionElement.scrollIntoView({ block: 'nearest', behavior: 'smooth' })
}
</script>

<template>
	<div :class="cards ? 'flex flex-col gap-3' : 'flex flex-col pb-2 pt-1'">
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
								:label="filterOptionLabel(option)"
								:icon="filterOptionIcon(option)"
								:state="isServerEnvironmentSelected(option) ? 'included' : 'off'"
								@toggle="selectServerEnvironment(option)"
							/>
						</div>
					</FilterSection>
				</template>

				<Accordion
					v-if="group.key === 'advanced'"
					:open-by-default="!filters.advancedCollapsed.value"
					class="px-4 py-2"
					button-class="group flex w-full cursor-pointer flex-col border-none bg-transparent p-0 text-left"
					content-class="flex flex-col gap-3 pt-2"
					@on-open="filters.advancedCollapsed.value = false"
					@on-close="filters.advancedCollapsed.value = true"
					@transitionend="revealOpenedAdvanced"
				>
					<template #button="{ open }">
						<div class="flex w-full items-center gap-1 text-contrast">
							<h3
								class="m-0 flex min-w-0 flex-1 items-center gap-1.5 text-base font-semibold text-contrast"
							>
								<span class="truncate">{{ formatMessage(messages.advanced) }}</span>
								<TransitionGroup
									tag="span"
									class="relative flex items-center gap-1"
									move-class="transition-transform duration-200 ease-out"
									enter-active-class="transition-[opacity,transform] duration-200 ease-out"
									leave-active-class="absolute transition-[opacity,transform] duration-150 ease-in"
									enter-from-class="scale-75 opacity-0"
									leave-to-class="scale-75 opacity-0"
								>
									<TagItem
										v-if="advancedIncludedCount > 0"
										key="included"
										:class="COUNT_BADGE_CLASS"
										class="!border-brand !bg-brand-highlight !text-brand"
									>
										{{ advancedIncludedCount }}
									</TagItem>
									<TagItem
										v-if="advancedExcludedCount > 0"
										key="excluded"
										:class="COUNT_BADGE_CLASS"
										class="!border-brand-red !bg-highlight-red !text-brand-red"
									>
										{{ advancedExcludedCount }}
									</TagItem>
								</TransitionGroup>
							</h3>
							<DropdownIcon
								class="ml-auto size-5 shrink-0 text-primary transition-transform duration-300 group-hover:text-contrast"
								:class="{ 'rotate-180': open }"
							/>
						</div>
					</template>
					<div v-for="section in group.sections" :key="section.type.id" class="flex flex-col gap-2">
						<h4 class="m-0 text-sm font-semibold text-secondary">
							{{ section.type.formatted_name }}
						</h4>
						<AdvancedFiltersPersistenceNote
							v-if="section.type.id === ADVANCED_FILTER_ID"
							class="!mb-0 !px-0"
						/>
						<NestedFilterChips :type="section.type" />
					</div>
				</Accordion>

				<template v-else>
					<template v-for="section in group.sections" :key="section.type.id">
						<SearchSidebarFilter
							v-if="filterSectionKind(section.type) === 'project'"
							v-model:selected-filters="filters.selected.value"
							v-model:toggled-groups="filters.toggledGroups.value"
							v-model:overridden-provided-filter-types="filters.overriddenTypes.value"
							:provided-filters="filters.provided.value"
							:filter-type="section.type"
							:project-type="filters.projectType.value"
							:dropdown-direction="cards ? undefined : 'up'"
							:result-count="filters.isServerType.value ? undefined : resultCount"
							:loading="filters.isServerType.value ? undefined : filters.loading.value"
							:refreshing="filters.isServerType.value ? undefined : filters.refreshing.value"
							button-class="flex w-full cursor-pointer flex-col gap-1 border-none bg-transparent px-4 py-2"
							content-class="mb-2"
							inner-panel-class="mx-4"
							:selected-project-class="
								cards
									? 'bg-surface-3 border border-surface-5'
									: 'bg-transparent border border-surface-5'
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

							<NestedFilterChips
								v-else-if="filterSectionKind(section.type) === 'nested'"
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
									:label="filterOptionLabel(option)"
									:icon="filterOptionIcon(option)"
									:state="chipState(section.type, option)"
									@toggle="selectRadio(section, option)"
								/>
							</div>

							<ChipOverflowList
								v-else
								:expanded="isExpanded(section.type)"
								:hidden-count="extraOptions(section.type).length"
								:more-label="
									formatMessage(commonMessages.showMoreCountButton, {
										count: extraOptions(section.type).length,
									})
								"
								:less-label="formatMessage(commonMessages.showLessButton)"
								@update:expanded="setExpanded(section.type, $event)"
							>
								<FilterChip
									v-for="option in pinnedOptions(section.type)"
									:key="option.id"
									:label="filterOptionLabel(option)"
									:icon="isCategoryFilterType(section.type) ? undefined : filterOptionIcon(option)"
									:icon-color="optionIconColor(section.type, option)"
									:state="chipState(section.type, option)"
									:excludable="section.type.supports.includes('exclude')"
									@toggle="filters.toggleOption(section.type, option)"
									@exclude="filters.toggleExcluded(section.type, option)"
								/>
								<template #extra>
									<FilterChip
										v-for="option in extraOptions(section.type)"
										:key="option.id"
										:label="filterOptionLabel(option)"
										:icon="
											isCategoryFilterType(section.type) ? undefined : filterOptionIcon(option)
										"
										:icon-color="optionIconColor(section.type, option)"
										:state="chipState(section.type, option)"
										:excludable="section.type.supports.includes('exclude')"
										@toggle="filters.toggleOption(section.type, option)"
										@exclude="filters.toggleExcluded(section.type, option)"
									/>
								</template>
							</ChipOverflowList>
						</FilterSection>
					</template>
				</template>
			</div>
		</template>
	</div>
</template>
