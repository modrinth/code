<template>
	<div class="flex items-center gap-3 py-2">
		<Avatar :src="project.icon_url" size="2.5rem" class="shrink-0 !shadow-none" />
		<div class="flex min-w-0 flex-col gap-1">
			<div ref="nameEl" v-tooltip="truncatedTooltip(nameEl, project.name)" class="truncate">
				<NuxtLink
					:to="`/project/${project.slug || project.id}`"
					target="_blank"
					class="font-semibold text-contrast hover:underline"
				>
					{{ project.name }}
				</NuxtLink>
			</div>
			<div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-secondary">
				<div v-if="project.ownership" ref="ownerRow" class="flex flex-wrap items-center gap-2">
					<NuxtLink
						:to="`/${project.ownership.kind}/${project.ownership.id}`"
						target="_blank"
						class="flex items-center gap-1 hover:underline"
					>
						<Avatar
							:src="project.ownership.icon_url"
							size="1.25rem"
							:circle="project.ownership.kind === 'user'"
							class="border border-surface-5 bg-surface-4 !shadow-none"
						/>
						{{ project.ownership.name }}
					</NuxtLink>
					<CreatorStatusStats
						v-if="ownerStatsRequested"
						:id="project.ownership.id"
						:kind="project.ownership.kind"
						:active="ownerRowVisible"
						class="!mt-0"
					/>
				</div>
				<span v-if="showExternalDependencies">
					{{ project.external_dependencies_count }} external
					{{ project.external_dependencies_count === 1 ? 'dependency' : 'dependencies' }}
				</span>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { Avatar, truncatedTooltip } from '@modrinth/ui'
import { useIntersectionObserver } from '@vueuse/core'
import { computed, ref, shallowRef, useTemplateRef } from 'vue'

import CreatorStatusStats from '~/components/CreatorStatusStats.vue'

defineProps<{
	project: Labrinth.Moderation.Internal.QueueProject
	showExternalDependencies: boolean
}>()

const nameEl = useTemplateRef<HTMLDivElement>('nameEl')
const ownerRow = useTemplateRef<HTMLDivElement>('ownerRow')
const ownerStatsRequested = ref(false)
const visibleOwnerRow = shallowRef<Element | null>(null)
const ownerRowVisible = computed(() => !!ownerRow.value && ownerRow.value === visibleOwnerRow.value)
useIntersectionObserver(ownerRow, (entries) => {
	const entry = entries.at(-1)
	if (!entry || entry.target !== ownerRow.value) return
	visibleOwnerRow.value = entry.isIntersecting ? entry.target : null
	if (entry.isIntersecting) ownerStatsRequested.value = true
})
</script>
