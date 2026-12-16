<template>
	<div
		v-if="project.versions?.length > 0"
		:class="browse ? 'flex flex-col gap-4' : 'flex flex-col gap-3'"
	>
		<template v-if="browse">
			<section class="flex flex-col gap-2">
				<h3 :class="SIDEBAR_HEADING_CLASS">{{ formatMessage(messages.gameVersions) }}</h3>
				<ChipOverflowList
					:hidden-count="extraVersions.length"
					:more-label="
						formatMessage(commonMessages.showMoreCountButton, { count: extraVersions.length })
					"
					:less-label="formatMessage(commonMessages.showLessButton)"
				>
					<Chip v-for="version in pinnedVersions" :key="`version-chip-${version}`">
						{{ version }}
					</Chip>
					<template #extra>
						<Chip v-for="version in extraVersions" :key="`version-chip-${version}`">
							{{ version }}
						</Chip>
					</template>
				</ChipOverflowList>
			</section>
			<section v-if="project.project_type !== 'resourcepack'" class="flex flex-col gap-2">
				<h3 :class="SIDEBAR_HEADING_CLASS">{{ formatMessage(messages.loaders) }}</h3>
				<div class="flex flex-wrap gap-1.5">
					<Chip v-if="noModpackLoader">{{ formatMessage(messages.noModLoader) }}</Chip>
					<template v-else>
						<Chip
							v-for="platform in project.loaders"
							:key="`platform-chip-${platform}`"
							:icon="getLoaderIcon(platform)"
							:icon-color="`var(--color-platform-${platform})`"
						>
							<FormattedTag :tag="platform" enforce-type="loader" />
						</Chip>
					</template>
				</div>
			</section>
			<section
				v-if="showEnvironments || legacyEnvironmentTags.length > 0"
				class="flex flex-col gap-2"
			>
				<h3 :class="SIDEBAR_HEADING_CLASS">{{ formatMessage(messages.environmentsTitle) }}</h3>
				<div class="flex flex-wrap gap-1.5">
					<EnvironmentTags v-if="showEnvironments" :environment="environments" variant="browse" />
					<template v-else>
						<Chip
							v-for="tag in legacyEnvironmentTags"
							:key="`environment-chip-${tag.label}`"
							:icon="tag.icon"
						>
							{{ tag.label }}
						</Chip>
					</template>
				</div>
			</section>
		</template>
		<template v-else>
			<h2 class="m-0 text-lg font-semibold leading-none text-contrast">
				{{ formatMessage(messages.title) }}
			</h2>
			<section class="flex flex-col gap-3">
				<h3 class="m-0 text-base font-normal leading-none text-primary">
					{{ formatMessage(messages.minecraftJava) }}
				</h3>
				<div class="flex flex-wrap gap-1">
					<TagItem
						v-for="version in getVersionsToDisplay(project, tags.gameVersions)"
						:key="`version-tag-${version}`"
					>
						{{ version }}
					</TagItem>
				</div>
			</section>
			<section v-if="project.project_type !== 'resourcepack'" class="flex flex-col gap-3">
				<h3 class="m-0 text-base font-normal leading-none text-primary">
					{{ formatMessage(messages.platforms) }}
				</h3>
				<div class="flex flex-wrap gap-1">
					<template v-if="noModpackLoader">
						<TagItem class="border border-surface-5 hover:no-underline"> No mod loader </TagItem>
					</template>
					<template v-else>
						<TagItem
							v-for="platform in project.loaders"
							:key="`platform-tag-${platform}`"
							:action="() => router.push(`/${project.project_type}s?g=categories:${platform}`)"
							:style="`--_color: var(--color-platform-${platform})`"
						>
							<component :is="getLoaderIcon(platform)" v-if="getLoaderIcon(platform)" />
							<FormattedTag :tag="platform" enforce-type="loader" />
						</TagItem>
					</template>
				</div>
			</section>
			<section v-if="showEnvironments" class="flex flex-col gap-3">
				<h3 class="m-0 text-base font-normal leading-none text-primary">
					{{ formatMessage(messages.environments) }}
				</h3>
				<div class="flex flex-wrap gap-1">
					<EnvironmentTags :environment="environments" />
				</div>
			</section>
			<section
				v-else-if="
					(project.project_type === 'mod' || project.project_type === 'modpack') &&
					!(project.client_side === 'unsupported' && project.server_side === 'unsupported') &&
					!(project.client_side === 'unknown' && project.server_side === 'unknown')
				"
				class="flex flex-col gap-3"
			>
				<h3 class="m-0 text-base font-semibold leading-none text-primary">
					{{ formatMessage(messages.environments) }}
				</h3>
				<div class="flex flex-wrap gap-1">
					<TagItem
						v-if="
							(project.client_side === 'required' && project.server_side !== 'required') ||
							(project.client_side === 'optional' && project.server_side === 'optional')
						"
					>
						<ClientIcon aria-hidden="true" />
						Client-side
					</TagItem>
					<TagItem
						v-if="
							(project.server_side === 'required' && project.client_side !== 'required') ||
							(project.client_side === 'optional' && project.server_side === 'optional')
						"
					>
						<ServerIcon aria-hidden="true" />
						Server-side
					</TagItem>
					<TagItem v-if="false">
						<UserIcon aria-hidden="true" />
						Singleplayer
					</TagItem>
					<TagItem
						v-if="
							// @ts-ignore
							project.project_type !== 'datapack' &&
							project.client_side !== 'unsupported' &&
							project.server_side !== 'unsupported' &&
							project.client_side !== 'unknown' &&
							project.server_side !== 'unknown'
						"
					>
						<MonitorSmartphoneIcon aria-hidden="true" />
						Client and server
					</TagItem>
				</div>
			</section>
		</template>
	</div>
