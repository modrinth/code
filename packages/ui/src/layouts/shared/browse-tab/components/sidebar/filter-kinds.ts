import type { Component } from 'vue'

import { type FilterOption, type FilterType, LOADER_FILTER_TYPES } from '#ui/utils/search'

export type FilterSectionKind = 'select' | 'chips' | 'radio' | 'nested' | 'project'

const VERSION_FILTER_TYPES = ['game_version', 'server_game_version']

export function filterSectionKind(type: FilterType): FilterSectionKind {
	if (type.display === 'depends-on-project') return 'project'
	if (type.options.some((option) => option.sub_options?.length)) return 'nested'
	if (type.display === 'radio') return 'radio'
	if (type.display === 'scrollable' && type.searchable) return 'select'
	return 'chips'
}

export function isVersionFilterType(type: FilterType) {
	return VERSION_FILTER_TYPES.includes(type.id)
}

export function isCategoryFilterType(type: FilterType) {
	return type.id.startsWith('category_') || type.id.startsWith('server_category_')
}

export function isLoaderFilterType(type: FilterType) {
	return LOADER_FILTER_TYPES.some((id) => id === type.id)
}

function isEnvironmentFilterType(type: FilterType) {
	return type.options.length > 0 && type.options.every((option) => option.method === 'environment')
}

export function filterPriority(type: FilterType) {
	if (isVersionFilterType(type)) return 3
	if (isLoaderFilterType(type)) return 2
	return isEnvironmentFilterType(type) ? 1 : 0
}

export function filterOptionLabel(option: FilterOption) {
	return option.formatted_name ?? option.id
}

export function filterOptionIcon(option: FilterOption): Component | undefined {
	return option.icon && typeof option.icon !== 'string' ? option.icon : undefined
}
