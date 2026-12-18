<template>
	<div class="flex min-w-0 flex-col">
		<NuxtLink
			:to="runsList"
			class="inline-flex w-fit cursor-pointer items-center gap-1 rounded border-0 bg-transparent p-0 pb-2.5 text-sm font-medium text-link hover:underline focus-visible:outline focus-visible:outline-2 focus-visible:outline-brand"
		>
			<ChevronLeftIcon class="size-4" aria-hidden="true" />
			All runs
		</NuxtLink>

		<Admonition
			v-if="run?.error"
			type="critical"
			:header="run.status === 'failed' ? 'Flag rule run failed' : 'Flag rule run error'"
			role="alert"
			class="mb-4"
		>
			<p class="m-0 whitespace-pre-wrap break-words">{{ run.error }}</p>
		</Admonition>

		<p v-if="runPending" role="status" class="universal-card flex items-center gap-2">
			<LoaderCircleIcon class="size-4 animate-spin" /> Loading project flag run…
		</p>
		<div
			v-else-if="run === undefined && runError"
			role="alert"
			class="universal-card flex flex-col items-start gap-3"
		>
			<Button @click="refetchRun()">Try again</Button>
		</div>
		<ProjectFlagRunActions v-else v-slot="{ runOptions, busy }" @deleted="returnToRuns">
			<ProjectFlagRunResults
				:key="resultRun.id"
				:run="resultRun"
				:tab="tab"
				:result-filters="{ tech_review: techReviewFilter }"
				@change-tab="showTab"
			>
				<template #default="{ approvedCount, flaggedCount, withheldCount, tuningRun }">
					<header v-if="run" class="universal-card !mb-4 flex min-w-0 flex-col gap-3">
						<div class="flex flex-wrap items-center justify-between gap-3">
							<div class="flex flex-wrap items-center gap-2">
								<h2 ref="heading" tabindex="-1" class="m-0 text-xl font-semibold text-contrast">
									<time v-tooltip="formatDate(run.started_at, true)" :datetime="run.started_at">
										{{ formatDate(run.started_at) }}
									</time>
								</h2>
								<ProjectFlagScanBadge :run="run" :num-workers="activity?.num_workers" />
							</div>
							<div class="flex flex-wrap items-center gap-2">
								<template v-if="tuningRun">
									<ScanErrorBadge :count="run.num_errors" />
									<TagItem
										v-tooltip="
											'Every candidate project is recorded as flagged so thresholds can be tuned. Adjust thresholds from the Rules tab to preview real outcomes.'
										"
										tabindex="0"
										style="--_bg-color: var(--color-blue-bg); --_color: var(--color-blue)"
									>
										<Settings2Icon aria-hidden="true" />
										Tuning run
									</TagItem>
								</template>
								<ProjectFlagRunCountBadges
									v-else
									:run="run"
									:approved-count="approvedCount"
									:flagged-count="flaggedCount"
									:withheld-count="withheldCount"
									hide-scan-error-percentage
								/>
								<TagItem
									v-if="run.ruleset_id && deployment?.ruleset_id === run.ruleset_id"
									v-tooltip="formatDate(deployment.deployed_at, true)"
									style="--_bg-color: var(--color-green-bg); --_color: var(--color-green)"
								>
									Rules deployed
								</TagItem>
								<TeleportOverflowMenu
									type="quiet"
									label="Run options"
									tooltip="Run options"
									:options="runOptions(run, tuningRun, techReviewFilter)"
									:disabled="busy"
								>
									<MoreHorizontalIcon aria-hidden="true" />
								</TeleportOverflowMenu>
							</div>
						</div>
						<div class="flex flex-wrap items-center gap-2 text-sm text-secondary">
							<Combobox
								v-model="techReview"
								class="!w-[14rem]"
								:options="techReviewOptions"
								placeholder="Tech review"
							/>
							<span>Started by</span>
							<NuxtLink
								v-if="run.started_by"
								:to="`/user/${run.started_by.id}`"
								class="inline-flex items-center gap-2 font-medium text-contrast hover:underline"
							>
								<Avatar :src="starter?.avatar_url" size="1.5rem" circle no-shadow />
								{{ run.started_by.username }}
							</NuxtLink>
							<span v-else>unknown user</span>
							<span v-if="run.ruleset_id"
								>· Tested revision <code>{{ run.ruleset_id }}</code></span
							>
							<span v-if="run.num_skipped">· {{ run.num_skipped }} skipped</span>
						</div>
					</header>
					<header v-else class="universal-card !mb-4 flex flex-col gap-2">
						<h2
							ref="heading"
							tabindex="-1"
							class="m-0 break-all text-xl font-semibold text-contrast"
						>
							Run {{ runId }}
						</h2>
						<p class="m-0 text-sm text-secondary">
							Temporal history is unavailable. Any stored results are shown below.
						</p>
					</header>
				</template>
			</ProjectFlagRunResults>
		</ProjectFlagRunActions>
		<ProjectFlagRuleEditor back-label="Run results" />
	</div>
