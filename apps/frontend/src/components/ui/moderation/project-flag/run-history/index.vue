<template>
	<div class="flex min-w-0 flex-col gap-4">
		<ProjectFlagRunActions v-slot="{ runOptions, busy }">
			<div class="flex flex-wrap items-center gap-2">
				<Input
					v-model="search"
					:icon="SearchIcon"
					type="search"
					input-class="[&::-webkit-search-cancel-button]:hidden"
					aria-label="Search flag rule runs"
					placeholder="Search runs by ID, user, or status…"
					autocomplete="off"
					wrapper-class="min-w-0 grow basis-full sm:max-w-md sm:basis-48"
					clearable
				/>
				<TimeFramePicker
					v-model:mode="timeframe.mode"
					v-model:preset="timeframe.preset"
					v-model:last-amount="timeframe.lastAmount"
					v-model:last-unit="timeframe.lastUnit"
					v-model:custom-start-date="timeframe.customStartDate"
					v-model:custom-end-date="timeframe.customEndDate"
					:now-timestamp="now.getTime()"
					class="min-w-0 max-w-[14rem] flex-1 sm:flex-none sm:basis-56"
				>
					<template #prefix>
						<CalendarIcon class="size-4" aria-hidden="true" />
					</template>
				</TimeFramePicker>
				<ButtonFrame
					:as="FileInput"
					accept=".json,application/json"
					prompt="Open run JSON"
					:disabled="openingLocalRun"
					:aria-disabled="openingLocalRun || undefined"
					should-always-reset
					clear-on-change
					@change="openRunFile"
				>
					<LoaderCircleIcon v-if="openingLocalRun" class="animate-spin" aria-hidden="true" />
					<UploadIcon v-else aria-hidden="true" />
				</ButtonFrame>
				<Button
					type="colored"
					color="brand"
					:disabled="isStarting"
					class="ml-auto max-w-full shrink-0"
					@click="startRunModal?.show()"
				>
					<LoaderCircleIcon v-if="isStarting" class="animate-spin" />
					<PlayIcon v-else />
					{{ isStarting ? 'Starting run…' : 'Start run' }}
				</Button>
			</div>
			<p class="m-0 text-sm text-secondary">
				Runs are listed while Temporal history is available. Stored results and deployed rulesets
				can outlive it.
			</p>
			<div
				v-if="isPending"
				role="status"
				class="universal-card m-0 flex h-[102px] items-center justify-center gap-2"
			>
				<LoaderCircleIcon class="animate-spin" /> Loading project flag runs…
			</div>
			<div
				v-if="isError"
				role="alert"
				class="universal-card m-0 flex h-[102px] items-center justify-center"
			>
				<Button :disabled="isFetching" @click="refetch()">Try again</Button>
			</div>
			<ul v-if="runs.length" class="m-0 flex list-none flex-col gap-3 p-0">
				<template v-for="entry in runs" :key="`${entry.kind}-${entry.id}`">
					<RunHistoryCard v-if="entry.kind === 'server'" @open="navigateTo(runPath(entry.run.id))">
						<template #heading>
							<NuxtLink
								:to="runPath(entry.run.id)"
								:aria-label="`View run from ${formatDate(entry.run.started_at, true)}`"
								class="cursor-pointer rounded-md border-0 bg-transparent p-0 text-left text-contrast focus-visible:outline focus-visible:outline-2 focus-visible:outline-brand"
								@click.stop
							>
								<time
									v-tooltip="formatDate(entry.run.started_at, true)"
									:datetime="entry.run.started_at"
									class="text-lg font-semibold"
								>
									{{ formatDate(entry.run.started_at) }}
								</time>
							</NuxtLink>
							<ProjectFlagScanBadge :run="entry.run" :num-workers="activity?.num_workers" />
						</template>

						<template #counts>
							<ProjectFlagRunCountBadges :run="entry.run" />
						</template>
						<template #actions>
							<TeleportOverflowMenu
								type="quiet"
								:disabled="busy"
								:label="`Options for run ${entry.run.id}`"
								tooltip="Run options"
								:options="runOptions(entry.run)"
							>
								<MoreHorizontalIcon aria-hidden="true" />
							</TeleportOverflowMenu>
						</template>
						<span>Started by</span>
						<NuxtLink
							v-if="entry.run.started_by"
							:to="`/user/${entry.run.started_by.id}`"
							class="ml-0.5 inline-flex min-w-0 items-center gap-2 font-medium text-contrast hover:underline"
							@click.stop
						>
							<Avatar
								:src="starterAvatars.get(entry.run.started_by.id)"
								size="1.5rem"
								circle
								no-shadow
							/>
							<span class="break-all">{{ entry.run.started_by.username }}</span>
						</NuxtLink>
						<span v-else>unknown user</span>
						<time
							v-tooltip="formatDate(entry.run.started_at, true)"
							:datetime="entry.run.started_at"
						>
							{{ formatRelativeTime(entry.run.started_at) }}
						</time>
					</RunHistoryCard>
					<RunHistoryCard v-else @open="navigateTo(localRunPath(entry.run.localId))">
						<template #heading>
							<NuxtLink
								:to="localRunPath(entry.run.localId)"
								:aria-label="`View local run ${localRunName(entry.run)}`"
								class="min-w-0 cursor-pointer break-all rounded-md border-0 bg-transparent p-0 text-left text-lg font-semibold text-contrast focus-visible:outline focus-visible:outline-2 focus-visible:outline-brand"
								@click.stop
							>
								{{ localRunName(entry.run) }}
							</NuxtLink>
							<TagItem
								v-tooltip="'Opened from a run file and saved only in this browser'"
								tabindex="0"
								class="!bg-highlight-blue !text-blue"
							>
								<MonitorIcon aria-hidden="true" /> Local file
							</TagItem>
						</template>
						<template #counts>
							<TagItem>{{ plural(entry.run.projects, 'project') }}</TagItem>
							<TagItem v-if="entry.run.reviewed">
								{{ entry.run.reviewed.toLocaleString('en-US') }} reviewed
							</TagItem>
						</template>
						<template #actions>
							<Button
								v-tooltip="'Remove from this browser'"
								type="quiet"
								:aria-label="`Remove local run ${localRunName(entry.run)}`"
								:disabled="removingLocalRun"
								@click="removeLocal(entry.run.localId)"
							>
								<XIcon aria-hidden="true" />
							</Button>
						</template>
						<span>From</span>
						<span class="break-all font-medium text-contrast">{{ entry.run.filename }}</span>
						<span aria-hidden="true">·</span>
						<span class="break-all">Run {{ entry.run.runId }}</span>
						<template v-if="entry.run.startedAt">
							<span aria-hidden="true">·</span>
							<span>
								Started
								<time
									v-tooltip="formatDate(entry.run.startedAt, true)"
									:datetime="entry.run.startedAt"
								>
									{{ formatDate(entry.run.startedAt) }}
								</time>
							</span>
						</template>
						<span aria-hidden="true">·</span>
						<span>
							Saved
							<time v-tooltip="formatDate(entry.run.savedAt, true)" :datetime="entry.run.savedAt">
								{{ formatRelativeTime(entry.run.savedAt) }}
							</time>
						</span>
					</RunHistoryCard>
				</template>
			</ul>
			<p
				v-else-if="data"
				class="universal-card m-0 flex h-[102px] items-center justify-center text-center text-secondary"
			>
				{{
					allRuns.length
						? 'No runs match your search and time period.'
						: 'No project flag runs yet.'
				}}
			</p>
			<div
				v-if="filteredRuns.length > PAGE_SIZE"
				class="flex flex-wrap items-center justify-between gap-3"
			>
				<p role="status" class="m-0 text-sm text-secondary">
					Showing {{ offset + 1 }}–{{ offset + runs.length }} of {{ filteredRuns.length }}
				</p>
				<Pagination
					:page="Math.floor(offset / PAGE_SIZE) + 1"
					:count="Math.ceil(filteredRuns.length / PAGE_SIZE)"
					@switch-page="offset = ($event - 1) * PAGE_SIZE"
				/>
			</div>
		</ProjectFlagRunActions>
		<NewModal
			ref="startRunModal"
			header="Start flag rule run?"
			:disable-close="isStarting"
			:on-show="() => refetchReviewQueueCount()"
			scrollable
		>
			<div class="flex w-[32rem] max-w-full flex-col gap-4">
				<Tabs
					v-model:value="startMode"
					:tabs="startTabs"
					:disabled="isStarting"
					aria-label="Projects to scan"
					wrap
				/>
				<Admonition
					v-if="startMode === 'queue'"
					type="info"
					center-content
					role="tabpanel"
					aria-label="Review queue"
					aria-live="polite"
					tabindex="0"
				>
					Start a run on current queue, {{ reviewQueueCountLabel }}
				</Admonition>
				<ModerationProjectIdsInput
					v-show="startMode === 'selected'"
					v-model="selectedProjectIds"
					v-model:input="projectIdsInput"
					:disabled="isStarting"
					preview-description="Preview the IDs that will be scanned."
					role="tabpanel"
					aria-label="Project IDs"
				/>
				<div class="flex justify-end gap-2">
					<Button :disabled="isStarting" @click="startRunModal?.hide()">Cancel</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="isStarting || (startMode === 'selected' && !selectedProjectIds.length)"
						@click="submitRun"
					>
						<LoaderCircleIcon v-if="isStarting" class="animate-spin" />
						<PlayIcon v-else />
						{{ isStarting ? 'Starting run…' : 'Start run' }}
					</Button>
				</div>
			</div>
		</NewModal>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRun } from '@modrinth/api-client'
