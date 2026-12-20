import type { Labrinth } from '@modrinth/api-client'
import {
	ArchiveIcon,
	BrainCogIcon,
	CircleDollarSignIcon,
	ClientIcon,
	EyeIcon,
	FilePlusIcon,
	getCategoryIcon,
	getLoaderIcon,
	GitForkIcon,
	MegaphoneIcon,
	MonitorCogIcon,
	RadioTowerIcon,
	ScaleIcon,
	ServerIcon,
	SparklesIcon,
} from '@modrinth/assets'
import { sortedCategories } from '@modrinth/utils'
import { type Component, computed, readonly, type Ref, ref } from 'vue'
import { type LocationQueryRaw, type LocationQueryValue, useRoute } from 'vue-router'

import { defineMessage, useVIntl } from '../composables/i18n'
import { getProjectTypeIcon } from './auto-icons'
import {
	disclosureAiUsageMessages,
	disclosureTelemetryConsentMessages,
	fileTypeMessages,
	getProjectTypeCategoryMessage,
} from './common-messages'
import {
	AI_USAGE_TYPES,
	isDisclosureCompatibleWithProjectTypes,
	PROJECT_DISCLOSURE_TYPES,
	TELEMETRY_CONSENT_TYPES,
} from './disclosures'
import {
	DEFAULT_MOD_LOADERS,
	DEFAULT_PLUGIN_LOADERS,
	DEFAULT_SHADER_LOADERS,
	formatCategory,
	formatCategoryHeader,
	formatLoader,
} from './tag-messages.ts'

type BaseOption = {
	id: string
	formatted_name?: string
	toggle_group?: string
	icon?: string | Component
	query_value?: string
	group?: string
	sub_options?: FilterOption[]
	matches_sub_options?: boolean
}

export type FilterOption = BaseOption &
	(
		| { method: 'or' | 'and'; value: string }
		| { method: 'environment'; environment: 'client' | 'server' }
	)

export function flattenFilterOptions(options: readonly FilterOption[]): FilterOption[] {
	return options.flatMap((option) => [
		option,
		...(option.sub_options ? flattenFilterOptions(option.sub_options) : []),
	])
}

export function findFilterOption(
	options: readonly FilterOption[],
	optionId: string,
): FilterOption | undefined {
	for (const option of options) {
		if (option.id === optionId) {
			return option
		}
		if (option.sub_options) {
			const nested = findFilterOption(option.sub_options, optionId)
			if (nested) {
				return nested
			}
		}
	}
	return undefined
}

export function findParentFilterOption(
	options: readonly FilterOption[],
	optionId: string,
): FilterOption | undefined {
	return options.find((option) =>
		option.sub_options?.some((subOption) => subOption.id === optionId),
	)
}

export type FilterMode = 'include' | 'exclude'

/**
 * How excluded version-scoped filters (loaders, game versions, ...) apply:
 * `version` keeps projects with a version satisfying the exclusion, while
 * `project` hides projects where any version matches an excluded value.
 */
export type ExclusionScope = 'version' | 'project'

export type FilterType = {
	id: string
	formatted_name: string
	options: FilterOption[]
	supported_project_types: ProjectType[]
	query_param: string
	supports: FilterMode[]
	toggle_groups?: {
		id: string
		formatted_name: string
		query_param?: string
	}[]
	searchable: boolean
	allows_custom_options?: 'and' | 'or'
	custom_option_field?: string
	ordering?: number
	advanced?: boolean
} & (
	| {
			display: 'all' | 'scrollable' | 'none' | 'depends-on-project' | 'radio'
	  }
	| {
			display: 'expandable'
			default_values: string[]
	  }
)

export type FilterValue = {
	type: string
	option: string
	negative?: boolean
}

export type DependencyType = 'required' | 'optional' | 'embedded'

const DEPENDENCY_TYPE_FIELDS: Record<DependencyType, string> = {
	required: 'required_dependency_project_ids',
	optional: 'optional_dependency_project_ids',
	embedded: 'embedded_dependency_project_ids',
}

const DEPENDENCY_TYPES = Object.keys(DEPENDENCY_TYPE_FIELDS) as DependencyType[]

export function formatDependencyProjectFilterOption(
	projectId: string,
	dependencyTypes: readonly DependencyType[],
): string {
	return `${dependencyTypes.join(',')}:${projectId}`
}

export function parseDependencyProjectFilterOption(option: string): {
	projectId: string
	dependencyTypes: DependencyType[]
} {
	const separatorIndex = option.indexOf(':')
	if (separatorIndex === -1) {
		return { projectId: option, dependencyTypes: ['required'] }
	}

	const dependencyTypes = option
		.slice(0, separatorIndex)
		.split(',')
		.filter((type): type is DependencyType => DEPENDENCY_TYPES.includes(type as DependencyType))
	const projectId = option.slice(separatorIndex + 1)

	if (dependencyTypes.length === 0 || !projectId) {
		return { projectId: option, dependencyTypes: ['required'] }
	}

	return { projectId, dependencyTypes }
}

