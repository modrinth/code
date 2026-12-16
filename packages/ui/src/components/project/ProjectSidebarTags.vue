<template>
	<div v-if="allTags.length > 0" class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">{{ formatMessage(messages.title) }}</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
			{{ formatMessage(messages.title) }}
		</h2>
		<div v-if="browse" class="flex flex-wrap gap-1.5">
			<Chip v-for="tag in allTags" :key="tag" :icon="tagIcon(tag)">
				<FormattedTag :tag="tag" />
			</Chip>
		</div>
		<div v-else class="flex flex-wrap gap-1">
			<TagItem
				v-for="tag in allTags"
				:key="tag"
				:action="props.project.actualProjectType ? () => handleClickTag(tag) : undefined"
			>
				<FormattedTag :tag="tag" />
			</TagItem>
		</div>
	</div>
</template>
<script setup lang="ts">
import { getCategoryIcon, SERVER_CATEGORY_ICON_MAP } from '@modrinth/assets'
import { computed } from 'vue'
import { useRouter } from 'vue-router'

import { defineMessages, useVIntl } from '../../composables'
import Chip from '../base/Chip.vue'
import FormattedTag from '../base/FormattedTag.vue'
import TagItem from '../base/TagItem.vue'
import { type ProjectSidebarVariant, SIDEBAR_HEADING_CLASS } from './sidebar-variant'

const router = useRouter()

const handleClickTag = (tag: string) => {
	if (!props.project.actualProjectType) return

	const projectType =
		props.project.actualProjectType === 'minecraft_java_server'
			? 'server'
			: props.project.actualProjectType

	const params = projectType === 'server' ? `sc=${tag}` : `f=categories:${tag}`

	router.push(`/discover/${projectType}?${params}`)
}

const props = defineProps<{
	project: {
		categories: string[]
		additional_categories: string[]
		actualProjectType?: string
	}
	variant?: ProjectSidebarVariant
}>()

const browse = computed(() => props.variant === 'browse')

function tagIcon(tag: string) {
	return getCategoryIcon(SERVER_CATEGORY_ICON_MAP[tag] ?? tag)
}

const { formatMessage } = useVIntl()

const messages = defineMessages({
	title: {
		id: 'project.about.tags.title',
		defaultMessage: 'Tags',
	},
})

const allTags = computed(() => [
	...props.project.categories,
	...props.project.additional_categories,
])
</script>