import {
	CalendarIcon,
	LoaderCircleIcon,
	MonitorIcon,
	MoreHorizontalIcon,
	PlayIcon,
	SearchIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	FileInput,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	NewModal,
	Pagination,
	Tabs,
	type TabsValue,
	TagItem,
	TeleportOverflowMenu,
	TimeFramePicker,
	type TimeFramePickerSelection,
	useLoadingBarToken,
	useRelativeTime,
} from '@modrinth/ui'
import ButtonFrame from '@modrinth/ui/src/components/base/buttons/ButtonFrame.vue'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { useNow } from '@vueuse/core'
import Fuse from 'fuse.js'

import { getAnalyticsTimeRange } from '~/components/analytics-dashboard/query-builder/timeframe'
import {
	type LocalRunSummary,
	runDisplayName,
} from '~/components/ui/moderation/project-flag/local-run'
import {
	localRunOptions,
	localRunsKey,
	localRunsOptions,
	localRunStore,
} from '~/components/ui/moderation/project-flag/local-run-queries'
import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import {
	projectFlagRunActivityKey,
	projectFlagRunActivityOptions,
	projectFlagRunHistoryKey,
	projectFlagRunHistoryOptions,
} from '~/composables/queries/project-flag-run'

import ModerationProjectIdsInput from '../../ModerationProjectIdsInput.vue'
import ProjectFlagRunActions from '../run-actions/index.vue'
import ProjectFlagRunCountBadges from '../run-count-badges.vue'
import { formatDate, formatRunStatus } from '../run-format'
import { plural } from '../run-results/context'
import ProjectFlagScanBadge from '../scan-badge.vue'
import RunHistoryCard from './card.vue'

