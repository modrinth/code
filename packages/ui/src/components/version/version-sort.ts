import type { Ref } from 'vue'
import { computed, ref } from 'vue'

import type { SortField, SortMode } from '#ui/components/base/SortMenu.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

export type VersionSortField = 'version' | 'published' | 'downloads'

export type SortableVersion = {
	version_number: string
	date_published: string
	downloads: number
}

const messages = defineMessages({
	sortPublished: {
		id: 'project.versions.sort.published',
		defaultMessage: 'Date published',
	},
	sortDownloads: {
		id: 'project.versions.sort.downloads',
		defaultMessage: 'Downloads',
	},
})

export const defaultVersionSortMode: SortMode<VersionSortField> = {
	field: 'published',
	direction: 'desc',
}

const versionSortComparators: Record<
	VersionSortField,
	(a: SortableVersion, b: SortableVersion) => number
> = {
	version: (a, b) =>
		a.version_number.localeCompare(b.version_number, undefined, {
			numeric: true,
			sensitivity: 'base',
		}),
	published: (a, b) => Date.parse(a.date_published) - Date.parse(b.date_published),
	downloads: (a, b) => a.downloads - b.downloads,
}

export function sortVersions<T extends SortableVersion>(
	versions: T[],
	mode: SortMode<VersionSortField>,
): T[] {
	const compare = versionSortComparators[mode.field]
	const sign = mode.direction === 'asc' ? 1 : -1
	return [...versions].sort((a, b) => sign * compare(a, b))
}

export function useVersionSort<T extends SortableVersion>(
	versions: Ref<T[]>,
	initial?: { field: unknown; direction: unknown },
) {
	const { formatMessage } = useVIntl()

	const sortFields = computed<SortField<VersionSortField>[]>(() => [
		{ value: 'published', label: formatMessage(messages.sortPublished), kind: 'date' },
		{ value: 'downloads', label: formatMessage(messages.sortDownloads), kind: 'numeric' },
		{
			value: 'version',
			label: formatMessage(commonMessages.versionNumberLabel),
			kind: 'alphabetical',
		},
	])

	function parseSortMode(field: unknown, direction: unknown): SortMode<VersionSortField> {
		const match = sortFields.value.find((candidate) => candidate.value === field)
		if (!match) return defaultVersionSortMode
		const fallbackDirection = match.kind === 'alphabetical' ? 'asc' : 'desc'
		return {
			field: match.value,
			direction: direction === 'asc' || direction === 'desc' ? direction : fallbackDirection,
		}
	}

	const sortMode = ref<SortMode<VersionSortField>>(
		initial ? parseSortMode(initial.field, initial.direction) : defaultVersionSortMode,
	)

	const sortedVersions = computed(() => sortVersions(versions.value, sortMode.value))

	const sortQuery = computed(() => {
		const isDefault =
			sortMode.value.field === defaultVersionSortMode.field &&
			sortMode.value.direction === defaultVersionSortMode.direction
		return {
			sort: isDefault ? undefined : sortMode.value.field,
			dir: isDefault ? undefined : sortMode.value.direction,
		}
	})

	return { sortFields, sortMode, sortedVersions, sortQuery }
}
