import type { ComputedRef, Ref, WritableComputedRef } from 'vue'

import { createContext } from '#ui/providers/create-context'
import type { ExclusionScope, FilterOption, FilterType, FilterValue } from '#ui/utils/search'

import type { BrowseLockedFilterMessages, BrowseToggle } from '../types'

export type BrowseFilterOptionState = 'off' | 'included' | 'excluded' | 'locked'

export interface BrowseFilterSection {
	type: FilterType
	locked: boolean
	overridden: boolean
	selectedCount: number
}

export interface BrowseServerEnvironmentFilter {
	shown: ComputedRef<boolean>
	filterType: ComputedRef<FilterType>
	selection: WritableComputedRef<FilterValue[]>
}

export interface BrowseFilterManager {
	projectType: Readonly<Ref<string>>
	isServerType: ComputedRef<boolean>
	sections: ComputedRef<BrowseFilterSection[]>
	selected: WritableComputedRef<FilterValue[]>
	exclusionScope: WritableComputedRef<ExclusionScope>
	showExclusionScope: ComputedRef<boolean>
	toggledGroups: WritableComputedRef<string[]>
	overriddenTypes: Ref<string[]>
	provided: ComputedRef<FilterValue[]>
	toggles: ComputedRef<BrowseToggle[]>
	serverEnvironment: BrowseServerEnvironmentFilter
	lockedMessages: ComputedRef<BrowseLockedFilterMessages | undefined>
	advancedCollapsed: WritableComputedRef<boolean>
	activeCount: ComputedRef<number>
	resultCount: ComputedRef<number>
	loading: ComputedRef<boolean>
	refreshing: ComputedRef<boolean>
	optionState: (type: FilterType, option: FilterOption) => BrowseFilterOptionState
	toggleOption: (type: FilterType, option: FilterOption) => void
	toggleExcluded: (type: FilterType, option: FilterOption) => void
	setIncluded: (typeId: string, optionIds: string[]) => void
	clearSection: (typeId: string) => void
	clearAll: () => void
	unlock: (typeId: string) => void
	relock: (typeId: string) => void
	notifyChange: () => void
}

export const [injectBrowseFilters, provideBrowseFilters] = createContext<BrowseFilterManager>(
	'BrowsePageLayout',
	'browseFilters',
)