const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const { addNotification } = injectNotificationManager()
const openingLocalRun = ref(false)
useLoadingBarToken(openingLocalRun)

async function openRunFile([file]: File[]) {
	if (!file) return
	openingLocalRun.value = true
	try {
		const run = await localRunStore.save(file)
		queryClient.setQueryData(localRunOptions(run.localId).queryKey, run)
		void queryClient.invalidateQueries({ queryKey: localRunsKey, exact: true })
		await navigateTo(localRunPath(run.localId))
	} catch (error) {
		addNotification({
			type: 'error',
			title: 'Could not open the run file',
			text: error instanceof Error ? error.message : String(error),
		})
	} finally {
		openingLocalRun.value = false
	}
}
const formatRelativeTime = useRelativeTime({ numeric: 'always' })
const PAGE_SIZE = 25
const offset = ref(0)
const search = ref('')
const searchTerm = computed(() => search.value.trim())
const now = useNow({ interval: 30_000 })
const timeframe = reactive<TimeFramePickerSelection>({
	mode: 'preset',
	preset: 'all_time',
	lastAmount: 7,
	lastUnit: 'days',
	customStartDate: '',
	customEndDate: '',
})
const { data: activity, error: activityError } = useQuery(projectFlagRunActivityOptions(client))
const queryClient = useQueryClient()
const historyOptions = projectFlagRunHistoryOptions(client)
const startRunModal = useTemplateRef<InstanceType<typeof NewModal>>('startRunModal')
const {
	data: reviewQueueCount,
	isFetching: isFetchingReviewQueueCount,
	isError: isReviewQueueCountError,
	refetch: refetchReviewQueueCount,
} = useQuery({
	queryKey: ['moderation', 'review-queue', 'count'],
	queryFn: () => client.labrinth.moderation_internal.getProjects({ count: 0 }),
	select: ({ total }) => total,
	enabled: false,
})
const reviewQueueCountLabel = computed(() => {
	if (isReviewQueueCountError.value) return 'count unavailable'
	const count = reviewQueueCount.value
	if (isFetchingReviewQueueCount.value || count === undefined) return 'loading count…'
	return `${count.toLocaleString('en-US')} ${count === 1 ? 'project' : 'projects'}`
})
const startTabs = [
	{ value: 'queue', label: 'Review queue' },
	{ value: 'selected', label: 'Project IDs' },
]
const startMode = ref<TabsValue>('queue')
const projectIdsInput = ref('')
const selectedProjectIds = ref<string[]>([])
const {
	mutate: startRun,
	isPending: isStarting,
	isSuccess: startSucceeded,
} = useMutation({
	mutationFn: (projectIds: string[]) => api.startRun({ project_ids: projectIds }),
	retry: false,
	onSuccess: async (run) => {
		addNotification({ type: 'success', title: 'Flag rule run started' })
		await queryClient.cancelQueries({ queryKey: projectFlagRunHistoryKey })
		queryClient.setQueryData(historyOptions.queryKey, (runs) => [
			run,
			...(runs ?? []).filter(({ id }) => id !== run.id),
		])
		search.value = ''
		timeframe.mode = 'preset'
		timeframe.preset = 'all_time'
		offset.value = 0
		void queryClient.invalidateQueries({ queryKey: projectFlagRunHistoryKey })
		void queryClient.invalidateQueries({ queryKey: projectFlagRunActivityKey })
	},
	onError: (error) => {
		addNotification({ type: 'error', title: 'Could not start the run', text: error.message })
	},
})
watch(
	startSucceeded,
	(success) => {
		if (success) {
			startRunModal.value?.hide()
			startMode.value = 'queue'
			projectIdsInput.value = ''
		}
	},
	{ flush: 'post' },
)
function submitRun() {
	const ids = startMode.value === 'queue' ? [] : selectedProjectIds.value
	if (isStarting.value || (startMode.value === 'selected' && !ids.length)) return
	startRun(ids)
}
const { data, isPending, isError, error, isFetching, refetch } = useQuery(historyOptions)
const { data: localRuns, error: localRunsError } = useQuery(localRunsOptions())
const { mutate: removeLocal, isPending: removingLocalRun } = useMutation({
	mutationFn: localRunStore.remove,
	onSuccess: (_, localId) => {
		queryClient.setQueryData(localRunsOptions().queryKey, (runs) =>
			runs?.filter((run) => run.localId !== localId),
		)
		queryClient.removeQueries({ queryKey: localRunOptions(localId).queryKey })
	},
	onError: (error) => {
		addNotification({ type: 'error', title: 'Could not remove the local run', text: error.message })
	},
})

