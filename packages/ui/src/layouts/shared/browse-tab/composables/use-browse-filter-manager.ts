import { computed, toValue } from 'vue'

import {
	type FilterOption,
	type FilterType,
	type FilterValue,
	findParentFilterOption,
} from '#ui/utils/search'

import type {
	BrowseFilterManager,
	BrowseFilterOptionState,
	BrowseFilterSection,
} from '../providers/browse-filters'
import type { BrowseManagerContext } from '../providers/browse-manager'
import { useServerEnvironmentFilter } from './use-server-environment-filter'

const ADVANCED_FILTER_ID = 'advanced'

type FilterState = 'include' | 'exclude' | 'ignore'

export function useBrowseFilterManager(ctx: BrowseManagerContext): BrowseFilterManager {
	const { view } = ctx
	const environment = useServerEnvironmentFilter(ctx)

	const provided = computed(() =>
		view.isServerType.value ? [] : (ctx.providedFilters?.value ?? []),
	)

	function hasProvided(typeId: string) {
		return provided.value.some((filter) => filter.type === typeId)
	}

	function isLocked(typeId: string) {
		return hasProvided(typeId) && !view.overriddenProvidedFilterTypes.value.includes(typeId)
	}

	const visibleTypes = computed(() => {
		const hidden = ctx.hiddenFilterTypes?.value ?? []
		if (view.isServerType.value) {
			return view.filterTypes.value.filter(
				(filter) => filter.options.length > 0 && !hidden.includes(filter.id),
			)
		}
		return view.filterTypes.value.filter(
			(filter) => filter.display !== 'none' && !hidden.includes(filter.id),
		)
	})

	const sections = computed<BrowseFilterSection[]>(() =>
		visibleTypes.value.map((type) => {
			const locked = isLocked(type.id)
			return {
				type,
				locked,
				overridden: hasProvided(type.id) && !locked,
				selectedCount: locked
					? 0
					: view.filters.value.filter((filter) => filter.type === type.id).length,
			}
		}),
	)

	const activeCount = computed(() =>
		sections.value
			.filter((section) => section.type.id !== ADVANCED_FILTER_ID)
			.reduce((total, section) => total + section.selectedCount, 0),
	)

	function optionState(type: FilterType, option: FilterOption): BrowseFilterOptionState {
		if (isLocked(type.id)) {
			const lockedOption = provided.value.some(
				(filter) => filter.type === type.id && filter.option === option.id && !filter.negative,
			)
			return lockedOption ? 'locked' : 'off'
		}
		const value = view.filters.value.find(
			(filter) => filter.type === type.id && filter.option === option.id,
		)
		if (!value) return 'off'
		return value.negative ? 'excluded' : 'included'
	}

	function setState(type: FilterType, option: FilterOption, state: FilterState) {
		let next = view.filters.value.filter(
			(filter) => !(filter.type === type.id && filter.option === option.id),
		)

		if (state !== 'ignore') {
			const subOptionIds = new Set(option.sub_options?.map((subOption) => subOption.id) ?? [])
			const parent = findParentFilterOption(type.options, option.id)
			next = next.filter(
				(filter) =>
					filter.type !== type.id ||
					(!subOptionIds.has(filter.option) && filter.option !== parent?.id),
			)
			next.push({ type: type.id, option: option.id, negative: state === 'exclude' })
		}

		view.filters.value = next
	}

	function toggleOption(type: FilterType, option: FilterOption) {
		const state = optionState(type, option)
		if (state === 'locked') return
		setState(type, option, state === 'off' ? 'include' : 'ignore')
	}

	function toggleExcluded(type: FilterType, option: FilterOption) {
		const state = optionState(type, option)
		if (state === 'locked' || !type.supports.includes('exclude')) return
		setState(type, option, state === 'excluded' ? 'ignore' : 'exclude')
	}

	function setIncluded(typeId: string, optionIds: string[]) {
		view.filters.value = [
			...view.filters.value.filter((filter) => filter.type !== typeId),
			...optionIds.map<FilterValue>((option) => ({ type: typeId, option, negative: false })),
		]
	}

	function clearSection(typeId: string) {
		view.filters.value = view.filters.value.filter((filter) => filter.type !== typeId)
	}

	function clearAll() {
		const visibleIds = new Set(visibleTypes.value.map((type) => type.id))
		view.filters.value = view.filters.value.filter(
			(filter) => filter.type === ADVANCED_FILTER_ID || !visibleIds.has(filter.type),
		)
		view.overriddenProvidedFilterTypes.value = []
	}

	function unlock(typeId: string) {
		if (!isLocked(typeId)) return
		view.filters.value = [
			...view.filters.value.filter((filter) => filter.type !== typeId),
			...provided.value.filter((filter) => filter.type === typeId),
		]
		view.overriddenProvidedFilterTypes.value = [...view.overriddenProvidedFilterTypes.value, typeId]
	}

	function relock(typeId: string) {
		view.overriddenProvidedFilterTypes.value = view.overriddenProvidedFilterTypes.value.filter(
			(id) => id !== typeId,
		)
		clearSection(typeId)
	}

	return {
		projectType: ctx.projectType,
		isServerType: view.isServerType,
		sections,
		selected: view.filters,
		exclusionScope: computed({
			get: () => view.exclusionScope.value,
			set: (scope) => {
				view.exclusionScope.value = scope
			},
		}),
		showExclusionScope: computed(
			() =>
				!view.isServerType.value &&
				(view.exclusionScope.value === 'project' ||
					view.filters.value.some((filter) => filter.negative)),
		),
		toggledGroups: view.toggledGroups,
		overriddenTypes: view.overriddenProvidedFilterTypes,
		provided,
		toggles: computed(() => ctx.toggles?.value ?? []),
		serverEnvironment: {
			shown: computed(() => !!ctx.serverEnvironment?.shown.value && !view.isServerType.value),
			filterType: environment.filterType,
			selection: environment.selection,
		},
		lockedMessages: computed(() => toValue(ctx.lockedFilterMessages)),
		advancedCollapsed: computed({
			get: () => ctx.preferences?.advancedFiltersCollapsed.value ?? true,
			set: (collapsed) => {
				if (ctx.preferences) ctx.preferences.advancedFiltersCollapsed.value = collapsed
			},
		}),
		activeCount,
		resultCount: view.totalHits,
		loading: view.loading,
		refreshing: view.refreshing,
		optionState,
		toggleOption,
		toggleExcluded,
		setIncluded,
		clearSection,
		clearAll,
		unlock,
		relock,
		notifyChange: view.onFilterChange,
	}
}