export type EnvironmentSearchOverride =
	| { mode: 'include'; values: string[] }
	| { mode: 'exclude'; values: string[] }

export const MAX_SEARCH_QUERY_LENGTH = 256

export const SERVER_CONTENT_ENVIRONMENTS = ['server_and_player', 'server', 'player'] as const

export type ServerContentEnvironment = (typeof SERVER_CONTENT_ENVIRONMENTS)[number]

const SERVER_CONTENT_ENVIRONMENT_VALUES: Record<ServerContentEnvironment, string[]> = {
	server_and_player: [
		'client_and_server',
		'client_only_server_optional',
		'server_only_client_optional',
		'client_or_server',
		'client_or_server_prefers_both',
	],
	server: ['server_only', 'dedicated_server_only'],
	player: ['client_only'],
}

const SERVER_CONTENT_ENVIRONMENT_PROJECT_TYPES: Record<ServerContentEnvironment, string[]> = {
	server_and_player: ['mod'],
	server: ['mod', 'plugin', 'datapack'],
	player: ['mod', 'resourcepack', 'shader'],
}

export function parseServerContentEnvironment(value: unknown): ServerContentEnvironment | null {
	return SERVER_CONTENT_ENVIRONMENTS.find((environment) => environment === value) ?? null
}

/**
 * Whether a project type is shown in the server panel's browse flow for the selected environment.
 * Every type is shown when no environment is selected.
 */
export function isServerContentEnvironmentProjectType(
	environment: ServerContentEnvironment | null,
	projectType: string,
): boolean {
	return !environment || SERVER_CONTENT_ENVIRONMENT_PROJECT_TYPES[environment].includes(projectType)
}

export function getHostingModEnvironmentOverride(
	environment: ServerContentEnvironment | null,
): EnvironmentSearchOverride {
	return environment
		? { mode: 'include', values: SERVER_CONTENT_ENVIRONMENT_VALUES[environment] }
		: { mode: 'exclude', values: ['singleplayer_only'] }
}

export const LOADER_FILTER_TYPES = [
	'mod_loader',
	'plugin_loader',
	'modpack_loader',
	'shader_loader',
	'plugin_platform',
] as const

export interface GameVersion {
	version: string
	version_type: 'release' | 'snapshot' | 'alpha' | 'beta'
	date: string
	major: boolean
}

export type ProjectType =
	| 'mod'
	| 'modpack'
	| 'resourcepack'
	| 'shader'
	| 'datapack'
	| 'plugin'
	| 'server'
	| 'project'

const ALL_PROJECT_TYPES: ProjectType[] = [
	'mod',
	'resourcepack',
	'datapack',
	'shader',
	'modpack',
	'plugin',
	'server',
]

export interface Tags {
	gameVersions: Labrinth.Tags.v2.GameVersion[]
	loaders: Labrinth.Tags.v2.Loader[]
	categories: Labrinth.Tags.v2.Category[]
}

export interface SortType {
	display: string
	name: string
}

const PLUGIN_PLATFORMS = ['bungeecord', 'waterfall', 'velocity', 'geyser']

const ADDITIONAL_FILE_TYPES = [
	{ id: 'required-resource-pack', projectTypes: ['datapack'] },
	{ id: 'optional-resource-pack', projectTypes: ['datapack'] },
	{ id: 'sources-jar', projectTypes: ['mod', 'plugin'] },
	{ id: 'dev-jar', projectTypes: ['mod', 'plugin'] },
	{ id: 'javadoc-jar', projectTypes: ['mod', 'plugin'] },
	{ id: 'signature', projectTypes: ALL_PROJECT_TYPES },
] as const satisfies readonly { id: string; projectTypes: readonly ProjectType[] }[]

const PROJECT_TYPE_EXCLUSION_FILTERS: Partial<Record<ProjectType, ProjectType[]>> = {
	mod: ['plugin', 'datapack'],
	plugin: ['mod', 'datapack'],
	datapack: ['mod', 'plugin'],
}

export type DisclosureTypeFilter = Labrinth.Projects.v3.ProjectDisclosureType

const DISCLOSURE_TYPE_ICONS: Record<DisclosureTypeFilter, Component> = {
	ai_content: SparklesIcon,
	ai_functionality: BrainCogIcon,
	advertisements: MegaphoneIcon,
	epilepsy_triggers: EyeIcon,
	system_interactions: MonitorCogIcon,
	telemetry: RadioTowerIcon,
	derivative_work: GitForkIcon,
	paid_features: CircleDollarSignIcon,
	archived: ArchiveIcon,
}

function isProjectTypeExclusionOption(optionId: string): optionId is ProjectType {
	return (ALL_PROJECT_TYPES as string[]).includes(optionId)
}

type FormatMessage = (
	descriptor: { id: string; defaultMessage: string },
	values?: Record<string, unknown>,
) => string

