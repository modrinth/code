<template>
	<div class="flex min-w-0 flex-col gap-4">
		<NuxtLink
			:to="{ path: '/moderation/project-flag', query: { tab: 'runs' } }"
			class="inline-flex w-fit items-center gap-1 text-sm text-link hover:underline"
		>
			<ChevronLeftIcon class="size-4" /> All runs
		</NuxtLink>
		<p v-if="loaded" class="m-0 text-secondary">
			{{ loaded.filename }} · Run {{ loaded.id }} · {{ loaded.local.results.length }} projects
		</p>
		<RunResults
			v-if="loaded"
			:key="loaded.previewId"
			:run="{ id: loaded.previewId, status: 'completed' }"
			:local="loaded.local"
			:labels="loaded.labels"
			imported
			:tab="tab"
			:project-id="projectId"
			:project-ids="focus?.ids"
			@change-tab="showTab"
			@select-project="projectId = $event"
		>
			<template #default="{ tuningRun, outcomes }">
				<ReviewAccuracy
					v-if="loaded.labels.size"
					class="!mb-4"
					:labels="loaded.labels"
					:outcomes="outcomes"
					@show-projects="showProjects"
				/>
				<p v-if="!tuningRun" class="m-0 mb-4 text-sm text-secondary">
					This run contains no recorded tuning candidates.
				</p>
				<div
					v-if="focus"
					class="mb-4 flex flex-wrap items-center gap-2 rounded-xl bg-surface-3 px-3 py-2 text-sm"
				>
					Projects tab shows {{ focus.label.toLowerCase() }} ({{
						focus.ids.size.toLocaleString('en-US')
					}})
					<button type="button" class="text-link hover:underline" @click="focus = undefined">
						Show all projects
					</button>
				</div>
			</template>
		</RunResults>
	</div>
</template>

<script setup lang="ts">
import { ChevronLeftIcon } from '@modrinth/assets'

import { openedLocalRun } from '~/components/ui/moderation/project-flag/local-run'
import ReviewAccuracy from '~/components/ui/moderation/project-flag/review-accuracy.vue'
import type { RunResultsTab } from '~/components/ui/moderation/project-flag/run-results/context'
import RunResults from '~/components/ui/moderation/project-flag/run-results/index.vue'

useHead({ title: 'Local project flag run - Modrinth' })

const loaded = openedLocalRun
const tab = ref<RunResultsTab>('projects')
const projectId = ref<string>()
const focus = shallowRef<{ ids: ReadonlySet<string>; label: string }>()

onMounted(() => {
	if (!loaded.value) navigateTo({ path: '/moderation/project-flag', query: { tab: 'runs' } })
})

watch(loaded, () => {
	tab.value = 'projects'
	projectId.value = undefined
	focus.value = undefined
})

function showProjects(ids: string[], label: string) {
	focus.value = { ids: new Set(ids), label }
	showTab('projects')
}

function showTab(value: RunResultsTab) {
	tab.value = value
	projectId.value = undefined
}
</script>