</template>

<script setup lang="ts">
import type { TechReviewFilter } from '@modrinth/api-client'
import {
	ChevronLeftIcon,
	LoaderCircleIcon,
	MoreHorizontalIcon,
	Settings2Icon,
} from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	Combobox,
	type ComboboxOption,
	injectModrinthClient,
	TagItem,
	TeleportOverflowMenu,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import ProjectFlagRuleEditor from '~/components/ui/moderation/project-flag/rules/rule-editor/overlay.vue'
import ProjectFlagRunActions from '~/components/ui/moderation/project-flag/run-actions/index.vue'
import ProjectFlagRunCountBadges from '~/components/ui/moderation/project-flag/run-count-badges.vue'
import { formatDate } from '~/components/ui/moderation/project-flag/run-format'
import type { RunResultsTab } from '~/components/ui/moderation/project-flag/run-results/context'
import ProjectFlagRunResults from '~/components/ui/moderation/project-flag/run-results/index.vue'
import ProjectFlagScanBadge from '~/components/ui/moderation/project-flag/scan-badge.vue'
import ScanErrorBadge from '~/components/ui/moderation/project-flag/scan-error-badge.vue'
import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import { projectFlagDeploymentQueryOptions } from '~/composables/queries/project-flag'
import {
	projectFlagRunActivityOptions,
	projectFlagRunDetailOptions,
} from '~/composables/queries/project-flag-run'

useHead({ title: 'Project flag run - Modrinth' })

const route = useRoute()
const router = useRouter()
const runId = computed(() => String(route.params.run))
const techReview = ref<TechReviewFilter>('including')
const techReviewOptions: ComboboxOption<TechReviewFilter>[] = [
	{ value: 'including', label: 'All projects' },
	{ value: 'only', label: 'In tech review' },
	{ value: 'exclude', label: 'Not in tech review' },
]
const techReviewFilter = computed(() =>
	techReview.value === 'including' ? undefined : techReview.value,
)
const resultTabs: RunResultsTab[] = ['projects', 'rules', 'flags', 'issues', 'errors']
const runsList = { path: '/moderation/project-flag', query: { tab: 'runs' } }
const client = injectModrinthClient()
const {
	data: run,
	isPending: runPending,
	error: runError,
	refetch: refetchRun,
} = useQuery(computed(() => projectFlagRunDetailOptions(client, runId.value)))
const { data: deployment } = useQuery(projectFlagDeploymentQueryOptions(client))
const resultRun = computed(() => run.value ?? { id: runId.value, status: 'unknown' as const })
const { data: activity, error: activityError } = useQuery({
	...projectFlagRunActivityOptions(client),
	enabled: computed(() => typeof run.value?.status === 'object'),
})
const starterId = computed(() => run.value?.started_by?.id ?? '')
const { data: starter, error: starterError } = useQuery({
	queryKey: computed(() => ['moderation', 'project-flag', 'run-starter', starterId.value] as const),
	queryFn: ({ queryKey: [, , , id] }) => client.labrinth.users_v2.get(id),
	enabled: computed(() => !!starterId.value),
	staleTime: 5 * 60_000,
})

function returnToRuns(deletedRunId: string) {
	if (deletedRunId === runId.value) return navigateTo(runsList, { replace: true })
}

const heading = useTemplateRef<HTMLHeadingElement>('heading')
watch(heading, (element) => element?.focus(), { flush: 'post' })

const tab = computed(() =>
	typeof route.query.tab === 'string' && resultTabs.includes(route.query.tab as RunResultsTab)
		? (route.query.tab as RunResultsTab)
		: 'projects',
)

function showTab(tab: RunResultsTab) {
	return router.replace({
		query: { ...route.query, tab },
		hash: route.hash,
	})
}
useFlagErrorNotification(runError, 'Could not load the run')
useFlagErrorNotification(activityError, 'Could not load scan activity')
useFlagErrorNotification(starterError, 'Could not load run starter')
</script>