export function formatDisclosureTypeLabel(
	formatMessage: FormatMessage,
	disclosureType: DisclosureTypeFilter,
): string {
	switch (disclosureType) {
		case 'ai_content':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.ai_content',
					defaultMessage: 'AI-generated content',
				}),
			)
		case 'ai_functionality':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.ai_functionality',
					defaultMessage: 'Generative AI functionality',
				}),
			)
		case 'advertisements':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.advertisements',
					defaultMessage: 'Advertisements',
				}),
			)
		case 'epilepsy_triggers':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.epilepsy_triggers',
					defaultMessage: 'Photosensitivity triggers',
				}),
			)
		case 'system_interactions':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.system_interactions',
					defaultMessage: 'External system interactions',
				}),
			)
		case 'telemetry':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.telemetry',
					defaultMessage: 'Telemetry',
				}),
			)
		case 'derivative_work':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.derivative_work',
					defaultMessage: 'Derivative content',
				}),
			)
		case 'paid_features':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.paid_features',
					defaultMessage: 'Paid features',
				}),
			)
		case 'archived':
			return formatMessage(
				defineMessage({
					id: 'search.filter_type.advanced.disclosure.archived',
					defaultMessage: 'Archived',
				}),
			)
	}
}

export function formatAiUsageFilterLabel(
	formatMessage: FormatMessage,
	usage: Labrinth.Projects.v3.AiUsage,
): string {
	return formatMessage(
		defineMessage({
			id: 'search.filter_type.advanced.disclosure.ai_content.usage',
			defaultMessage: 'AI {usage}',
		}),
		{ usage: formatMessage(disclosureAiUsageMessages[usage]) },
	)
}

export function formatTelemetryConsentFilterLabel(
	formatMessage: FormatMessage,
	consent: Labrinth.Projects.v3.TelemetryConsent,
): string {
	return formatMessage(disclosureTelemetryConsentMessages[consent])
}

function createDisclosureSubOptions(
	formatMessage: FormatMessage,
	disclosureType: DisclosureTypeFilter,
): FilterOption[] | undefined {
	switch (disclosureType) {
		case 'ai_content':
			return AI_USAGE_TYPES.map((usage) => ({
				id: `${disclosureType}_${usage}`,
				formatted_name: formatAiUsageFilterLabel(formatMessage, usage),
				method: 'or' as const,
				value: `disclosure_types:${disclosureType}_${usage}`,
			}))
		case 'telemetry':
			return TELEMETRY_CONSENT_TYPES.map((consent) => ({
				id: `${disclosureType}_${consent}`,
				formatted_name: formatTelemetryConsentFilterLabel(formatMessage, consent),
				method: 'or' as const,
				value: `disclosure_types:${disclosureType}_${consent}`,
			}))
		default:
			return undefined
	}
}

export function createDisclosureFilterOptions(
	formatMessage: FormatMessage,
	projectTypes: readonly ProjectType[],
): FilterOption[] {
	return PROJECT_DISCLOSURE_TYPES.filter(
		(disclosureType) =>
			disclosureType !== 'derivative_work' &&
			isDisclosureCompatibleWithProjectTypes(disclosureType, projectTypes),
	).map((disclosureType) => ({
		id: disclosureType,
		formatted_name: formatDisclosureTypeLabel(formatMessage, disclosureType),
		icon: DISCLOSURE_TYPE_ICONS[disclosureType],
		method: 'or' as const,
		value: `disclosure_types:${disclosureType}`,
		sub_options: createDisclosureSubOptions(formatMessage, disclosureType),
	}))
}

