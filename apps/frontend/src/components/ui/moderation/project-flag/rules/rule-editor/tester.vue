<template>
	<section
		class="flex h-[22rem] min-w-0 shrink-0 flex-col border-0 border-t border-solid border-surface-4 bg-surface-2"
		aria-label="Test projects"
	>
		<header class="flex items-center gap-2 px-3 pb-0 pt-0.5">
			<h2 class="m-0 text-sm font-semibold text-contrast">Test projects</h2>
			<span class="rounded-full bg-surface-4 px-2 text-xs text-secondary">{{
				projectIds.length
			}}</span>
			<span v-if="data" class="text-xs text-secondary">Last run: {{ data.elapsedMs }} ms</span>
			<span
				v-tooltip="runDisabledReason ?? 'Run all tests (Cmd/Ctrl+Enter)'"
				class="ml-auto inline-flex rounded-xl"
			>
				<Button
					type="colored"
					color="brand"
					size="sm"
					:disabled="Boolean(runDisabledReason)"
					:class="{ 'pointer-events-none': runDisabledReason }"
					:loading="isPending"
					@click="evaluate"
				>
					<PlayIcon aria-hidden="true" />
					{{ isPending ? 'Running…' : 'Run all' }}
				</Button>
			</span>
		</header>

		<div class="test-panes grid min-h-0 flex-1" :style="testPanesStyle">
			<div
				class="flex min-h-0 min-w-0 flex-col gap-2 border-0 border-solid border-surface-4 p-2 max-[420px]:border-b"
			>
				<TestProjectListPicker :project-lists="projectLists" :disabled="disabled" />
				<ul class="m-0 flex min-h-0 list-none flex-col gap-1 overflow-y-auto p-0">
					<li
						v-for="id in projectIds"
						:key="id"
						class="flex min-w-0 items-center rounded-lg pr-1 hover:bg-surface-3"
						:class="activeId === id ? 'bg-surface-3 text-contrast' : 'text-primary'"
					>
						<button
							type="button"
							class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-lg border-0 bg-transparent p-2 text-left text-sm text-inherit"
							:aria-pressed="activeId === id"
							:aria-label="`${projectName(id)}, ${status(id).label}`"
							@click="activeId = id"
						>
							<Avatar :src="projects.get(id)?.icon_url ?? undefined" size="1.5rem" no-shadow />
							<span class="min-w-0 flex-1 truncate">{{ projectName(id) }}</span>
							<span class="max-w-[55%] shrink-0 text-right text-xs" :class="status(id).color">{{
								status(id).label
							}}</span>
						</button>
					</li>
				</ul>
			</div>

			<PanelDivider
				v-model="savedProjectListWidth"
				class="max-[420px]:hidden"
				label="Resize test project list width"
				side="left"
				width-property="--project-list-width"
				responsive
				:min="144"
				:reserve="176"
			/>
			<section
				v-if="activeId"
				:aria-label="`Results for ${projectName(activeId)}`"
				class="flex min-h-0 min-w-0 flex-col"
			>
				<div class="flex flex-wrap items-center gap-2 px-3 pt-2">
					<Avatar :src="projects.get(activeId)?.icon_url ?? undefined" size="1.75rem" no-shadow />
					<h3 class="m-0 min-w-0 truncate text-sm font-semibold text-contrast">
						<NuxtLink
							:to="`/project/${encodeURIComponent(projects.get(activeId)?.slug ?? activeId)}`"
							target="_blank"
							rel="noopener"
							class="text-inherit hover:underline focus-visible:underline"
						>
							{{ projectName(activeId) }}
						</NuxtLink>
					</h3>
					<div class="flex items-center gap-0.5">
						<CopyCode
							v-if="projects.has(activeId)"
							:text="activeId"
							:aria-label="`Copy project ID ${activeId}`"
						/>
						<IconButton
							v-tooltip="setRuleContextLabel"
							type="quiet"
							size="xs"
							circular
							:label="setRuleContextLabel"
							@click="emit('setRuleContext', activeId)"
						>
							<SquareTextIcon aria-hidden="true" />
						</IconButton>
						<IconButton
							v-tooltip="clearScanCacheLabel"
							type="quiet"
							size="xs"
							circular
							:label="clearScanCacheLabel"
							:disabled="isClearingCache || isProjectRunning(activeId)"
							@click="clearScanCache(activeId)"
						>
							<BrushCleaningIcon aria-hidden="true" />
						</IconButton>
					</div>
				</div>
				<p v-if="result?.ai_scan_error" role="status" class="m-0 p-3 text-sm text-orange">
					AI answers may be missing. {{ result.ai_scan_error }}
				</p>
				<RuleResultTabs
					v-model:value="activeView"
					:result="result"
					:error="activeError"
					:running="isProjectRunning(activeId)"
					class="flex-1"
					panel-class="flex-1 overflow-auto p-3"
				/>
			</section>
			<p v-else class="m-0 p-3 text-sm text-secondary">Add projects to test this rule.</p>
		</div>
	</section>
