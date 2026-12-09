<template>
	<header
		class="sticky top-0 z-10 flex min-w-0 items-center gap-3 border-0 border-b border-solid border-surface-4 bg-surface-1 py-2"
	>
		<Avatar :src="result.project.icon_url" size="2.5rem" no-shadow class="rounded-lg" />
		<div class="flex min-w-0 flex-1 items-center gap-2">
			<NuxtLink
				:to="`/project/${encodeURIComponent(result.project.slug ?? result.project.id)}`"
				target="_blank"
				class="min-w-0 text-base font-semibold text-contrast hover:underline"
			>
				<span
					ref="projectTitle"
					v-tooltip="truncatedTooltip(projectTitle, result.project.title)"
					class="block truncate"
				>
					{{ result.project.title }}
				</span>
			</NuxtLink>
			<TagItem
				v-if="flagCount > 0"
				v-tooltip="`${flagCount} ${flagCount === 1 ? 'flag' : 'flags'}`"
				class="shrink-0"
				style="--_color: var(--color-purple)"
			>
				<TagCategoryFlagIcon aria-hidden="true" />
				{{ flagCount }}<span class="sr-only"> flags</span>
			</TagItem>
			<TagItem
				v-if="errorCount > 0"
				v-tooltip="`${errorCount} scan ${errorCount === 1 ? 'error' : 'errors'}`"
				class="shrink-0"
				style="--_color: var(--color-red)"
			>
				<XIcon aria-hidden="true" />
				{{ errorCount }}<span class="sr-only"> scan errors</span>
			</TagItem>
		</div>
		<div class="flex shrink-0 items-center gap-1">
			<span v-if="position" class="mr-1 text-sm text-secondary">
				{{ position.index.toLocaleString('en-US') }} of {{ position.total.toLocaleString('en-US') }}
			</span>
			<IconButton
				v-tooltip="'Previous project (K)'"
				label="Previous project"
				aria-keyshortcuts="k"
				type="quiet"
				size="sm"
				:disabled="!canGoPrevious"
				@click="emit('previous')"
			>
				<ChevronUpIcon aria-hidden="true" />
			</IconButton>
			<IconButton
				v-tooltip="'Next project (J)'"
				label="Next project"
				aria-keyshortcuts="j"
				type="quiet"
				size="sm"
				:disabled="!canGoNext"
				@click="emit('next')"
			>
				<ChevronDownIcon aria-hidden="true" />
			</IconButton>
		</div>
	</header>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { ChevronDownIcon, ChevronUpIcon, TagCategoryFlagIcon, XIcon } from '@modrinth/assets'
import { Avatar, IconButton, TagItem, truncatedTooltip } from '@modrinth/ui'
import { computed, useTemplateRef } from 'vue'

import { resultErrorCount } from '../run-format'

const props = defineProps<{
	result: ProjectFlagRunResult
	position?: { index: number; total: number }
	canGoPrevious: boolean
	canGoNext: boolean
}>()
const emit = defineEmits<{ previous: []; next: [] }>()
const projectTitle = useTemplateRef<HTMLElement>('projectTitle')
const flagCount = computed(() => props.result.num_flags)
const errorCount = computed(() => resultErrorCount(props.result))
</script>