export function useSearch(
	projectTypes: Ref<ProjectType[]>,
	tags: Ref<Tags>,
	providedFilters: Ref<FilterValue[]>,
	environmentOverride: Ref<EnvironmentSearchOverride | undefined> = ref(undefined),
	{ readRouteQuery = true }: { readRouteQuery?: boolean } = {},
) {
	const query = ref('')
	const maxResults = ref(20)

	const sortTypes: readonly SortType[] = readonly([
		{ display: 'Relevance', name: 'relevance' },
		{ display: 'Downloads', name: 'downloads' },
		{ display: 'Followers', name: 'follows' },
		{ display: 'Date published', name: 'newest' },
		{ display: 'Date updated', name: 'updated' },
	])

	const currentSortType: Ref<SortType> = ref(sortTypes[0])

	const route = useRoute()
	const currentPage = ref(1)

	const currentFilters: Ref<FilterValue[]> = ref<FilterValue[]>([])
	const exclusionScope: Ref<ExclusionScope> = ref('version')
	const toggledGroups = ref<string[]>([])
	const overriddenProvidedFilterTypes = ref<string[]>([])

	const { formatMessage, locale } = useVIntl()
	const dependsOnFilterName = defineMessage({
		id: 'search.filter_type.compatible_dependency_project_ids',
		defaultMessage: 'Depends on',
	})
	const fileTypesFilterName = defineMessage({
		id: 'search.filter_type.file_types',
		defaultMessage: 'Additional files',
	})
	const includedContentFilterName = defineMessage({
		id: 'search.filter_type.included_content',
		defaultMessage: 'Included content',
	})
	const formatCategoryName = (categoryName: string) => {
		return formatCategory(formatMessage, categoryName)
	}

	const filters = computed(() => {
		const categoryFilters: Record<string, FilterType> = {}
		for (const category of sortedCategories(tags.value, formatCategoryName, locale.value)) {
			const filterTypeId = `category_${category.project_type}_${category.header}`
			if (!categoryFilters[filterTypeId]) {
				categoryFilters[filterTypeId] = {
					id: filterTypeId,
					formatted_name: formatCategoryHeader(formatMessage, category.header),
					supported_project_types:
						category.project_type === 'mod'
							? ['mod', 'plugin', 'datapack']
							: ([category.project_type] as ProjectType[]),
					display: 'all',
					query_param: category.header === 'resolutions' ? 'g' : 'f',
					supports: ['include', 'exclude'],
					searchable: false,
					options: [],
				}
			}
			categoryFilters[filterTypeId].options.push({
				id: category.name,
				formatted_name: formatCategory(formatMessage, category.name),
				icon: getCategoryIcon(category.name),
				value: `categories:${category.name}`,
				method: category.header === 'resolutions' ? 'or' : 'and',
			})
		}

		const excludeableProjectTypes: ProjectType[] = []
		for (const projectType of projectTypes.value) {
			for (const target of PROJECT_TYPE_EXCLUSION_FILTERS[projectType] ?? []) {
				if (!excludeableProjectTypes.includes(target)) {
					excludeableProjectTypes.push(target)
				}
			}
		}

		const filterTypes: FilterType[] = [
			...Object.values(categoryFilters),
			{
				id: 'compatible_dependency_project_ids',
				formatted_name: formatMessage(
					projectTypes.value.includes('modpack') ? includedContentFilterName : dependsOnFilterName,
				),
				supported_project_types: ALL_PROJECT_TYPES,
				query_param: 'dep',
				supports: ['include'],
				display: 'depends-on-project',
				searchable: false,
				options: [],
				allows_custom_options: 'and',
				custom_option_field: 'compatible_dependency_project_ids',
				ordering: projectTypes.value.includes('modpack') ? undefined : -999,
			},
			{
				id: 'environment',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.environment',
						defaultMessage: 'Environment',
					}),
				),
				supported_project_types: ['mod', 'modpack'],
				display: 'all',
				query_param: 'e',
				supports: ['include'],
				searchable: false,
				options: [
					{
						id: 'client',
						formatted_name: formatMessage(
							defineMessage({
								id: 'search.filter_type.environment.client',
								defaultMessage: 'Client',
							}),
						),
						icon: ClientIcon,
						method: 'environment',
						environment: 'client',
					},
					{
						id: 'server',
						formatted_name: formatMessage(
							defineMessage({
								id: 'search.filter_type.environment.server',
								defaultMessage: 'Server',
							}),
						),
						icon: ServerIcon,
						method: 'environment',
						environment: 'server',
					},
				],
			},
			{
				id: 'game_version',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.game_version',
						defaultMessage: 'Game version',
					}),
				),
				supported_project_types: ALL_PROJECT_TYPES,
				display: 'scrollable',
				query_param: 'v',
				supports: ['include'],
				toggle_groups: [
					{
						id: 'all_versions',
						formatted_name: formatMessage(
							defineMessage({
								id: 'search.filter_type.game_version.all_versions',
								defaultMessage: 'Show all versions',
							}),
						),
						query_param: 'h',
					},
				],
				searchable: true,
				options: tags.value.gameVersions.map((gameVersion) => ({
					id: gameVersion.version,
					toggle_group: gameVersion.version_type !== 'release' ? 'all_versions' : undefined,
					value: `game_versions:${gameVersion.version}`,
					query_value: gameVersion.version,
					method: 'or',
				})),
				ordering: projectTypes.value.includes('mod')
					? 2
					: projectTypes.value.includes('shader')
						? -1
						: undefined,
			},
			{
				id: 'mod_loader',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.mod_loader',
						defaultMessage: 'Loader',
					}),
				),
				supported_project_types: ['mod'],
				display: 'expandable',
				query_param: 'g',
				supports: ['include', 'exclude'],
				default_values: DEFAULT_MOD_LOADERS,
				searchable: false,
				options: tags.value.loaders
					.filter(
						(loader) =>
							loader.supported_project_types.includes('mod') &&
							!loader.supported_project_types.includes('plugin') &&
							!loader.supported_project_types.includes('datapack'),
					)
					.map((loader) => {
						return {
							id: loader.name,
							formatted_name: formatLoader(formatMessage, loader.name),
							icon: getLoaderIcon(loader.name),
							method: 'or',
							value: `categories:${loader.name}`,
						}
					}),
				ordering: projectTypes.value.includes('mod') ? 1 : undefined,
			},
			{
				id: 'modpack_loader',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.modpack_loader',
						defaultMessage: 'Loader',
					}),
				),
				supported_project_types: ['modpack'],
				display: 'all',
				query_param: 'g',
				supports: ['include', 'exclude'],
				searchable: false,
				options: tags.value.loaders
					.filter((loader) => loader.supported_project_types.includes('modpack'))
					.map((loader) => {
						return {
							id: loader.name,
							formatted_name: formatLoader(formatMessage, loader.name),
							icon: getLoaderIcon(loader.name),
							method: 'or',
							value: `categories:${loader.name}`,
						}
					}),
			},
			{
				id: 'plugin_loader',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.plugin_loader',
						defaultMessage: 'Loader',
					}),
				),
				supported_project_types: ['plugin'],
				display: 'expandable',
				default_values: DEFAULT_PLUGIN_LOADERS,
				query_param: 'g',
				supports: ['include', 'exclude'],
				searchable: false,
				options: tags.value.loaders
					.filter(
						(loader) =>
							loader.supported_project_types.includes('plugin') &&
							!PLUGIN_PLATFORMS.includes(loader.name),
					)
					.map((loader) => {
						return {
							id: loader.name,
							formatted_name: formatLoader(formatMessage, loader.name),
							icon: getLoaderIcon(loader.name),
							method: 'or',
							value: `categories:${loader.name}`,
						}
					}),
			},
			{
				id: 'plugin_platform',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.plugin_platform',
						defaultMessage: 'Platform',
					}),
				),
				supported_project_types: ['plugin'],
				display: 'all',
				query_param: 'g',
				supports: ['include', 'exclude'],
				searchable: false,
				options: tags.value.loaders
					.filter((loader) => PLUGIN_PLATFORMS.includes(loader.name))
					.map((loader) => {
						return {
							id: loader.name,
							formatted_name: formatLoader(formatMessage, loader.name),
							icon: getLoaderIcon(loader.name),
							method: 'or',
							value: `categories:${loader.name}`,
						}
					}),
			},
			{
				id: 'shader_loader',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.shader_loader',
						defaultMessage: 'Loader',
					}),
				),
				supported_project_types: ['shader'],
				query_param: 'g',
				supports: ['include', 'exclude'],
				searchable: false,
				display: 'expandable',
				default_values: DEFAULT_SHADER_LOADERS,
				options: tags.value.loaders
					.filter((loader) => loader.supported_project_types.includes('shader'))
					.map((loader) => {
						return {
							id: loader.name,
							formatted_name: formatLoader(formatMessage, loader.name),
							icon: getLoaderIcon(loader.name),
							method: 'or',
							value: `categories:${loader.name}`,
						}
					}),
			},
			{
				id: 'license',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.project_details',
						defaultMessage: 'Project details',
					}),
				),
				supported_project_types: ['mod', 'modpack', 'resourcepack', 'shader', 'plugin', 'datapack'],
				query_param: 'l',
				supports: ['include', 'exclude'],
				display: 'all',
				searchable: false,
				advanced: true,
				options: [
					{
						id: 'open_source',
						formatted_name: formatMessage(
							defineMessage({
								id: 'search.filter_type.license.osi_approved',
								defaultMessage: 'OSI-approved license',
							}),
						),
						icon: ScaleIcon,
						method: 'and',
						value: 'open_source:true',
					},
					{
						id: 'additional_files',
						formatted_name: formatMessage(fileTypesFilterName),
						icon: FilePlusIcon,
						method: 'or',
						value: 'file_types:any',
						matches_sub_options: true,
						sub_options: ADDITIONAL_FILE_TYPES.filter((fileType) =>
							fileType.projectTypes.some((projectType) => projectTypes.value.includes(projectType)),
						).map((fileType) => ({
							id: fileType.id,
							formatted_name: formatMessage(fileTypeMessages[fileType.id]),
							method: 'or' as const,
							value: `file_types:${fileType.id}`,
						})),
					},
				],
			},
			{
				id: 'project_id',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.project_id',
						defaultMessage: 'Project ID',
					}),
				),
				supported_project_types: ALL_PROJECT_TYPES,
				query_param: 'pid',
				supports: ['include', 'exclude'],
				display: 'none',
				searchable: false,
				options: [],
				allows_custom_options: 'and',
			},
			{
				id: 'advanced',
				formatted_name: formatMessage(
					defineMessage({
						id: 'search.filter_type.disclosures',
						defaultMessage: 'Disclosures',
					}),
				),
				supported_project_types: ALL_PROJECT_TYPES,
				display: 'all',
				query_param: 'a',
				supports: ['exclude'],
				searchable: false,
				advanced: true,
				ordering: -1000,
				options: [
					...createDisclosureFilterOptions(formatMessage, projectTypes.value),
					...excludeableProjectTypes.map((target) => ({
						id: target,
						formatted_name: formatMessage(getProjectTypeCategoryMessage(target)),
						icon: getProjectTypeIcon(target),
						method: 'and' as const,
						value: `all_project_types:${mapProjectTypeToSearch(target)}`,
					})),
				],
			},
		]

		return filterTypes
			.filter((filterType) =>
				filterType.supported_project_types.some((projectType) =>
					projectTypes.value.includes(projectType),
				),
			)
			.filter((filterType) => filterType.id !== 'advanced' || filterType.options.length > 0)
			.sort((a, b) => (b.ordering ?? 0) - (a.ordering ?? 0))
	})

	const newFilters = computed(() => {
		const validProvidedFilters = providedFilters.value.filter(
			(providedFilter) => !overriddenProvidedFilterTypes.value.includes(providedFilter.type),
		)
		const filteredFilters = currentFilters.value.filter(
			(userFilter) =>
				!validProvidedFilters.some((providedFilter) => providedFilter.type === userFilter.type),
		)
		const filterValues = [...filteredFilters, ...validProvidedFilters]

		const parts: string[] = []
		const orGroups: Record<string, string[]> = {}
		const negativeByType: Record<string, string[]> = {}

		for (const filterValue of filterValues) {
			if (filterValue.type === 'compatible_dependency_project_ids') {
				const { projectId, dependencyTypes } = parseDependencyProjectFilterOption(
					filterValue.option,
				)
				const fields = projectTypes.value.includes('modpack')
					? ['compatible_dependency_project_ids']
					: dependencyTypes.map((type) => DEPENDENCY_TYPE_FIELDS[type])
				const operator = filterValue.negative ? '!=' : '='
				const conditions = fields.map(
					(field) => `${field} ${operator} ${formatSearchFilterValue(projectId)}`,
				)

				if (conditions.length === 1) {
					parts.push(conditions[0])
				} else {
					parts.push(`(${conditions.join(filterValue.negative ? ' AND ' : ' OR ')})`)
				}
				continue
			}

			const type = filters.value.find((type) => type.id === filterValue.type)
			if (!type) {
				console.error(`Filter type ${filterValue.type} not found`)
				continue
			}
			if (type.id === 'advanced' && isProjectTypeExclusionOption(filterValue.option)) {
				continue
			}
			let option = type ? findFilterOption(type.options, filterValue.option) : undefined
			if (!option && type.allows_custom_options) {
				option = {
					id: filterValue.option,
					formatted_name: filterValue.option,
					icon: undefined,
					method: type.allows_custom_options,
					value: type.custom_option_field
						? `${type.custom_option_field}:${filterValue.option}`
						: filterValue.option,
				}
			} else if (!option) {
				console.error(`Filter option ${filterValue.option} not found`)
				continue
			}

			const matchedOptions =
				option.matches_sub_options && option.sub_options?.length ? option.sub_options : [option]

			for (const matched of matchedOptions) {
				if (matched.method !== 'or' && matched.method !== 'and') continue
				const [field, val] = matched.value.split(':')
				if (!field || !val) continue

				if (filterValue.negative) {
					if (!negativeByType[field]) {
						negativeByType[field] = []
					}
					negativeByType[field].push(val)
				} else if (matched.method === 'or') {
					if (!orGroups[field]) {
						orGroups[field] = []
					}
					orGroups[field].push(val)
				} else {
					parts.push(`${field} = ${formatSearchFilterValue(val)}`)
				}
			}
		}

		for (const [field, values] of Object.entries(orGroups)) {
			if (values.length === 1) {
				const val = values[0]
				parts.push(`${field} = ${formatSearchFilterValue(val)}`)
			} else {
				const quoted = values.map(formatSearchFilterValue).join(', ')
				parts.push(`${field} IN [${quoted}]`)
			}
		}

		for (const [field, values] of Object.entries(negativeByType)) {
			const quoted = values.map(formatSearchFilterValue).join(', ')
			parts.push(`${field} NOT IN [${quoted}]`)
		}

		// Environment facets
		const override = environmentOverride.value
		if (override) {
			if (override.values.length === 1) {
				const operator = override.mode === 'include' ? '=' : '!='
				parts.push(`environment ${operator} ${formatSearchFilterValue(override.values[0])}`)
			} else if (override.values.length > 1) {
				const operator = override.mode === 'include' ? 'IN' : 'NOT IN'
				const quoted = override.values.map(formatSearchFilterValue).join(', ')
				parts.push(`environment ${operator} [${quoted}]`)
			}
		} else {
			const client = filterValues.some(
				(filter) => filter.type === 'environment' && filter.option === 'client',
			)
			const server = filterValues.some(
				(filter) => filter.type === 'environment' && filter.option === 'server',
			)
			for (const envGroup of getEnvironmentFilterGroups(client, server)) {
				if (envGroup.length === 1) {
					const [field, val] = envGroup[0].split(':')
					parts.push(`${field} = ${formatSearchFilterValue(val)}`)
				} else if (envGroup.length > 1) {
					const conditions = envGroup.map((f) => {
						const [field, val] = f.split(':')
						return `${field} = ${formatSearchFilterValue(val)}`
					})
					parts.push(`(${conditions.join(' OR ')})`)
				}
			}
		}

		// Project types
		const mappedProjectTypes = projectTypes.value.map(mapProjectTypeToSearch)
		if (mappedProjectTypes.length === 1) {
			parts.push(`project_types = ${formatSearchFilterValue(mappedProjectTypes[0])}`)
		} else if (mappedProjectTypes.length > 1) {
			const quoted = mappedProjectTypes.map(formatSearchFilterValue).join(', ')
			parts.push(`project_types IN [${quoted}]`)
		}

		const excludedProjectTypes = filterValues
			.filter(
				(filterValue) =>
					filterValue.type === 'advanced' && isProjectTypeExclusionOption(filterValue.option),
			)
			.map((filterValue) =>
				formatSearchFilterValue(mapProjectTypeToSearch(filterValue.option as ProjectType)),
			)
		if (excludedProjectTypes.length > 0) {
			parts.push(`all_project_types NOT IN [${excludedProjectTypes.join(', ')}]`)
		}

		return parts.join(' AND ')
	})

	const requestParams: Ref<string> = computed(() => {
		const params = [`limit=${maxResults.value}`, `index=${currentSortType.value.name}`]

		if (query.value.length > 0) {
			params.push(`query=${encodeURIComponent(query.value)}`)
		}

		if (newFilters.value) {
			params.push(`new_filters=${encodeURIComponent(newFilters.value)}`)
		}

		if (exclusionScope.value === 'project') {
			params.push('exclusion_scope=project')
		}

		const offset = (currentPage.value - 1) * maxResults.value
		if (currentPage.value !== 1) {
			params.push(`offset=${offset}`)
		}

		return `?${params.join('&')}`
	})

	if (readRouteQuery) readQueryParams()

	function readQueryParams() {
		const readParams = new Set<string>()

		// Load legacy params
		loadQueryParam(['l'], (openSource) => {
			if (
				openSource === 'true' &&
				!currentFilters.value.some(
					(filter) => filter.type === 'license' && filter.option === 'open_source',
				)
			) {
				currentFilters.value.push({
					type: 'license',
					option: 'open_source',
					negative: false,
				})
				readParams.add('l')
			}
		})
		loadQueryParam(['nf'], (filter) => {
			const set = typeof filter === 'string' ? new Set([filter]) : new Set(filter)

			typesLoop: for (const type of filters.value) {
				for (const option of flattenFilterOptions(type.options)) {
					const value = getOptionValue(option, false)
					if (
						set.has(value) &&
						!currentFilters.value.some(
							(filter) => filter.type === type.id && filter.option === option.id,
						)
					) {
						currentFilters.value.push({
							type: type.id,
							option: option.id,
							negative: true,
						})
						readParams.add(type.query_param)

						set.delete(value)

						if (set.size === 0) {
							break typesLoop
						}
					}
				}
			}
		})
		loadQueryParam(['s'], (sort) => {
			currentSortType.value = sortTypes.find((sortType) => sortType.name === sort) ?? sortTypes[0]
			readParams.add('s')
		})
		loadQueryParam(['m'], (count) => {
			maxResults.value = Number(count)
			readParams.add('m')
		})
		loadQueryParam(['o'], (offset) => {
			currentPage.value = Math.ceil(Number(offset) / maxResults.value) + 1
			readParams.add('o')
		})
		loadQueryParam(['page'], (page) => {
			currentPage.value = Number(page)
			readParams.add('page')
		})
		loadQueryParam(['q'], (queryVal) => {
			query.value = String(queryVal).slice(0, MAX_SEARCH_QUERY_LENGTH)
			readParams.add('q')
		})
		loadQueryParam(['exclusion_scope'], (scope) => {
			if (scope === 'project') {
				exclusionScope.value = 'project'
			}
			readParams.add('exclusion_scope')
		})

		for (const key of Object.keys(route.query).filter((key) => !readParams.has(key))) {
			const types = filters.value.filter((type) => type.query_param === key)
			if (types.length === 0) continue

			const values = getParamValuesAsArray(route.query[key])

			for (const value of values) {
				const negative = !value.includes(':') && value.includes('!=')
				let matched = false

				for (const type of types) {
					const option = flattenFilterOptions(type.options).find(
						(option) => getOptionValue(option, negative) === value,
					)
					if (!option) {
						continue
					}

					currentFilters.value.push({
						type: type.id,
						option: option.id,
						negative: negative,
					})
					matched = true
					break
				}

				if (!matched) {
					const customType = types.find((type) => type.allows_custom_options)
					if (customType) {
						currentFilters.value.push({
							type: customType.id,
							option: value.replace('!=', ':'),
							negative: negative,
						})
					} else {
						console.error(`Unknown filter option for ${key}: ${value}`)
					}
				}
			}
		}
	}

	function createPageParams(): LocationQueryRaw {
		const items: Record<string, string[]> = {}

		if (query.value) {
			items.q = [query.value]
		}

		currentFilters.value.forEach((filterValue) => {
			const type = filters.value.find((type) => type.id === filterValue.type)
			const option = type ? findFilterOption(type.options, filterValue.option) : undefined
			if (type && (option || type.allows_custom_options)) {
				const value = option ? getOptionValue(option, filterValue.negative) : filterValue.option
				if (items[type.query_param]) {
					items[type.query_param].push(value)
				} else {
					items[type.query_param] = [value]
				}
			}
		})

		toggledGroups.value.forEach((groupId) => {
			const group = filters.value
				.flatMap((filter) => filter.toggle_groups)
				.find((group) => group && group.id === groupId)

			if (group && 'query_param' in group && group.query_param) {
				items[group.query_param] = [String(true)]
			}
		})

		if (exclusionScope.value === 'project') {
			items.exclusion_scope = ['project']
		}
		if (currentSortType.value.name !== 'relevance') {
			items.s = [currentSortType.value.name]
		}
		if (maxResults.value !== 20) {
			items.m = [String(maxResults.value)]
		}
		if (currentPage.value > 1) {
			items.page = [String(currentPage.value)]
		}

		return items
	}

	function createPageParamsString(
		pageParams: Record<string, string | string[] | boolean | number>,
	) {
		let url = ``

		Object.entries(pageParams).forEach(([key, value]) => {
			if (Array.isArray(value)) {
				value.forEach((value) => {
					url = addQueryParam(url, key, value)
				})
			} else {
				url = addQueryParam(url, key, value)
			}
		})

		return url
	}

	function loadQueryParam(
		params: string[],
		provider: (param: LocationQueryValue | LocationQueryValue[]) => void,
	) {
		for (const param of params) {
			if (param in route.query) {
				provider(route.query[param])
				return
			}
		}
	}

	return {
		// Selections
		query,
		currentSortType,
		currentFilters,
		exclusionScope,
		toggledGroups,
		currentPage,
		maxResults,
		overriddenProvidedFilterTypes,

		// Lists
		sortTypes,
		filters,

		// Computed
		newFilters,
		requestParams,

		// Functions
		createPageParams,
		createPageParamsString,
	}
}

