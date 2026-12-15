import { DownloadIcon, HistoryIcon } from '@modrinth/assets'
import type { Ref } from 'vue'
import { computed, watch } from 'vue'

import type {
	DropdownFilterBarCategory,
	DropdownFilterBarOption,
	DropdownFilterBarQuickFilter,
} from '#ui/components/base/DropdownFilterBar.vue'
import {
	type EnvironmentFilterValue,
	getEnvironmentFilterValue,
} from '#ui/components/project/settings/environment/environments'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { formatCategory, loaderMessages } from '#ui/utils/tag-messages'

import type { ContentItem } from '../types'
import { environmentMessages } from './content-derived-groups'
import { getContentWarningType } from './content-filtering'

export type ContentMetadataFilterValue = Record<string, string[]>

interface MetadataFilterDefinition {
	key: string
	label: string
	searchable?: boolean
	direct?: boolean
	submenuClass?: string
	previewDropdownWidth?: string
	options?: DropdownFilterBarOption[]
	values: (item: ContentItem) => DropdownFilterBarOption[]
}

interface ContentMetadataFilterConfig {
	showSharedContent?: Ref<boolean> | Readonly<Ref<boolean>>
	showEnvironmentWarnings?: boolean
	showEnabledFor?: boolean
	showUpdates?: boolean
}

const openSourceLicenseIds = new Set([
	'0BSD',
	'AFL-3.0',
	'AGPL-3.0',
	'Apache-2.0',
	'Artistic-2.0',
	'BSD-2-Clause',
	'BSD-3-Clause',
	'BSL-1.0',
	'CDDL-1.0',
	'ECL-2.0',
	'EPL-1.0',
	'EPL-2.0',
	'EUPL-1.1',
	'EUPL-1.2',
	'GPL-2.0',
	'GPL-3.0',
	'ISC',
	'LGPL-2.1',
	'LGPL-3.0',
	'MIT',
	'MPL-2.0',
	'NCSA',
	'OSL-3.0',
	'PostgreSQL',
	'Python-2.0',
	'Unlicense',
	'UPL-1.0',
	'Zlib',
])

const messages = defineMessages({
	openSource: {
		id: 'content.metadata-filter.open-source',
		defaultMessage: 'Open source',
	},
	environment: {
		id: 'content.metadata-filter.environment',
		defaultMessage: 'Environment',
	},
	enabledFor: {
		id: 'content.enabled-for.label',
		defaultMessage: 'Enabled for',
	},
	serverOnly: {
		id: 'content.enabled-for.server-only-filter',
		defaultMessage: 'Server-only',
	},
	playerOnly: {
		id: 'content.enabled-for.player-only-filter',
		defaultMessage: 'Player-only',
	},
	serverAndPlayer: {
		id: 'content.enabled-for.server-and-player',
		defaultMessage: 'Server and player',
	},
	category: {
		id: 'content.metadata-filter.category',
		defaultMessage: 'Category',
	},
	state: {
		id: 'content.metadata-filter.state',
		defaultMessage: 'State',
	},
	warnings: {
		id: 'content.metadata-filter.warnings',
		defaultMessage: 'Warnings',
	},
	enabled: {
		id: 'content.metadata-filter.state.enabled',
		defaultMessage: 'Enabled',
	},
	disabled: {
		id: 'content.metadata-filter.state.disabled',
		defaultMessage: 'Disabled',
	},
	updateAvailable: {
		id: 'content.metadata-filter.update.available',
		defaultMessage: 'Update available',
	},
	updates: {
		id: 'content.metadata-filter.quick.updates',
		defaultMessage: 'Updates',
	},
	clientRetained: {
		id: 'content.metadata-filter.warning.client-only-dependency-on-server',
		defaultMessage: 'Client-only mod on server',
	},
	clientDepends: {
		id: 'content.metadata-filter.warning.requires-client-only-dependency',
		defaultMessage: 'Needs client-only mod',
	},
	clientOnly: {
		id: 'content.metadata-filter.warning.client-only',
		defaultMessage: 'Client-only content',
	},
	serverOnlyWarning: {
		id: 'content.metadata-filter.warning.server-only',
		defaultMessage: 'Server-only content',
	},
	unknownEnvironment: {
		id: 'content.metadata-filter.warning.compatibility-unknown',
		defaultMessage: 'Compatibility unknown',
	},
	external: {
		id: 'content.metadata-filter.source.external',
		defaultMessage: 'External',
	},
	sharedContent: {
		id: 'content.metadata-filter.shared-content',
		defaultMessage: 'Shared content',
	},
})

