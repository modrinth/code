<template>
	<div class="flex min-w-0 flex-col gap-4">
		<template v-if="selectedRun">
			<Button type="quiet" size="sm" class="self-start" @click="closeResults">
				<ChevronLeftIcon aria-hidden="true" />
				All batch tests
			</Button>
			<RunResults
				v-slot="{ approvedCount, flaggedCount, withheldCount }"
				:key="selectedRun.id"
				:run="selectedRun"
				:local="selectedRun.local"
				:category="category"
				:project-id="selectedProjectId"
				:total-rules="selectedRun.status === 'completed' ? undefined : selectedRun.ruleCount"
				@change-category="showCategory"
				@select-project="selectedProjectId = $event"
			>
				<header class="universal-card !mb-4 flex min-w-0 flex-col gap-2">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<h2 class="m-0 break-all text-xl font-semibold text-contrast">
							{{ selectedRun.listName }}
						</h2>
						<div class="flex flex-wrap items-center gap-2">
							<RunCountBadges
								:run="selectedRun"
								:approved-count="approvedCount"
								:flagged-count="flaggedCount"
								:withheld-count="withheldCount"
							/>
							<TeleportOverflowMenu
								type="quiet"
								label="Batch test options"
								tooltip="Batch test options"
								:options="runOptions(selectedRun)"
							>
								<MoreHorizontalIcon aria-hidden="true" />
							</TeleportOverflowMenu>
						</div>
					</div>
					<p class="m-0 text-sm text-secondary">
						<time :datetime="selectedRun.started_at">{{
							formatDate(selectedRun.started_at, true)
						}}</time>
						·
						{{ formatCount(selectedRun.projectCount ?? selectedRun.num_scanned, 'project') }} ·
						{{ formatCount(selectedRun.ruleCount, 'rule') }}
						<template v-if="selectedRun.status === 'completed'">
							· {{ formatDuration(selectedRun.started_at, selectedRun.completed_at) }}
						</template>
						<template v-else-if="selectedRun.status === 'canceled'"> · Canceled </template>
					</p>
					<template v-if="selectedLiveRun">
						<ProgressBar
							:progress="selectedLiveRun.progress.completed"
							:max="selectedLiveRun.progress.total"
							:color="selectedLiveRun.status === 'failed' ? 'red' : 'brand'"
							label="Rule checks"
							label-class="text-sm font-medium text-contrast"
							full-width
							show-progress
						>
							<template v-if="selectedLiveRun.status === 'failed'" #progress-icon
								><span
							/></template>
						</ProgressBar>
						<div class="flex flex-wrap justify-between gap-2 text-sm text-secondary">
							<span>{{ selectedLiveRun.progress.completed.toLocaleString('en-US') }} complete</span>
							<span class="flex flex-wrap items-center gap-x-2 gap-y-1">
								<span v-if="timeLeftLabel">{{ timeLeftLabel }}</span>
								<span v-if="timeLeftLabel" aria-hidden="true">·</span>
								<span>{{ checksLeft.toLocaleString('en-US') }} left</span>
							</span>
						</div>
						<p v-if="selectedLiveRun.error" role="alert" class="m-0 text-sm text-red">
							{{ selectedLiveRun.error }}
						</p>
						<p
							v-else-if="selectedLiveRun.canceling"
							role="status"
							class="m-0 text-sm text-secondary"
						>
							Canceling batch test…
						</p>
						<p
							v-else-if="selectedLiveRun.progress.completed === selectedLiveRun.progress.total"
							role="status"
							class="m-0 text-sm text-secondary"
						>
							Saving results…
						</p>
					</template>
				</header>
			</RunResults>
		</template>
		<template v-else>
			<section class="flex min-w-0 flex-col gap-2" aria-label="Batch test history">
				<div class="flex flex-wrap items-center justify-between gap-3">
					<h2 class="m-0 text-lg font-semibold text-contrast">Batch test history</h2>
					<Button
						type="colored"
						color="brand"
						aria-haspopup="dialog"
						:disabled="!accountId || running"
						@click="startModal?.show($event)"
					>
						<PlayIcon aria-hidden="true" />
						Start batch test
					</Button>
				</div>
				<div v-if="historyError" role="alert" class="flex flex-wrap items-center gap-2">
					<span>Could not load batch tests from this browser.</span>
					<Button size="sm" @click="refetchHistory()">Try again</Button>
				</div>
				<p v-else-if="historyPending" role="status" class="m-0 text-sm text-secondary">
					Loading batch tests…
				</p>
				<p v-else-if="!runs.length" class="m-0 text-sm text-secondary">
					Completed batch tests will appear here.
				</p>
				<ul v-if="runs.length" class="m-0 flex list-none flex-col gap-3 p-0">
					<RunHistoryCard v-for="run in runs" :key="run.id" @open="openResults(run)">
						<template #heading>
							<button
								type="button"
								:aria-label="`View batch test for ${run.listName} from ${formatDate(run.started_at, true)}`"
								class="cursor-pointer rounded-md border-0 bg-transparent p-0 text-left text-contrast focus-visible:outline focus-visible:outline-2 focus-visible:outline-brand"
								@click.stop="openResults(run)"
							>
								<time
									v-tooltip="formatDate(run.started_at, true)"
									:datetime="run.started_at"
									class="text-lg font-semibold"
								>
									{{ formatDate(run.started_at) }}
								</time>
							</button>
							<ScanBadge
								:run="scanBadgeRun(run)"
								:checks="'progress' in run ? run.progress : undefined"
								:canceling="'progress' in run && run.canceling"
							/>
						</template>
						<template #counts>
							<RunCountBadges
								:run="run"
								:approved-count="run.approvedCount"
								:withheld-count="
									run.local.results.filter((row) => row.proposed_review_outcome === 'withheld')
										.length
								"
							/>
						</template>
						<template #actions>
							<TeleportOverflowMenu
								type="quiet"
								:label="`Options for batch test ${run.listName}`"
								tooltip="Batch test options"
								:options="runOptions(run)"
							>
								<MoreHorizontalIcon aria-hidden="true" />
							</TeleportOverflowMenu>
						</template>

						<template v-if="starter">
							<span>Started by</span>
							<NuxtLink
								:to="`/user/${starter.id}`"
								class="ml-0.5 inline-flex min-w-0 items-center gap-2 font-medium text-contrast hover:underline"
								@click.stop
							>
								<Avatar :src="starter.avatar_url" size="1.5rem" circle no-shadow />
								<span class="break-all">{{ starter.username }}</span>
							</NuxtLink>
						</template>
						<time v-tooltip="formatDate(run.started_at, true)" :datetime="run.started_at">
							{{ formatRelativeTime(run.started_at) }}
						</time>
						<span class="min-w-0 break-words">· {{ run.listName }}</span>
						<span>· {{ formatCount(run.projectCount ?? run.num_scanned, 'project') }}</span>
						<span>· {{ formatCount(run.ruleCount, 'rule') }}</span>
					</RunHistoryCard>
				</ul>
			</section>
		</template>
		<NewModal ref="startModal" header="Start batch test" width="100%" max-width="35rem" scrollable>
			<div class="flex min-w-0 flex-col gap-4">
				<Tabs
					v-model:value="startMode"
					:tabs="startTabs"
					:disabled="running"
					aria-label="Projects to test"
					wrap
				/>
				<div
					v-show="startMode === 'ids'"
					class="flex min-w-0 flex-col gap-2"
					role="tabpanel"
					aria-label="Project IDs"
				>
					<ProjectIdsInput
						v-model="directProjectIds"
						v-model:input="projectIdsInput"
						:disabled="running"
						preview-description="Preview the IDs that will be scanned."
					/>
					<p v-if="invalidDirectIds" role="alert" class="m-0 text-sm text-red">
						Enter valid project IDs.
					</p>
				</div>
				<div
					v-show="startMode === 'lists'"
					class="flex flex-wrap items-start gap-3"
					role="tabpanel"
					aria-label="Project ID lists"
				>
					<div class="min-w-0 flex-1 basis-56">
						<TestProjectListPicker :project-lists="projectLists" :disabled="running" />
					</div>
					<span v-if="!listsBusy && !listsError" class="self-center text-sm text-secondary">
						{{ formatCount(projectIds.length, 'project') }}
					</span>
				</div>
				<p v-if="rulesPending" role="status" class="m-0 text-sm text-secondary">
					Loading flag rules…
				</p>
				<div v-else-if="rulesError" role="alert" class="flex flex-wrap items-center gap-2">
					<span>Could not load flag rules.</span>
					<Button size="sm" @click="refetchRules()">Try again</Button>
				</div>
				<p v-else-if="!enabledRules.length" class="m-0 text-sm text-secondary">
					Enable a flag rule to run a batch test.
				</p>
				<p
					v-else-if="startMode === 'lists' && !listsBusy && !listsError && !projectIds.length"
					class="m-0 text-sm text-secondary"
				>
					Add projects to the list to test {{ formatCount(enabledRules.length, 'enabled rule') }}.
				</p>
				<p v-else class="m-0 text-sm text-secondary">
					{{ formatCount(enabledRules.length, 'enabled rule') }}
				</p>
			</div>
			<template #actions>
				<div class="flex flex-wrap justify-end gap-2">
					<Button @click="startModal?.hide()">Cancel</Button>
					<Button type="colored" color="brand" :disabled="!canRun" @click="startTest">
						<PlayIcon aria-hidden="true" />
						Test enabled rules
					</Button>
				</div>
			</template>
		</NewModal>
		<NewModal
			ref="deleteModal"
			header="Delete batch test data"
			:disable-close="isDeleting"
			:on-after-hide="clearRunToDelete"
		>
			<p v-if="runToDelete" class="m-0 break-words">
				Permanently delete the saved results for “{{ runToDelete.listName }}” from this browser?
			</p>
			<template #actions>
				<div class="flex flex-wrap justify-end gap-2">
					<Button :disabled="isDeleting" @click="deleteModal?.hide()">Cancel</Button>
					<Button
						type="colored"
						color="red"
						:disabled="isDeleting || !runToDelete"
						:loading="isDeleting"
						@click="confirmDelete"
					>
						<TrashIcon aria-hidden="true" />
						Delete batch test data
					</Button>
				</div>
			</template>
		</NewModal>
	</div>