</template>
<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ClientIcon,
	getLoaderIcon,
	MonitorSmartphoneIcon,
	ServerIcon,
	UserIcon,
} from '@modrinth/assets'
import { commonMessages, FormattedTag, projectCompatibilityMessages, TagItem } from '@modrinth/ui'
import type { GameVersionTag, PlatformTag } from '@modrinth/utils'
import { getVersionsToDisplay } from '@modrinth/utils'
import { type Component, computed } from 'vue'
import { useRouter } from 'vue-router'

import { useVIntl } from '../../composables/i18n'
import Chip from '../base/Chip.vue'
import ChipOverflowList from '../base/ChipOverflowList.vue'
import EnvironmentTags from './EnvironmentTags.vue'
import { type ProjectSidebarVariant, SIDEBAR_HEADING_CLASS } from './sidebar-variant'

const { formatMessage } = useVIntl()
// TODO: anything in this component that uses the router will not work in the app. and this component is used in the app.
// fix is to replace any router stuff with click handlers and pass in the handlers as props from the parent component
const router = useRouter()

type EnvironmentValue = 'optional' | 'required' | 'unsupported' | 'unknown'

const TYPES_WITH_ENVS = ['mod', 'modpack'] as const
const VERSION_QUICK_COUNT = 8
const VERSION_MIN_HIDDEN_COUNT = 3

const props = defineProps<{
	project: {
		actualProjectType: string
		project_type: string
		loaders: string[]
		client_side: EnvironmentValue
		server_side: EnvironmentValue
		// eslint-disable-next-line @typescript-eslint/no-explicit-any
		versions: any[]
	}
	tags: {
		gameVersions: GameVersionTag[]
		loaders: PlatformTag[]
	}
	projectV3?: Labrinth.Projects.v3.Project
	variant?: ProjectSidebarVariant
}>()

const browse = computed(() => props.variant === 'browse')

const displayVersions = computed<string[]>(() =>
	getVersionsToDisplay(props.project, props.tags.gameVersions),
)
const versionsCollapsible = computed(
	() => displayVersions.value.length - VERSION_QUICK_COUNT >= VERSION_MIN_HIDDEN_COUNT,
)
const pinnedVersions = computed(() =>
	versionsCollapsible.value
		? displayVersions.value.slice(0, VERSION_QUICK_COUNT)
		: displayVersions.value,
)
const extraVersions = computed(() =>
	versionsCollapsible.value ? displayVersions.value.slice(VERSION_QUICK_COUNT) : [],
)

const legacyEnvironmentTags = computed(() => {
	const { project_type: type, client_side: client, server_side: server } = props.project
	if (type !== 'mod' && type !== 'modpack') return []
	if (client === server && (client === 'unsupported' || client === 'unknown')) return []

	const bothOptional = client === 'optional' && server === 'optional'
	const tags: { icon: Component; label: string }[] = []
	if ((client === 'required' && server !== 'required') || bothOptional) {
		tags.push({ icon: ClientIcon, label: 'Client-side' })
	}
	if ((server === 'required' && client !== 'required') || bothOptional) {
		tags.push({ icon: ServerIcon, label: 'Server-side' })
	}
	if (![client, server].some((side) => side === 'unsupported' || side === 'unknown')) {
		tags.push({ icon: MonitorSmartphoneIcon, label: 'Client and server' })
	}
	return tags
})

const noModpackLoader = computed(
	() =>
		(props.projectV3?.project_types.includes('modpack') &&
			props.projectV3?.mrpack_loaders?.length === 1 &&
			props.projectV3?.mrpack_loaders?.[0] === 'minecraft') ||
		props.projectV3?.mrpack_loaders?.length === 0,
)

const environments = computed(() => props.projectV3?.environment ?? [])

const showEnvironments = computed(
	() =>
		TYPES_WITH_ENVS.some((type) => props.projectV3?.project_types.includes(type)) &&
		environments.value.some((environment) => environment !== 'unknown'),
)

const messages = projectCompatibilityMessages
</script>