const PROJECT_TYPE_SEARCH_MAP: Partial<Record<ProjectType, string>> = {
	server: 'minecraft_java_server',
}

function mapProjectTypeToSearch(projectType: ProjectType): string {
	return PROJECT_TYPE_SEARCH_MAP[projectType] ?? projectType
}

function getEnvironmentFilterGroups(client: boolean, server: boolean): string[][] {
	const groups: string[][] = []
	if (client && server) {
		groups.push([
			'environment:client_only_server_optional',
			'environment:server_only_client_optional',
			'environment:client_and_server',
			'environment:client_or_server',
			'environment:client_or_server_prefers_both',
		])
	} else if (client) {
		groups.push([
			'environment:client_only',
			'environment:client_only_server_optional',
			'environment:client_or_server_prefers_both',
			'environment:client_or_server',
		])
	} else if (server) {
		groups.push([
			'environment:server_only',
			'environment:dedicated_server_only',
			'environment:server_only_client_optional',
			'environment:client_or_server_prefers_both',
			'environment:client_or_server',
		])
	}
	return groups
}

export function formatSearchFilterValue(value: string): string {
	if (value === 'true' || value === 'false') {
		return value
	}
	return `\`${value}\``
}

function getOptionValue(option: FilterOption, negative?: boolean): string {
	let value = option.method === 'or' || option.method === 'and' ? option.value : option.id
	if (negative === true) {
		value = value.replace(':', '!=')
	}
	if (option.query_value) {
		value = option.query_value
	}
	return value
}

