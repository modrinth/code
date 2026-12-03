import { type FilterType, LOADER_FILTER_TYPES } from '@modrinth/ui'

export type FilterSectionKind = 'select' | 'chips' | 'rows' | 'radio' | 'accordion'

const VERSION_FILTER_TYPES = ['game_version', 'server_game_version']

export function filterSectionKind(type: FilterType): FilterSectionKind {
	if (
		type.display === 'depends-on-project' ||
		type.options.some((option) => option.sub_options?.length)
	) {
		return 'accordion'
	}
	if (type.display === 'radio') return 'radio'
	if (type.display === 'scrollable' && type.searchable) return 'select'
	if (type.options.every((option) => option.method === 'environment')) return 'rows'
	return 'chips'
}

export function isLoaderFilterType(type: FilterType) {
	return LOADER_FILTER_TYPES.some((id) => id === type.id)
}

export function filterPriority(type: FilterType) {
	if (VERSION_FILTER_TYPES.includes(type.id)) return 2
	return isLoaderFilterType(type) ? 1 : 0
}
