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
			imported
			:category="category"
			:project-id="projectId"
			:project-ids="focus?.ids"
			@change-category="showCategory"
			@select-project="projectId = $event"
		>
			<template #default="{ tuningRun, previewOutcomes, previewResults }">
				<ReviewAccuracy
					v-if="tuningRun && loaded.labels.size"
					:labels="loaded.labels"
					:outcomes="previewOutcomes"
					@show-projects="showProjects"
				/>
				<RecordedIssues
					v-if="loaded.labels.size"
					:labels="loaded.labels"
					:outcomes="previewOutcomes"
					:results="previewResults ?? loaded.local.results"
				/>
				<div
					v-if="focus"
					class="flex flex-wrap items-center gap-2 rounded-xl bg-surface-3 px-3 py-2 text-sm"
				>
					Showing {{ focus.label.toLowerCase() }} ({{ focus.ids.size.toLocaleString('en-US') }})
					<button type="button" class="text-link hover:underline" @click="focus = undefined">
						Show all projects
					</button>
				</div>
				<p v-if="!tuningRun" class="text-sm text-secondary">
					This run contains no recorded tuning candidates.
				</p>
			</template>
			<template #review="{ projectId: selected }">
				<div v-if="selected && loaded.labels.has(selected)" class="universal-card text-sm">
					<div class="flex flex-wrap items-center gap-2">
						<strong>Recorded review</strong>
						<OutcomeBadge :outcome="loaded.labels.get(selected)!.review_outcome" />
					</div>
					<div>Issues · {{ issueText(selected) }}</div>
				</div>
			</template>
		</RunResults>
	</div>
</template>

<script setup lang="ts">
import { ChevronLeftIcon } from '@modrinth/assets'

import { openedLocalRun } from '~/components/ui/moderation/project-flag/local-run'
import OutcomeBadge from '~/components/ui/moderation/project-flag/outcome-badge.vue'
import RecordedIssues from '~/components/ui/moderation/project-flag/recorded-issues.vue'
import ReviewAccuracy from '~/components/ui/moderation/project-flag/review-accuracy.vue'
import RunResults from '~/components/ui/moderation/project-flag/run-results/index.vue'

useHead({ title: 'Local project flag run - Modrinth' })

const loaded = openedLocalRun
const category = ref<InstanceType<typeof RunResults>['$props']['category']>('all')
const projectId = ref<string>()
const focus = shallowRef<{ ids: ReadonlySet<string>; label: string }>()

onMounted(() => {
	if (!loaded.value) navigateTo({ path: '/moderation/project-flag', query: { tab: 'runs' } })
})

watch(loaded, () => {
	category.value = 'all'
	projectId.value = undefined
	focus.value = undefined
})

function showProjects(ids: string[], label: string) {
	focus.value = { ids: new Set(ids), label }
	showCategory('all')
}

function showCategory(value: typeof category.value) {
	category.value = value
	projectId.value = undefined
}

function issueText(id: string) {
	const issues = loaded.value?.labels.get(id)?.issue_ids
	return issues ? issues.join(', ') || 'None recorded' : 'Unavailable'
}
</script>
