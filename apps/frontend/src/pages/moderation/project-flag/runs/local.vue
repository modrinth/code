<template>
	<div class="flex min-w-0 flex-col gap-4">
		<NuxtLink
			:to="runsList"
			class="inline-flex w-fit items-center gap-1 text-sm text-link hover:underline"
		>
			<ChevronLeftIcon class="size-4" /> All runs
		</NuxtLink>
		<p v-if="isPending" role="status" class="universal-card m-0 flex items-center gap-2">
			<LoaderCircleIcon class="size-4 animate-spin" aria-hidden="true" />
			Loading local run…
		</p>
		<div v-else-if="isError" role="alert" class="universal-card flex flex-col items-start gap-3">
			<p class="m-0">Could not read this local run: {{ error?.message }}</p>
			<Button @click="refetch()">Try again</Button>
		</div>
		<p v-else-if="!loaded" class="universal-card m-0 text-secondary">
			This local run is not saved in this browser. Open the run file again from
			<NuxtLink :to="runsList" class="text-link hover:underline">all runs</NuxtLink>.
		</p>
		<template v-else>
			<div class="flex flex-wrap items-center gap-2 text-secondary">
				<TagItem
					v-tooltip="'Opened from a run file and saved only in this browser'"
					tabindex="0"
					class="!bg-highlight-blue !text-blue"
				>
					<MonitorIcon aria-hidden="true" /> Local file
				</TagItem>
				<span class="break-all font-medium text-contrast">{{ loaded.filename }}</span>
				<span aria-hidden="true">·</span>
				<span class="break-all">Run {{ loaded.id }}</span>
				<span aria-hidden="true">·</span>
				<span>{{ plural(loaded.local.results.length, 'project') }}</span>
			</div>
			<RunResults
				:key="loaded.localId"
				:run="{ id: `local-${loaded.localId}`, status: 'completed' }"
				:local="loaded.local"
				:labels="loaded.labels"
				imported
				:tab="tab"
				:project-id="projectId"
				:project-ids="focus?.ids"
				@change-tab="showTab"
				@select-project="selectProject"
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
		</template>
	</div>
</template>

<script setup lang="ts">
import { ChevronLeftIcon, LoaderCircleIcon, MonitorIcon } from '@modrinth/assets'
import { Button, TagItem, useLoadingBarToken } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import { localRunOptions } from '~/components/ui/moderation/project-flag/local-run'
import ReviewAccuracy from '~/components/ui/moderation/project-flag/review-accuracy.vue'
import {
	plural,
	type RunResultsTab,
} from '~/components/ui/moderation/project-flag/run-results/context'
import RunResults from '~/components/ui/moderation/project-flag/run-results/index.vue'
import { withoutFilterQuery } from '~/components/ui/moderation/project-flag/run-results/project-filters'

useHead({ title: 'Local project flag run - Modrinth' })

const route = useRoute()
const router = useRouter()
const runsList = { path: '/moderation/project-flag', query: { tab: 'runs' } }
const resultTabs: RunResultsTab[] = ['projects', 'rules', 'flags', 'issues', 'errors']

const localId = computed(() => (typeof route.query.run === 'string' ? route.query.run : ''))
const {
	data: loaded,
	isPending: loadPending,
	isError,
	error,
	refetch,
} = useQuery(
	computed(() => ({
		...localRunOptions(localId.value),
		enabled: import.meta.client && !!localId.value,
	})),
)
const isPending = computed(() => !!localId.value && loadPending.value)
useLoadingBarToken(isPending)

const tab = computed(() =>
	typeof route.query.tab === 'string' && resultTabs.includes(route.query.tab as RunResultsTab)
		? (route.query.tab as RunResultsTab)
		: 'projects',
)
const projectId = computed(() =>
	typeof route.query.project === 'string' ? route.query.project : undefined,
)
const focus = shallowRef<{ ids: ReadonlySet<string>; label: string }>()

watch(localId, () => (focus.value = undefined))

function showProjects(ids: string[], label: string) {
	focus.value = { ids: new Set(ids), label }
	showTab('projects')
}

function showTab(value: RunResultsTab) {
	return router.replace({
		query: { ...withoutFilterQuery(route.query), tab: value, project: undefined },
		hash: route.hash,
	})
}

function selectProject(id: string | undefined) {
	return router.replace({ query: { ...route.query, project: id }, hash: route.hash })
}
</script>
