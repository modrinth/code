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
				<RunHistoryCard v-for="run in runs" :key="run.id" @open="navigateTo(runPath(run.id))">
					<template #heading>
						<NuxtLink
							:to="runPath(run.id)"
							:aria-label="`View run from ${formatDate(run.started_at, true)}`"
							class="cursor-pointer rounded-md border-0 bg-transparent p-0 text-left text-contrast focus-visible:outline focus-visible:outline-2 focus-visible:outline-brand"
							@click.stop
						>
							<time
								v-tooltip="formatDate(run.started_at, true)"
								:datetime="run.started_at"
								class="text-lg font-semibold"
							>
								{{ formatDate(run.started_at) }}
							</time>
						</NuxtLink>
						<ProjectFlagScanBadge :run="run" :num-workers="activity?.num_workers" />
					</template>

					<template #counts>
						<ProjectFlagRunCountBadges :run="run" />
					</template>
					<template #actions>
						<TeleportOverflowMenu
							type="quiet"
							:disabled="busy"
							:label="`Options for run ${run.id}`"
							tooltip="Run options"
							:options="runOptions(run)"
						>
							<MoreHorizontalIcon aria-hidden="true" />
						</TeleportOverflowMenu>
					</template>
					<span>Started by</span>
					<NuxtLink
						v-if="run.started_by"
						:to="`/user/${run.started_by.id}`"
						class="ml-0.5 inline-flex min-w-0 items-center gap-2 font-medium text-contrast hover:underline"
						@click.stop
					>
						<Avatar :src="starterAvatars.get(run.started_by.id)" size="1.5rem" circle no-shadow />
						<span class="break-all">{{ run.started_by.username }}</span>
					</NuxtLink>
					<span v-else>unknown user</span>
					<time v-tooltip="formatDate(run.started_at, true)" :datetime="run.started_at">
						{{ formatRelativeTime(run.started_at) }}
					</time>
				</RunHistoryCard>
			</ul>
			<p
				v-else-if="data"
				class="universal-card m-0 flex h-[102px] items-center justify-center text-center text-secondary"
			>
				{{
					data.length ? 'No runs match your search and time period.' : 'No project flag runs yet.'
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
				<ProjectIdsInput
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
import {
	CalendarIcon,
	LoaderCircleIcon,
	MoreHorizontalIcon,
	PlayIcon,
	SearchIcon,
	UploadIcon,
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
	TeleportOverflowMenu,
	TimeFramePicker,
	type TimeFramePickerSelection,
	useRelativeTime,
} from '@modrinth/ui'
import ButtonFrame from '@modrinth/ui/src/components/base/buttons/ButtonFrame.vue'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { useNow } from '@vueuse/core'
import Fuse from 'fuse.js'

import { getAnalyticsTimeRange } from '~/components/analytics-dashboard/query-builder/timeframe'
import { openLocalRun } from '~/components/ui/moderation/project-flag/local-run'
import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import {
	projectFlagRunActivityKey,
	projectFlagRunActivityOptions,
	projectFlagRunHistoryKey,
	projectFlagRunHistoryOptions,
} from '~/composables/queries/project-flag-run'

import ProjectIdsInput from '../ProjectIdsInput.vue'
import ProjectFlagRunActions from './run-actions.vue'
import ProjectFlagRunCountBadges from './run-count-badges.vue'
import { formatDate, formatRunStatus } from './run-format'
import RunHistoryCard from './run-history-card.vue'
import ProjectFlagScanBadge from './scan-badge.vue'

const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const { addNotification } = injectNotificationManager()
const openingLocalRun = ref(false)

async function openRunFile([file]: File[]) {
	if (!file) return
	openingLocalRun.value = true
	try {
		await openLocalRun(file)
		await navigateTo('/moderation/project-flag/runs/local')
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
const timeFilteredRuns = computed(() => {
	const history = data.value ?? []
	if (timeframe.mode === 'preset' && timeframe.preset === 'all_time') return history

	const { start, end } = getAnalyticsTimeRange({ ...timeframe, nowTimestamp: now.value.getTime() })
	const isFixedRange =
		timeframe.mode === 'custom_range' ||
		timeframe.mode === 'custom_datetime_range' ||
		(timeframe.mode === 'preset' && timeframe.preset === 'yesterday')
	const upperBound = isFixedRange ? end.getTime() : now.value.getTime()
	return history.filter((run) => {
		const startedAt = Date.parse(run.started_at)
		return startedAt >= start.getTime() && startedAt < upperBound
	})
})
const runSearch = computed(
	() =>
		new Fuse(
			timeFilteredRuns.value.map((run) => ({
				run,
				status: formatRunStatus(run.status),
			})),
			{
				keys: ['run.id', 'run.started_by.username', 'status'],
				threshold: 0.3,
				ignoreLocation: true,
			},
		),
)
const filteredRuns = computed(() =>
	searchTerm.value
		? runSearch.value.search(searchTerm.value).map(({ item }) => item.run)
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
	[...new Set(runs.value.flatMap((run) => (run.started_by ? [run.started_by.id] : [])))].sort(),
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

useFlagErrorNotification(activityError, 'Could not load scan activity')
useFlagErrorNotification(error, 'Could not load runs')
useFlagErrorNotification(startersError, 'Could not load run starters')
</script>