type RunEntry =
	| { kind: 'server'; id: string; startedAt: string; run: ProjectFlagRun }
	| { kind: 'local'; id: string; startedAt: string; run: LocalRunSummary }

/** Server runs and run files saved in this browser, newest first. Local runs without a start time sort by when they were saved. */
const allRuns = computed<RunEntry[]>(() =>
	[
		...(data.value ?? []).map((run) => ({
			kind: 'server' as const,
			id: run.id,
			startedAt: run.started_at,
			run,
		})),
		...(localRuns.value ?? []).map((run) => ({
			kind: 'local' as const,
			id: run.localId,
			startedAt: run.startedAt ?? run.savedAt,
			run,
		})),
	].sort((a, b) => Date.parse(b.startedAt) - Date.parse(a.startedAt)),
)
const timeFilteredRuns = computed(() => {
	const history = allRuns.value
	if (timeframe.mode === 'preset' && timeframe.preset === 'all_time') return history

	const { start, end } = getAnalyticsTimeRange({ ...timeframe, nowTimestamp: now.value.getTime() })
	const isFixedRange =
		timeframe.mode === 'custom_range' ||
		timeframe.mode === 'custom_datetime_range' ||
		(timeframe.mode === 'preset' && timeframe.preset === 'yesterday')
	const upperBound = isFixedRange ? end.getTime() : now.value.getTime()
	return history.filter((run) => {
		const startedAt = Date.parse(run.startedAt)
		return startedAt >= start.getTime() && startedAt < upperBound
	})
})
const runSearch = computed(
	() =>
		new Fuse(
			timeFilteredRuns.value.map((entry) =>
				entry.kind === 'server'
					? {
							entry,
							ids: [entry.run.id],
							user: entry.run.started_by?.username,
							status: formatRunStatus(entry.run.status),
						}
					: {
							entry,
							ids: [entry.run.name ?? '', entry.run.runId, entry.run.filename],
							status: 'Local file',
						},
			),
			{
				keys: ['ids', 'user', 'status'],
				threshold: 0.3,
				ignoreLocation: true,
			},
		),
)
const filteredRuns = computed(() =>
	searchTerm.value
		? runSearch.value.search(searchTerm.value).map(({ item }) => item.entry)
		: timeFilteredRuns.value,
)
const runs = computed(() => filteredRuns.value.slice(offset.value, offset.value + PAGE_SIZE))
watch([searchTerm, timeframe], () => {
	offset.value = 0
})
watch(
	() => filteredRuns.value.length,
	(total) => {
		const lastPage = Math.max(0, Math.ceil(total / PAGE_SIZE) - 1)
		offset.value = Math.min(offset.value, lastPage * PAGE_SIZE)
	},
)
const starterIds = computed(() =>
	[
		...new Set(
			runs.value.flatMap((entry) =>
				entry.kind === 'server' && entry.run.started_by ? [entry.run.started_by.id] : [],
			),
		),
	].sort(),
)
const { data: starters, error: startersError } = useQuery({
	queryKey: computed(
		() => ['moderation', 'project-flag', 'run-starters', starterIds.value] as const,
	),
	queryFn: ({ queryKey: [, , , ids] }) => client.labrinth.users_v2.getMultiple(ids),
	enabled: computed(() => starterIds.value.length > 0),
	staleTime: 5 * 60_000,
})
const starterAvatars = computed(
	() => new Map(starters.value?.map((user) => [user.id, user.avatar_url])),
)
// TODO: Display flagged and approvable counts when the run history API includes summaries.
function runPath(id: string) {
	return `/moderation/project-flag/runs/${encodeURIComponent(id)}`
}

function localRunName(run: LocalRunSummary) {
	return runDisplayName({ name: run.name, id: run.runId })
}

function localRunPath(localId: string) {
	return `/moderation/project-flag/runs/local/${encodeURIComponent(localId)}`
}

useFlagErrorNotification(activityError, 'Could not load scan activity')
useFlagErrorNotification(error, 'Could not load runs')
useFlagErrorNotification(localRunsError, 'Could not load local runs')
useFlagErrorNotification(startersError, 'Could not load run starters')
</script>