</template>

<script setup lang="ts">
import type {
	EvalProjectFlagRuleRequest,
	ProjectFlagRuleParams,
	ProjectFlagRuleRef,
} from '@modrinth/api-client'
import { BrushCleaningIcon, PlayIcon, SquareTextIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	CopyCode,
	IconButton,
	injectModrinthClient,
	injectNotificationManager,
	type TabsValue,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { useLocalStorage } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

import PanelDivider from '~/components/project-review/tech-review/panel-divider.vue'
import { projectFlagProjectContextQueryKey } from '~/composables/queries/project-flag'

import { candidateResult, wouldFlag } from '../../resolve-checks'
import RuleResultTabs from '../../rule-result-tabs.vue'
import TestProjectListPicker from '../../test-projects/list-picker.vue'
import {
	evaluateTestProjects,
	formatRequestError,
	isEvaluationTimeout,
	testProjectDetailsOptions,
} from '../../test-projects/projects'
import { useTestProjectIds } from '../../test-projects/use-ids'

const setRuleContextLabel = 'Set rule context with this project'
const clearScanCacheLabel = 'Clear AI scan cache for this project'
const emit = defineEmits<{ setRuleContext: [projectId: string] }>()
const props = defineProps<{
	initialProjectId?: string
	params: ProjectFlagRuleParams
	hasUnsavedModules: boolean
	canTest: boolean
	disabled: boolean
	rule?: ProjectFlagRuleRef
}>()
const projectLists = useTestProjectIds(props.initialProjectId)
const { busy: listsBusy, loadError: listsError, selectedListName, projectIds } = projectLists
const savedProjectListWidth = useLocalStorage('moderation-flag-rule-test-list-width', 0)
const testPanesStyle = computed(() => ({
	'--project-list-width': savedProjectListWidth.value
		? `${savedProjectListWidth.value}px`
		: undefined,
}))
const client = injectModrinthClient()
const { addNotification } = injectNotificationManager()
const queryClient = useQueryClient()
const activeProjectId = ref<string>()
watch(selectedListName, () => {
	activeProjectId.value = undefined
})
const activeId = computed({
	get: () =>
		activeProjectId.value && projectIds.value.includes(activeProjectId.value)
			? activeProjectId.value
			: projectIds.value[0],
	set: (id) => {
		activeProjectId.value = id
	},
})
const activeView = ref<TabsValue>('issues')
const { data: projectDetails } = useQuery(
	computed(() => testProjectDetailsOptions(client, projectIds.value)),
)
const projects = computed(
	() => new Map(projectDetails.value?.map((project) => [project.id, project])),
)
function projectName(id: string) {
	return projects.value.get(id)?.title ?? id
}

const { mutate: clearScanCache, isPending: isClearingCache } = useMutation({
	mutationFn: (projectId: string) =>
		client.labrinth.project_flags_internal.clearProjectScanCache(projectId),
	onSuccess: (_, projectId) => {
		void queryClient.invalidateQueries({
			queryKey: [...projectFlagProjectContextQueryKey, projectId],
		})
		addNotification({
			type: 'success',
			title: `Cleared AI scan cache for ${projectName(projectId)}`,
		})
	},
	onError: (error, projectId) =>
		addNotification({
			type: 'error',
			title: `Could not clear AI scan cache for ${projectName(projectId)}`,
			text: formatRequestError(error),
		}),
})

const {
	mutate: run,
	data,
	isPending,
	error,
	variables,
} = useMutation({
	mutationFn: async (request: EvalProjectFlagRuleRequest) => {
		const start = performance.now()
		const evaluation = await evaluateTestProjects(client, request)
		return { ...evaluation, elapsedMs: Math.round(performance.now() - start) }
	},
	retry: false,
	onSuccess: ({ results }) => {
		if (!results.length) return
		const testedProjects = new Set(results.map((result) => result.project_id))
		void queryClient.invalidateQueries({
			queryKey: projectFlagProjectContextQueryKey,
			predicate: ({ queryKey }) => {
				const projectId = queryKey[projectFlagProjectContextQueryKey.length]
				return typeof projectId === 'string' && testedProjects.has(projectId)
			},
		})
	},
})
const requestedProjects = computed(() => new Set(variables.value?.project_ids))
const results = computed(
	() => new Map(data.value?.results.map((result) => [result.project_id, result])),
)
const result = computed(() => (activeId.value ? results.value.get(activeId.value) : undefined))
function projectRequestError(id: string) {
	if (error.value && requestedProjects.value.has(id)) return formatRequestError(error.value)
	return data.value?.requestErrors.get(id)
}

const activeError = computed(() => {
	if (!activeId.value) return undefined
	return projectRequestError(activeId.value) ?? result.value?.error
})
watch([activeId, activeError], ([id, failure], [previousId]) => {
	if (failure) {
		activeView.value = 'error'
	} else if (id !== previousId || activeView.value === 'error') {
		activeView.value = 'issues'
	}
})

function isProjectRunning(id: string) {
	return isPending.value && requestedProjects.value.has(id)
}

function status(id: string) {
	if (isProjectRunning(id)) return { label: 'Running…', color: 'text-secondary' }
	const result = results.value.get(id)
	const failure = projectRequestError(id) ?? result?.error
	if (isEvaluationTimeout(failure)) return { label: 'Timed out', color: 'text-red' }
	if (failure === 'project not found') return { label: 'Not found', color: 'text-orange' }
	if (failure) return { label: 'Error', color: 'text-red' }
	if (!result) return { label: 'Not run', color: 'text-secondary' }
	const count = result.flags.filter(wouldFlag).length
	const flags = `${count} ${count === 1 ? 'flag' : 'flags'}`
	if (result.flags.some((flag) => candidateResult(flag) !== undefined)) {
		const candidates = result.flags.length
		return {
			label: `${flags} · ${candidates} ${candidates === 1 ? 'candidate' : 'candidates'}`,
			color: count ? 'text-red' : 'text-green',
		}
	}
	return count ? { label: flags, color: 'text-red' } : { label: 'Not flagged', color: 'text-green' }
}

const runDisabledReason = computed(() => {
	if (isClearingCache.value) return 'Wait for the AI scan cache to clear.'
	if (isPending.value) return 'A test is running.'
	if (listsError.value) return listsError.value
	if (listsBusy.value) return 'Wait for the project list.'
	if (!projectIds.value.length) return 'Add a project to test.'
	if (props.disabled) return 'Wait for the save to finish.'
	if (props.hasUnsavedModules) return 'Save or discard module changes before testing.'
	if (!props.canTest) return 'Fix rule errors before testing.'
	return undefined
})

function evaluate() {
	if (runDisabledReason.value) return
	run({ project_ids: [...projectIds.value], params: props.params, rule: props.rule })
}

defineExpose({ evaluate })
</script>

<style scoped>
.test-panes {
	grid-template-columns:
		clamp(
			144px,
			var(--project-list-width-drag, var(--project-list-width, 33.333%)),
			calc(100% - 184px)
		)
		8px minmax(0, 1fr);
}

@media (max-width: 420px) {
	.test-panes {
		grid-template-columns: minmax(0, 1fr);
		grid-template-rows: minmax(0, 2fr) minmax(0, 3fr);
	}
}
</style>
