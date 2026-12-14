import {
	ENVIRONMENT_FILTER_VALUES,
	type EnvironmentFilterValue,
	getEnvironmentFilterValue,
} from '#ui/components/project/settings/environment/environments'
import { defineMessages, type VIntlFormatters } from '#ui/composables/i18n'

import type { ContentItem } from '../types'

export type ContentDerivedGroupBy = 'environment'

export interface ContentDerivedSection {
	id: string
	name: string
	items: ContentItem[]
}

export const environmentMessages = defineMessages({
	client: {
		id: 'project.settings.environment.client_only.title',
		defaultMessage: 'Client-side only',
	},
	server: {
		id: 'project.settings.environment.server_only.title',
		defaultMessage: 'Server-side only',
	},
	client_and_server: {
		id: 'project.settings.environment.client_and_server.title',
		defaultMessage: 'Client and server',
	},
	singleplayer: {
		id: 'project.settings.environment.singleplayer.title',
		defaultMessage: 'Singleplayer only',
	},
})

const messages = defineMessages({
	unknownEnvironment: {
		id: 'content.groups.derived.unknown-environment',
		defaultMessage: 'Unknown environment',
	},
})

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
			name: formatMessage(key ? environmentMessages[key] : messages.unknownEnvironment),
			items: itemsByKey.get(key) ?? [],
		}))
}

export function contentDerivedSectionId(groupBy: ContentDerivedGroupBy, item: ContentItem) {
	return sectionId(groupBy, environmentOf(item))
}
