<script setup lang="ts">
import { computed } from 'vue'

import DragPreviewStack from '#ui/components/base/DragPreviewStack.vue'

import type { ContentTableItem } from '../../types'
import ContentItemSummary from '../ContentItemSummary.vue'
import { ROW_GATHER_DURATION } from './types'

const props = withDefaults(
	defineProps<{
		row: ContentTableItem
		count?: number
	}>(),
	{ count: 1 },
)

const owner = computed(() =>
	props.row.owner ? { ...props.row.owner, link: undefined } : undefined,
)
const source = computed(() =>
	props.row.source ? { ...props.row.source, link: undefined } : undefined,
)
</script>

<template>
	<DragPreviewStack
		:count="count"
		:duration="ROW_GATHER_DURATION"
		class="w-[34rem] max-w-[calc(100vw-2rem)]"
	>
		<div
			class="relative grid grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] items-center gap-x-4 rounded-2xl border border-surface-5 bg-surface-2 px-3 py-3 opacity-95 shadow-lg"
		>
			<ContentItemSummary
				:project="row.project"
				:version="row.version"
				:show-version="false"
				:owner="owner"
				:source="source"
				:external="row.external"
				:external-file="row.externalFile"
				:override-file="row.overrideFile"
				:client-warning="row.clientWarning"
				:embedded-icon="row.embeddedIcon"
				:dimmed="row.enabled === false"
			/>
			<div
				class="flex min-w-0 flex-col gap-0.5"
				:class="{ 'opacity-50 grayscale': row.enabled === false }"
			>
				<template v-if="row.version">
					<span
						v-if="row.version.version_number"
						class="min-w-0 truncate font-semibold leading-6 text-contrast"
					>
						{{ row.version.version_number }}
					</span>
					<span class="min-w-0 truncate leading-6 text-secondary">
						{{ row.version.file_name }}
					</span>
				</template>
			</div>
		</div>
	</DragPreviewStack>
</template>
