<script setup lang="ts">
import { InfoIcon } from '@modrinth/assets'
import { computed, ref } from 'vue'

import Toggle from '#ui/components/base/Toggle.vue'
import SearchSidebarFilter from '#ui/components/search/SearchSidebarFilter.vue'
import { LOADER_FILTER_TYPES } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'
import AdvancedFiltersPersistenceNote from '../AdvancedFiltersPersistenceNote.vue'
import ExclusionScopeControl from './ExclusionScopeControl.vue'

const props = withDefaults(
	defineProps<{
		layout?: 'app' | 'cards' | 'flat'
	}>(),
	{
		layout: 'cards',
	},
)

const filters = injectBrowseFilters()
const { toggles, serverEnvironment, lockedMessages } = filters

const isApp = computed(() => props.layout === 'app')
const serverEnvironmentToggledGroups = ref<string[]>([])

const visibleFilters = computed(() => {
	const filterTypes = filters.sections.value.map((section) => section.type)
	if (!isApp.value || filters.isServerType.value) return filterTypes

	const priority = (id: string) =>
		id === 'game_version' ? 2 : LOADER_FILTER_TYPES.some((type) => type === id) ? 1 : 0
	return [...filterTypes].sort((a, b) => priority(b.id) - priority(a.id))
})

const filterClass = computed(() => {
	if (isApp.value) {
		return 'border-0 border-b [&:first-child>button]:pt-4 last:border-b-0 border-[--brand-gradient-border]'
	}
	if (props.layout === 'flat') {
		return 'border-0 border-b border-divider last:border-b-0'
	}
	return 'card-surface'
})

const buttonClass = computed(() => {
	if (isApp.value) {
		return 'button-animation flex flex-col gap-1 px-3 py-3 w-full bg-transparent cursor-pointer border-none hover:bg-button-bg'
	}
	return 'button-animation flex flex-col gap-1 px-4 py-3 w-full bg-transparent cursor-pointer border-none'
})

const contentClass = computed(() => (isApp.value ? 'mt-2 mb-3' : 'mb-4 mx-3'))
const innerPanelClass = computed(() => (isApp.value ? 'ml-2 mr-3' : 'p-1'))
const selectedProjectClass = computed(() =>
	isApp.value ? 'bg-surface-4 border border-surface-5' : 'bg-surface-2',
)

const headerClass = computed(() => {
	if (isApp.value) return 'm-0 text-base leading-none'
	return filters.isServerType.value
		? 'm-0 text-base font-semibold leading-none'
		: 'm-0 text-lg font-semibold leading-none'
})

function showsShaderNote(filterId: string) {
	return (
		!!lockedMessages.value?.gameVersionShaderMessage &&
		filters.projectType.value === 'shader' &&
		filterId === 'game_version'
	)
}

function getFilterOpenByDefault(filterId: string): boolean {
	if (filterId === 'advanced') {
		return !filters.advancedCollapsed.value
	}
	if (filters.provided.value.some((filter) => filter.type === filterId)) {
		return true
	}
	if (filterId === 'compatible_dependency_project_ids') {
		return true
	}
	if (filters.isServerType.value) {
		return ![
			'server_category_minecraft_server_meta',
			'server_category_minecraft_server_community',
			'server_game_version',
			'server_status',
		].includes(filterId)
	}
	if (isApp.value) {
		return filterId.startsWith('category') || filterId === 'environment' || filterId === 'license'
	}
	return !showsShaderNote(filterId)
}

function setAdvancedCollapsed(filterId: string, collapsed: boolean) {
	if (filterId === 'advanced') {
		filters.advancedCollapsed.value = collapsed
	}
}
</script>

<template>
	<div class="flex flex-col" :class="{ 'gap-3': !isApp }">
		<div
			v-if="toggles.length"
			:class="
				isApp
					? 'flex flex-col gap-3 border-0 border-b p-4 last:border-b-0 border-[--brand-gradient-border]'
					: layout === 'flat'
						? 'flex flex-col gap-3 border-0 border-b border-divider p-4 last:border-b-0'
						: 'card-surface flex flex-col gap-3 bg-bg-raised p-4'
			"
		>
			<label
				v-for="toggle in toggles"
				:key="toggle.id"
				class="flex cursor-pointer items-center justify-between gap-3 text-contrast font-medium"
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

		<div v-if="filters.showExclusionScope.value" :class="filterClass">
			<ExclusionScopeControl />
		</div>

		<SearchSidebarFilter
			v-if="serverEnvironment.shown.value"
			v-model:selected-filters="serverEnvironment.selection.value"
			v-model:toggled-groups="serverEnvironmentToggledGroups"
			:provided-filters="[]"
			:filter-type="serverEnvironment.filterType.value"
			:project-type="filters.projectType.value"
			:class="filterClass"
			:button-class="buttonClass"
			:content-class="contentClass"
			:inner-panel-class="innerPanelClass"
			:selected-project-class="selectedProjectClass"
			:open-by-default="true"
		>
			<template #header>
				<h3
					:class="isApp ? 'm-0 text-base leading-none' : 'm-0 text-lg font-semibold leading-none'"
				>
					{{ serverEnvironment.filterType.value.formatted_name }}
				</h3>
			</template>
		</SearchSidebarFilter>

		<SearchSidebarFilter
			v-for="filter in visibleFilters"
			:key="`filter-${filter.id}`"
			v-model:selected-filters="filters.selected.value"
			v-model:toggled-groups="filters.toggledGroups.value"
			v-model:overridden-provided-filter-types="filters.overriddenTypes.value"
			:provided-filters="filters.provided.value"
			:filter-type="filter"
			:project-type="filters.projectType.value"
			:dropdown-direction="isApp ? 'up' : undefined"
			:result-count="filters.isServerType.value ? undefined : filters.resultCount.value"
			:loading="filters.isServerType.value ? undefined : filters.loading.value"
			:refreshing="filters.isServerType.value ? undefined : filters.refreshing.value"
			:class="filterClass"
			:button-class="buttonClass"
			:content-class="contentClass"
			:inner-panel-class="innerPanelClass"
			:selected-project-class="selectedProjectClass"
			:open-by-default="getFilterOpenByDefault(filter.id)"
			@on-open="setAdvancedCollapsed(filter.id, false)"
			@on-close="setAdvancedCollapsed(filter.id, true)"
		>
			<template #header>
				<h3 :class="headerClass">
					{{ filter.formatted_name }}
				</h3>
			</template>
			<template v-if="filter.id === 'advanced'" #prefix>
				<AdvancedFiltersPersistenceNote />
			</template>
			<template v-else-if="showsShaderNote(filter.id)" #prefix>
				<div class="mb-4 grid grid-cols-[auto_1fr] gap-2 px-3 text-sm font-medium text-blue">
					<InfoIcon class="mt-1 size-4" />
					<span>{{ lockedMessages?.gameVersionShaderMessage }}</span>
				</div>
			</template>
			<template v-if="lockedMessages?.gameVersion" #locked-game_version>
				{{ lockedMessages.gameVersion }}
			</template>
			<template v-if="lockedMessages?.modLoader" #locked-mod_loader>
				{{ lockedMessages.modLoader }}
			</template>
			<template v-if="lockedMessages?.modLoader" #locked-shader_loader>
				{{ lockedMessages.modLoader }}
			</template>
			<template v-if="lockedMessages?.environment" #locked-environment>
				{{ lockedMessages.environment }}
			</template>
			<template v-if="lockedMessages?.syncButton" #sync-button>
				{{ lockedMessages.syncButton }}
			</template>
		</SearchSidebarFilter>
	</div>
</template>