</template>

<script setup lang="ts">
/**
 * When we need to remove the temporary Batch tests feature:
 *
 * 1. Remove the tab, lazy import, and editor back label from src/pages/moderation/project-flag/index.vue.
 * 2. Delete this batch-tests directory. Keep the shared list editor, run cards, and export actions.
 * 3. In src/services/moderation/db.ts, remove the temporary run-history registration and
 *    delete its store in an IndexedDB upgrade. Keep the separate shared project-list database.
 */
import { ChevronLeftIcon, MoreHorizontalIcon, PlayIcon, TrashIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	type ButtonMenuOption,
	injectModrinthClient,
	injectNotificationManager,
	NewModal,
	ProgressBar,
	Tabs,
	type TabsValue,
	TeleportOverflowMenu,
	useRelativeTime,
} from '@modrinth/ui'
import { skipToken, useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'

import ProjectIdsInput from '../../ProjectIdsInput.vue'
import { useRules } from '../rules/use-rules'
import RunCountBadges from '../run-count-badges.vue'
import { useRunDataOptions } from '../run-data-option'
import { formatDate, formatDuration, formatDurationMs } from '../run-format'
import RunHistoryCard from '../run-history-card.vue'
import RunResults from '../run-results/index.vue'
import ScanBadge from '../scan-badge.vue'
import TestProjectListPicker from '../test-project-list-picker.vue'
import { formatRequestError, isProjectId, normalizeProjectId } from '../test-projects'
import { useTestProjectIds } from '../use-test-project-ids'
import {
	cancelFlagBatchTest,
	createFlagBatchTest,
	estimateFlagBatchTimeLeft,
	type FlagBatchRequest,
	type FlagBatchTest,
	type LiveFlagBatchTest,
	runFlagBatchTest,
} from './evaluation'
import { deleteBatchTest, loadBatchTestHistory, saveBatchTest } from './history'

type Category = InstanceType<typeof RunResults>['$props']['category']

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const starter = useAuthState().value.user
const accountId = starter?.id ?? ''
const formatRelativeTime = useRelativeTime({ numeric: 'always' })
const { runDataOption, runProjectIdsOption } = useRunDataOptions()
const startModal = useTemplateRef<InstanceType<typeof NewModal>>('startModal')
const startTabs = [
	{ label: 'Project IDs', value: 'ids' },
	{ label: 'Project ID lists', value: 'lists' },
]
const startMode = ref<TabsValue>('lists')
const projectIdsInput = ref('')
const directProjectIds = ref<string[]>([])
const deleteModal = useTemplateRef<InstanceType<typeof NewModal>>('deleteModal')
const runToDelete = shallowRef<Pick<FlagBatchTest, 'id' | 'listName'>>()
const historyKey = ['moderation', 'project-flag', 'batch-test-history', accountId] as const
const liveRunKey = ['moderation', 'project-flag', 'live-batch-test', accountId] as const
const mutationKey = ['moderation', 'project-flag', 'batch-test', accountId] as const
const projectLists = useTestProjectIds()
const { busy: listsBusy, loadError: listsError, selectedListName, projectIds } = projectLists
const {
	rules,
	isFetching: rulesPending,
	error: rulesError,
	refetch: refetchRules,
} = useRules(() => true)
const enabledRules = computed(() => rules.value.filter((rule) => rule.enabled !== false))
const {
	data: history,
	isPending: historyPending,
	error: historyError,
	refetch: refetchHistory,
} = useQuery({
	queryKey: historyKey,
	queryFn: () => loadBatchTestHistory(accountId),
	enabled: import.meta.client && !!accountId,
	retry: false,
	staleTime: Infinity,
})
const { data: liveRun } = useQuery<LiveFlagBatchTest | null>({
	queryKey: liveRunKey,
	queryFn: skipToken,
	gcTime: Infinity,
})
const running = computed(() => !!liveRun.value && typeof liveRun.value.status === 'object')
const runs = computed(() =>
	[liveRun.value, ...(history.value ?? [])]
		.filter((run) => run != null)
		.sort((a, b) => b.started_at.localeCompare(a.started_at)),
)
const selectedRunId = ref(running.value ? liveRun.value?.id : undefined)
const selectedLiveRun = computed(() =>
	liveRun.value?.id === selectedRunId.value ? (liveRun.value ?? undefined) : undefined,
)
const checksLeft = computed(() => {
	const progress = selectedLiveRun.value?.progress
	return progress ? progress.total - progress.completed : 0
})
const timeLeftLabel = computed(() => {
	const run = selectedLiveRun.value
	if (!run || run.status === 'failed' || run.canceling || !checksLeft.value) return
	const estimate = estimateFlagBatchTimeLeft(run, history.value ?? [])
	if (estimate === undefined) return 'Estimating time…'
	if (estimate < 60_000) return 'Less than a minute remaining'
	return `About ${formatDurationMs(Math.round(estimate / 60_000) * 60_000)} remaining`
})
const selectedRun = computed(
	() => selectedLiveRun.value ?? history.value?.find((run) => run.id === selectedRunId.value),
)
const category = ref<Category>('all')
const selectedProjectId = ref<string>()
const testProjectIds = computed(() => {
	const ids = startMode.value === 'ids' ? directProjectIds.value : projectIds.value
	return [...new Set(ids.map(normalizeProjectId))]
})
const invalidDirectIds = computed(
	() => startMode.value === 'ids' && testProjectIds.value.some((id) => !isProjectId(id)),
)
const canRun = computed(
	() =>
		!!accountId &&
		!historyPending.value &&
		!rulesPending.value &&
		!rulesError.value &&
		(startMode.value === 'ids' || (!listsError.value && !listsBusy.value)) &&
		!invalidDirectIds.value &&
		!running.value &&
		enabledRules.value.length > 0 &&
		testProjectIds.value.length > 0,
)

const test = useMutation({
	mutationKey,
	networkMode: 'always',
	retry: false,
	mutationFn: async (request: FlagBatchRequest) => {
		const run = await runFlagBatchTest(client, request, (snapshot) => {
			queryClient.setQueryData(liveRunKey, snapshot)
		})
		try {
			await saveBatchTest(accountId, run)
		} catch {
			addNotification({
				title: 'Could not save batch test in this browser',
				text: 'The results are available until you reload the page.',
				type: 'error',
			})
		}
		return run
	},
	onSuccess: (run) => {
		queryClient.setQueryData<FlagBatchTest[]>(historyKey, (previous) => [
			...(previous ?? []).filter(({ id }) => id !== run.id),
			run,
		])
		queryClient.setQueryData(liveRunKey, null)
	},
	onError: (error) => {
		queryClient.setQueryData<LiveFlagBatchTest | null>(liveRunKey, (run) =>
			run ? { ...run, status: 'failed', error: formatRequestError(error) } : run,
		)
	},
})

const {
	mutate: deleteRun,
	isPending: isDeleting,
	isSuccess: deleteSucceeded,
} = useMutation({
	mutationFn: (id: string) => deleteBatchTest(accountId, id),
	networkMode: 'always',
	retry: false,
	onSuccess: async (_, id) => {
		await queryClient.cancelQueries({ queryKey: historyKey, exact: true })
		queryClient.setQueryData<FlagBatchTest[]>(historyKey, (runs) =>
			runs?.filter((run) => run.id !== id),
		)
		queryClient.setQueryData<LiveFlagBatchTest | null>(liveRunKey, (run) =>
			run?.id === id ? null : run,
		)
		if (selectedRunId.value === id) closeResults()
		addNotification({ title: 'Batch test data deleted', type: 'success' })
	},
	onError: (error) => {
		addNotification({
			title: 'Could not delete batch test data',
			text: error.message,
			type: 'error',
		})
	},
})
watch(
	deleteSucceeded,
	(success) => {
		if (success) deleteModal.value?.hide()
	},
	{ flush: 'post' },
)

function confirmDelete() {
	if (runToDelete.value && !isDeleting.value) deleteRun(runToDelete.value.id)
}

function clearRunToDelete() {
	runToDelete.value = undefined
}

function startTest() {
	if (!canRun.value || !startModal.value?.hide()) return
	const ids = testProjectIds.value
	const rules = enabledRules.value
	const listName = startMode.value === 'ids' ? 'Project IDs' : selectedListName.value
	const run = createFlagBatchTest(listName, ids.length, rules.length)
	queryClient.setQueryData(liveRunKey, run)
	openResults(run)
	test.mutate({ run, projectIds: ids, rules })
}

function scanBadgeRun(run: FlagBatchTest | LiveFlagBatchTest) {
	const totalProjects = run.projectCount ?? run.num_scanned
	const processedProjects =
		typeof run.status === 'object'
			? totalProjects - run.status.running.num_queued
			: run.status === 'completed'
				? run.num_scanned
				: run.local.results.filter((result) => Object.keys(result.rules).length === run.ruleCount)
						.length
	return {
		status: run.status,
		started_at: run.started_at,
		completed_at: 'completed_at' in run ? run.completed_at : null,
		total_projects: totalProjects,
		num_scanned: processedProjects,
	}
}

function runOptions(run: FlagBatchTest | LiveFlagBatchTest): ButtonMenuOption[] {
	const options = [
		runProjectIdsOption(
			() => run.local.results.map(({ project }) => project.id).join(', '),
			run.local.results.length === 0,
		),
		runDataOption(`project-flag-batch-test-${run.id}.json`, () => {
			const { local, ...details } = run
			return JSON.stringify({ ...details, ...local }, null, 2)
		}),
	]
	if ('progress' in run && typeof run.status === 'object') {
		options.push({
			id: 'cancel-batch-test',
			label: 'Cancel batch test',
			icon: XIcon,
			disabled: run.canceling || run.progress.completed >= run.progress.total,
			action: () => {
				if (cancelFlagBatchTest(run.id)) {
					queryClient.setQueryData<LiveFlagBatchTest | null>(liveRunKey, (current) =>
						current?.id === run.id ? { ...current, canceling: true } : current,
					)
				}
			},
		})
	}
	if (typeof run.status === 'string') {
		options.push({
			id: 'delete-batch-test-data',
			label: 'Delete batch test data',
			icon: TrashIcon,
			tone: 'red',
			disabled: isDeleting.value,
			action: (event) => {
				runToDelete.value = run
				deleteModal.value?.show(event)
			},
		})
	}
	return options
}

function openResults(run: Pick<FlagBatchTest, 'id'>) {
	showCategory('all')
	selectedRunId.value = run.id
}

function closeResults() {
	selectedRunId.value = undefined
}

function showCategory(value: Category) {
	category.value = value
	selectedProjectId.value = undefined
}

function formatCount(count: number, noun: string) {
	return `${count.toLocaleString('en-US')} ${noun}${count === 1 ? '' : 's'}`
}
</script>