export function useContentMetadataFilters(
	items: Ref<ContentItem[]>,
	selectedMetadataFilters: Ref<ContentMetadataFilterValue>,
	config?: ContentMetadataFilterConfig,
) {
	const { formatMessage } = useVIntl()
	const savedEnabledFor = selectedMetadataFilters.value.enabled_for
	if (savedEnabledFor?.some((value) => value === 'server' || value === 'player')) {
		selectedMetadataFilters.value = {
			...selectedMetadataFilters.value,
			enabled_for: [
				...(savedEnabledFor.includes('server') ? ['server_only'] : []),
				...(savedEnabledFor.includes('player') ? ['player_only'] : []),
				'server_and_player',
			],
		}
	}

	function option(value: string, label: string, searchTerms?: string[]): DropdownFilterBarOption {
		return { value, label, searchTerms }
	}

	function isOpenSource(item: ContentItem) {
		const licenseId = item.project?.license?.id.replace(/-(?:only|or-later)$/, '')
		return !!licenseId && openSourceLicenseIds.has(licenseId)
	}

	function isExternal(item: ContentItem) {
		return item.external || !item.project?.license
	}

	function getEnvironmentFilterLabel(value: EnvironmentFilterValue) {
		return formatMessage(environmentMessages[value])
	}

	function categoriesOf(item: ContentItem) {
		const categories = [
			...(item.project?.categories ?? []),
			...(item.project?.additional_categories ?? []),
		]
		return [...new Set(categories)]
			.filter((category) => !(category in loaderMessages))
			.map((category) => option(category, formatCategory(formatMessage, category)))
	}

	const definitions = computed<MetadataFilterDefinition[]>(() => [
		config?.showEnabledFor
			? {
					key: 'enabled_for',
					label: formatMessage(messages.enabledFor),
					options: [
						option('server_only', formatMessage(messages.serverOnly)),
						option('player_only', formatMessage(messages.playerOnly)),
						option('server_and_player', formatMessage(messages.serverAndPlayer)),
					],
					values: (item) => {
						if (item.enabledFor?.server && item.enabledFor.player) {
							return [option('server_and_player', formatMessage(messages.serverAndPlayer))]
						}
						if (item.enabledFor?.server) {
							return [option('server_only', formatMessage(messages.serverOnly))]
						}
						if (item.enabledFor?.player) {
							return [option('player_only', formatMessage(messages.playerOnly))]
						}
						return []
					},
				}
			: {
					key: 'environment',
					label: formatMessage(messages.environment),
					options: [
						option('client', getEnvironmentFilterLabel('client')),
						option('server', getEnvironmentFilterLabel('server')),
						option('client_and_server', getEnvironmentFilterLabel('client_and_server')),
						option('singleplayer', getEnvironmentFilterLabel('singleplayer')),
					],
					values: (item) => {
						const value = getEnvironmentFilterValue(item.environment)
						return value ? [option(value, getEnvironmentFilterLabel(value))] : []
					},
				},
		{
			key: 'category',
			label: formatMessage(messages.category),
			searchable: true,
			values: categoriesOf,
		},
		{
			key: 'state',
			label: formatMessage(messages.state),
			values: (item) =>
				item.enabled === undefined
					? []
					: [
							item.enabled
								? option('enabled', formatMessage(messages.enabled))
								: option('disabled', formatMessage(messages.disabled)),
						],
		},
		{
			key: 'warnings',
			label: formatMessage(messages.warnings),
			submenuClass: 'w-[24rem]',
			previewDropdownWidth: 'min(24rem, calc(100vw - 1rem))',
			values: (item) => {
				const warning = getContentWarningType(item, config?.showEnvironmentWarnings)
				switch (warning) {
					case 'retained':
						return [option(warning, formatMessage(messages.clientRetained))]
					case 'depends':
						return [option(warning, formatMessage(messages.clientDepends))]
					case 'environment':
						return [option(warning, formatMessage(messages.clientOnly))]
					case 'server-only':
						return [option(warning, formatMessage(messages.serverOnlyWarning))]
					case 'unknown-environment':
						return [option(warning, formatMessage(messages.unknownEnvironment))]
					default:
						return []
				}
			},
		},
		...(config?.showUpdates === false
			? []
			: [
					{
						key: 'updates',
						label: formatMessage(messages.updateAvailable),
						direct: true,
						values: (item: ContentItem) =>
							item.has_update ? [option('available', formatMessage(messages.updateAvailable))] : [],
					},
				]),
		{
			key: 'open_source',
			label: formatMessage(messages.openSource),
			direct: true,
			values: (item) =>
				isOpenSource(item) ? [option('open_source', formatMessage(messages.openSource))] : [],
		},
		{
			key: 'external',
			label: formatMessage(messages.external),
			direct: true,
			values: (item) =>
				isExternal(item) ? [option('external', formatMessage(messages.external))] : [],
		},
		...(config?.showSharedContent?.value
			? [
					{
						key: 'shared_content',
						label: formatMessage(messages.sharedContent),
						direct: true,
						values: (item: ContentItem) =>
							['server_project', 'shared_instance'].includes(item.source_kind ?? '')
								? [option('shared_content', formatMessage(messages.sharedContent))]
								: [],
					},
				]
			: []),
	])

	const metadataFilterCategories = computed<DropdownFilterBarCategory[]>(() =>
		definitions.value
			.map((definition) => {
				let visibleOptions = definition.options
				if (!visibleOptions) {
					const options = new Map<string, DropdownFilterBarOption>()
					const optionMatchCounts = new Map<string, number>()
					for (const item of items.value) {
						const itemValues = new Map(
							definition.values(item).map((value) => [value.value, value] as const),
						)
						for (const value of itemValues.values()) {
							if (!options.has(value.value)) options.set(value.value, value)
							optionMatchCounts.set(value.value, (optionMatchCounts.get(value.value) ?? 0) + 1)
						}
					}

					visibleOptions = [...options.values()]
						.filter((option) => optionMatchCounts.get(option.value) !== items.value.length)
						.sort((a, b) => a.label.localeCompare(b.label, undefined, { numeric: true }))
				}

				return {
					key: definition.key,
					label: definition.label,
					direct: definition.direct,
					searchable: definition.searchable,
					submenuClass: definition.submenuClass,
					previewDropdownWidth: definition.previewDropdownWidth,
					options: visibleOptions,
				}
			})
			.filter((category) => category.options.some((option) => !('type' in option))),
	)

	const quickFilters = computed<DropdownFilterBarQuickFilter[]>(() => [
		...(config?.showUpdates === false
			? []
			: [
					{
						key: 'updates',
						value: 'available',
						label: formatMessage(messages.updates),
						icon: DownloadIcon,
					},
				]),
		{
			key: 'state',
			value: 'disabled',
			label: formatMessage(messages.disabled),
			icon: HistoryIcon,
		},
	])

	watch(
		metadataFilterCategories,
		(categories) => {
			if (items.value.length === 0) return
			const availableValues = new Map(
				categories.map((category) => [
					category.key,
					new Set(
						category.options
							.filter((item): item is DropdownFilterBarOption => !('type' in item))
							.map((item) => item.value),
					),
				]),
			)
			for (const quickFilter of quickFilters.value) {
				const values = availableValues.get(quickFilter.key) ?? new Set<string>()
				values.add(quickFilter.value)
				availableValues.set(quickFilter.key, values)
			}
			const nextFilters: ContentMetadataFilterValue = {}
			for (const [key, values] of Object.entries(selectedMetadataFilters.value)) {
				const validValues = values.filter((value) => availableValues.get(key)?.has(value))
				if (validValues.length > 0) nextFilters[key] = validValues
			}
			if (JSON.stringify(nextFilters) !== JSON.stringify(selectedMetadataFilters.value)) {
				selectedMetadataFilters.value = nextFilters
			}
		},
		{ immediate: true },
	)

	function applyMetadataFilters(source: ContentItem[]) {
		const activeFilters = Object.entries(selectedMetadataFilters.value).filter(
			([, values]) => values.length > 0,
		)
		if (activeFilters.length === 0) return source

		const definitionsByKey = new Map(
			definitions.value.map((definition) => [definition.key, definition]),
		)
		return source.filter((item) =>
			activeFilters.every(([key, selectedValues]) => {
				const definition = definitionsByKey.get(key)
				if (!definition) return true
				const itemValues = definition.values(item).map((value) => value.value)
				return itemValues.some((value) => selectedValues.includes(value))
			}),
		)
	}

	return {
		selectedMetadataFilters,
		metadataFilterCategories,
		quickFilters,
		applyMetadataFilters,
	}
}
