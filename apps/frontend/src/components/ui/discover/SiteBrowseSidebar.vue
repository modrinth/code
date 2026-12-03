<script setup lang="ts">
import { InfoIcon, XIcon } from '@modrinth/assets'
import {
	AdvancedFiltersPersistenceNote,
	commonMessages,
	IconButton,
	injectBrowseFilters,
	SearchSidebarFilter,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

const COLLAPSED_SERVER_FILTERS = [
	'server_category_minecraft_server_meta',
	'server_category_minecraft_server_community',
	'server_game_version',
	'server_status',
]
const FILTER_BUTTON_CLASS =
	'button-animation flex flex-col gap-1 px-4 py-3 w-full bg-transparent cursor-pointer border-none'

const menuOpen = defineModel<boolean>('menuOpen', { default: false })

const filters = injectBrowseFilters()
const {
	projectType,
	isServerType,
	sections,
	provided,
	toggles,
	serverEnvironment,
	lockedMessages,
	advancedCollapsed,
	resultCount,
	loading,
	refreshing,
	notifyChange,
} = filters
const { formatMessage } = useVIntl()

const environmentToggledGroups = ref<string[]>([])
const environmentShown = serverEnvironment.shown
const environmentFilterType = serverEnvironment.filterType

const filterClass = computed(() =>
	menuOpen.value
		? 'border-0 border-b-[1px] border-solid border-divider last:border-b-0'
		: 'card-shadow rounded-2xl bg-surface-3 border border-solid border-surface-4',
)

function isShaderGameVersionNote(filterId: string) {
	return (
		!!lockedMessages.value?.gameVersionShaderMessage &&
		projectType.value === 'shader' &&
		filterId === 'game_version'
	)
}

function openByDefault(filterId: string) {
	if (filterId === 'advanced') return !advancedCollapsed.value
	if (provided.value.some((filter) => filter.type === filterId)) return true
	if (filterId === 'compatible_dependency_project_ids') return true
	if (isServerType.value) return !COLLAPSED_SERVER_FILTERS.includes(filterId)
	return !isShaderGameVersionNote(filterId)
}

function setAdvancedCollapsed(filterId: string, collapsed: boolean) {
	if (filterId === 'advanced') advancedCollapsed.value = collapsed
}

function closeFiltersMenu(event: MouseEvent) {
	menuOpen.value = false
	const ownerWindow = (event.currentTarget as Element | null)?.ownerDocument.defaultView
	ownerWindow?.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior })
}
</script>

<template>
	<slot name="prepend" />

	<div v-if="menuOpen" class="fixed inset-0 z-40 bg-surface-1" />

	<div
		class="flex flex-col gap-3"
		:class="{
			'fixed inset-0 z-50 m-4 mb-0 overflow-auto rounded-t-3xl bg-surface-3': menuOpen,
		}"
	>
		<div
			v-if="menuOpen"
			class="sticky top-0 z-10 mx-1 flex items-center justify-between gap-3 border-0 border-b-[1px] border-solid border-divider bg-surface-3 px-6 py-4"
		>
			<h3 class="m-0 text-lg text-contrast">{{ formatMessage(commonMessages.filtersLabel) }}</h3>
			<IconButton :label="formatMessage(commonMessages.closeButton)" @click="closeFiltersMenu">
				<XIcon aria-hidden="true" />
			</IconButton>
		</div>

		<div
			v-if="toggles.length"
			class="card-shadow flex flex-col gap-3 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
		>
			<label
				v-for="toggle in toggles"
				:key="toggle.id"
				class="flex cursor-pointer items-center justify-between gap-3 font-medium text-contrast"
			>
				{{ toggle.label }}
				<Toggle
					v-model="toggle.model.value"
					small
					class="shrink-0"
					@update:model-value="notifyChange()"
				/>
			</label>
		</div>

		<SearchSidebarFilter
			v-if="environmentShown"
			v-model:selected-filters="filters.serverEnvironment.selection.value"
			v-model:toggled-groups="environmentToggledGroups"
			:provided-filters="[]"
			:filter-type="environmentFilterType"
			:project-type="projectType"
			:class="filterClass"
			:button-class="FILTER_BUTTON_CLASS"
			content-class="mb-4 mx-3"
			inner-panel-class="p-1"
			selected-project-class="bg-surface-2"
			:open-by-default="true"
		>
			<template #header>
				<h3 class="m-0 text-lg font-semibold">{{ environmentFilterType.formatted_name }}</h3>
			</template>
		</SearchSidebarFilter>

		<SearchSidebarFilter
			v-for="section in sections"
			:key="`filter-${section.type.id}`"
			v-model:selected-filters="filters.selected.value"
			v-model:toggled-groups="filters.toggledGroups.value"
			v-model:overridden-provided-filter-types="filters.overriddenTypes.value"
			:provided-filters="provided"
			:filter-type="section.type"
			:project-type="projectType"
			:result-count="isServerType ? undefined : resultCount"
			:loading="isServerType ? undefined : loading"
			:refreshing="isServerType ? undefined : refreshing"
			:class="filterClass"
			:button-class="FILTER_BUTTON_CLASS"
			content-class="mb-4 mx-3"
			inner-panel-class="p-1"
			selected-project-class="bg-surface-2"
			:open-by-default="openByDefault(section.type.id)"
			@on-open="setAdvancedCollapsed(section.type.id, false)"
			@on-close="setAdvancedCollapsed(section.type.id, true)"
		>
			<template #header>
				<h3 :class="isServerType ? 'm-0 text-base font-semibold' : 'm-0 text-lg font-semibold'">
					{{ section.type.formatted_name }}
				</h3>
			</template>
			<template v-if="section.type.id === 'advanced'" #prefix>
				<AdvancedFiltersPersistenceNote />
			</template>
			<template v-else-if="isShaderGameVersionNote(section.type.id)" #prefix>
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
