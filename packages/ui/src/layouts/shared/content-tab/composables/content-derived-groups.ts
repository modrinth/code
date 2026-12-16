import {
	ENVIRONMENT_FILTER_VALUES,
	environmentFilterMessages,
	type EnvironmentFilterValue,
	ENVIRONMENTS_COPY,
	getEnvironmentFilterValue,
} from '#ui/components/project/settings/environment/environments'
import type { VIntlFormatters } from '#ui/composables/i18n'

import type { ContentItem } from '../types'

export type ContentDerivedGroupBy = 'environment'

export interface ContentDerivedSection {
	id: string
	name: string
	items: ContentItem[]
}

export interface DerivedGroupFormatters {
	formatMessage: VIntlFormatters['formatMessage']
}

function environmentOf(item: ContentItem): EnvironmentFilterValue | null {
	return getEnvironmentFilterValue(item.environment) ?? null
}

function sectionId(groupBy: ContentDerivedGroupBy, key: string | null) {
	return `${groupBy}:${key ?? 'unknown'}`
}

export function hasEnvironmentData(items: ContentItem[]) {
	return items.some((item) => environmentOf(item) !== null)
}

export function buildDerivedSections(
	groupBy: ContentDerivedGroupBy,
	items: ContentItem[],
	{ formatMessage }: DerivedGroupFormatters,
): ContentDerivedSection[] {
	const itemsByKey = new Map<EnvironmentFilterValue | null, ContentItem[]>()
	for (const item of items) {
		const key = environmentOf(item)
		const sectionItems = itemsByKey.get(key) ?? []
		sectionItems.push(item)
		itemsByKey.set(key, sectionItems)
	}

	return [...ENVIRONMENT_FILTER_VALUES, null]
		.filter((key) => itemsByKey.has(key))
		.map((key) => ({
			id: sectionId(groupBy, key),
			name: formatMessage(key ? environmentFilterMessages[key] : ENVIRONMENTS_COPY.unknown.title),
			items: itemsByKey.get(key) ?? [],
		}))
}

export function contentDerivedSectionId(groupBy: ContentDerivedGroupBy, item: ContentItem) {
	return sectionId(groupBy, environmentOf(item))
}