function addQueryParam(existing: string, key: string, value: string | number | boolean) {
	return existing + `${!existing ? '?' : '&'}${key}=${encodeURIComponent(value)}`
}

function getParamValuesAsArray(x: LocationQueryValue | LocationQueryValue[]): string[] {
	if (x === null) {
		return []
	} else if (typeof x === 'string') {
		return [x]
	} else {
		return x.filter((x) => x !== null)
	}
}

export function buildDependentsSearchFilters(
	projectTypes: readonly ProjectType[],
	dependencyProjectIds: readonly string[],
): string {
	const parts: string[] = []
	const mappedProjectTypes = projectTypes.map(mapProjectTypeToSearch)

	if (mappedProjectTypes.length === 1) {
		parts.push(`project_types = ${formatSearchFilterValue(mappedProjectTypes[0])}`)
	} else if (mappedProjectTypes.length > 1) {
		const quoted = mappedProjectTypes.map(formatSearchFilterValue).join(', ')
		parts.push(`project_types IN [${quoted}]`)
	}

	const normalizedProjectIds = Array.from(
		new Set(dependencyProjectIds.map((projectId) => projectId.trim()).filter(Boolean)),
	)
	if (normalizedProjectIds.length === 1) {
		parts.push(
			`compatible_dependency_project_ids = ${formatSearchFilterValue(normalizedProjectIds[0])}`,
		)
	} else if (normalizedProjectIds.length > 1) {
		const quoted = normalizedProjectIds.map(formatSearchFilterValue).join(', ')
		parts.push(`compatible_dependency_project_ids IN [${quoted}]`)
	}

	return parts.join(' AND ')
}
