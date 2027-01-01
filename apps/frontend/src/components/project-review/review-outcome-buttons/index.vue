<template>
	<ModerationLockedCard
		v-if="project && heldBy"
		:disabled="pending || advancingAction !== undefined"
	/>
	<div v-else-if="project" class="flex shrink-0 flex-col gap-2.5">
		<div class="flex flex-wrap gap-1.5">
			<span v-if="sendIssuesAsThreadMessage" class="w-full text-xs text-secondary">
				Send issues as thread message
			</span>
			<Tooltip
				v-for="action in actions"
				:key="action.id"
				:delay="750"
				:disabled="!actionTooltip(action.id) && techReviewMode && action.id !== 'reject'"
				class="flex grow"
				:class="{ 'basis-0': techReviewMode }"
			>
				<template #popper>
					<span v-if="actionTooltip(action.id)">
						{{ actionTooltip(action.id) }}
					</span>
					<div
						v-else-if="'keybind' in action && (!techReviewMode || action.id === 'reject')"
						class="flex items-center gap-2"
					>
						<KbdChip :keybind="action.keybind" tooltip-content />
					</div>
				</template>
				<Button
					class="grow"
					:type="action.type"
					:color="action.color"
					:disabled="!actionAvailable(action.id)"
					@click="submitDecisionAndContinue(action.id)"
				>
					<SpinnerIcon
						v-if="loadingAction === action.id || advancingAction === action.id"
						class="animate-spin"
						aria-hidden="true"
					/>
					<ShieldCheckIcon v-else-if="action.id === 'tech-review-pass'" aria-hidden="true" />
					<ShieldAlertIcon
						v-else-if="techReviewMode && action.id === 'reject'"
						aria-hidden="true"
					/>
					{{ action.label }}
				</Button>
			</Tooltip>
			<Tooltip
				v-if="techReviewMode"
				:text="actionTooltip('reject')"
				:disabled="!actionTooltip('reject')"
				class="flex grow basis-0"
			>
				<Button class="grow" :disabled="!actionAvailable('reject')" @click="failLater">
					<span>Fail later</span>
					<ChevronRightIcon class="-mr-2" aria-hidden="true" />
				</Button>
			</Tooltip>
			<TeleportOverflowMenu label="More options" :options="overflowActions" :circular="false">
				<MoreHorizontalIcon aria-hidden="true" />
			</TeleportOverflowMenu>
		</div>
		<ScheduledOutcomeCard
			v-if="upcomingSchedule"
			:project="project"
			:outcome="upcomingSchedule.outcome"
			:deadline="upcomingSchedule.deadline"
			:due="upcomingSchedule.due"
			:disabled="pending || advancingAction !== undefined"
		/>
	</div>
</template>

<script setup lang="ts">
import {
	CheckIcon,
	ChevronRightIcon,
	MoreHorizontalIcon,
	PlusIcon,
	ScaleIcon,
	ShieldAlertIcon,
	ShieldCheckIcon,
	SpinnerIcon,
	XCircleIcon,
	XIcon,
} from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import { Button, injectModrinthClient, TeleportOverflowMenu, Tooltip } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { useModerationSettings } from '~/composables/moderation'
import { outcomeScheduleQueryOptions } from '~/composables/moderation-outcome-schedule'
import { injectProjectReviewPageContext } from '~/providers/project-review'
import {
	hasReviewDecisionState,
	type ReviewDecisionAction,
} from '~/providers/project-review/review-decision'
import { injectReviewMessages } from '~/providers/project-review/review-messages'
import { injectReviewSubmission } from '~/providers/project-review/review-submission'

import KbdChip from '../kdb-chip.vue'
import { useReviewShortcut } from '../shortcuts'
import ModerationLockedCard from './moderation-locked-card.vue'
import ScheduledOutcomeCard from './scheduled-outcome-card.vue'

const { project, navigation, queue, lock } = injectProjectReviewPageContext()
const { heldBy } = lock
const settings = useModerationSettings()
const client = injectModrinthClient()
const scheduleQuery = useQuery(
	computed(() => ({
		...outcomeScheduleQueryOptions(project.value?.id ?? '', client),
		enabled: !!project.value?.in_review,
	})),
)
/** The outcome the project will receive automatically, unless a moderator cancels it. */
const upcomingSchedule = computed(() => {
	const schedule = scheduleQuery.data.value
	if (!project.value?.in_review || !schedule?.outcome || !schedule.deadline) return undefined
	if (schedule.phase !== 'waiting' && schedule.phase !== 'due') return undefined
	return { outcome: schedule.outcome, deadline: schedule.deadline, due: schedule.phase === 'due' }
})
const {
	canSubmit,
	submissionDisabledReason,
	canApprove,
	approvalDisabledReason,
	inTechReview,
	techReviewMode,
	canPassTechReview,
	techReviewPassDisabledReason,
	canRejectTechReview,
	techReviewRejectDisabledReason,
	submitTechReviewPass,
	submitTechReviewReject,
	submitProjectReject,
	canAddIssues,
	addIssuesDisabledReason,
	sendIssuesAsThreadMessage,
	pending,
	loadingAction,
	submitDecision,
	submitIssues,
} = injectReviewSubmission()
const { generating } = injectReviewMessages()
type OutcomeAction =
	| ReviewDecisionAction
	| 'tech-review-pass'
	| 'tech-review-fail'
	| 'project-reject'
/** What happens to the queue after a submitted outcome: move on, mark the project done, or neither. */
type AfterOutcome = 'next' | 'complete' | 'stay'
const advancingAction = ref<OutcomeAction | 'fail-later'>()

const standardActions = computed(() => [
	{
		id: 'approve' as const,
		label: 'Approve',
		keybind: 'approve-project',
		type: 'colored' as const,
		color: 'green' as const,
	},
	{
		id: 'withhold' as const,
		label: 'Withhold',
		keybind: 'withhold-project',
		type: 'outlined' as const,
		color: 'orange' as const,
	},
	{
		id: 'reject' as const,
		label: 'Reject',
		keybind: 'reject-project',
		type: 'outlined' as const,
		color: 'red' as const,
	},
])
const actions = computed(() =>
	techReviewMode.value
		? [
				{
					id: 'tech-review-pass' as const,
					label: 'Pass',
					type: 'colored' as const,
					color: 'green' as const,
				},
				{
					...standardActions.value[2],
					label: 'Fail',
					type: 'colored' as const,
				},
			]
		: standardActions.value,
)

const busyDisabledReason = computed(() => {
	if (heldBy.value) return 'This project is locked by another reviewer.'
	if (generating.value) return 'Wait for issue messages to finish generating.'
	if (advancingAction.value !== undefined) return 'Wait for the current review action to finish.'
	return undefined
})

function actionTooltip(outcome: OutcomeAction) {
	if (actionAvailable(outcome)) return undefined
	if (busyDisabledReason.value) return busyDisabledReason.value
	if (submissionDisabledReason.value) return submissionDisabledReason.value
	if (outcome === 'tech-review-pass') return techReviewPassDisabledReason.value
	if (outcome === 'tech-review-fail' || (outcome === 'reject' && techReviewMode.value))
		return techReviewRejectDisabledReason.value
	if (alreadyInState(outcome)) return 'This project already has this outcome.'
	if (outcome === 'approve') return approvalDisabledReason.value
	return undefined
}

const overflowActions = computed(() => [
	...(techReviewMode.value
		? [
				{
					id: 'approve',
					label: 'Approve',
					tone: 'green' as const,
					icon: CheckIcon,
					hoverFilled: true,
					action: () => submitDecisionAndContinue('approve'),
					disabled: !actionAvailable('approve'),
					tooltip: actionTooltip('approve'),
				},
				{
					id: 'reject',
					label: 'Reject',
					tone: 'red' as const,
					icon: XIcon,
					hoverFilled: true,
					action: () => submitDecisionAndContinue('project-reject'),
					disabled: !actionAvailable('project-reject'),
					tooltip: actionTooltip('project-reject'),
				},
			]
		: inTechReview.value
			? [
					{
						id: 'tech-review-pass',
						label: 'Pass tech review',
						tone: 'green' as const,
						icon: ShieldCheckIcon,
						hoverFilled: true,
						action: () => submitDecisionAndContinue('tech-review-pass', 'stay'),
						disabled: !actionAvailable('tech-review-pass'),
						tooltip: actionTooltip('tech-review-pass'),
					},
					{
						id: 'tech-review-fail',
						label: 'Fail tech review',
						tone: 'red' as const,
						icon: ShieldAlertIcon,
						hoverFilled: true,
						action: () => submitDecisionAndContinue('tech-review-fail', 'complete'),
						disabled: !actionAvailable('tech-review-fail'),
						tooltip: actionTooltip('tech-review-fail'),
					},
				]
			: []),
	{
		id: 'add-issues',
		label: sendIssuesAsThreadMessage.value ? 'Send issues thread message' : 'Add issues on project',
		tone: 'orange' as const,
		icon: PlusIcon,
		action: () => submitIssues(),
		hoverFilled: true,
		tooltip: busyDisabledReason.value ?? addIssuesDisabledReason.value,
		disabled:
			!!heldBy.value ||
			!canAddIssues.value ||
			generating.value ||
			advancingAction.value !== undefined,
	},
	project.value?.in_review
		? {
				id: 'withdraw-from-review',
				label: 'Withdraw from review',
				tone: 'orange' as const,
				icon: XCircleIcon,
				hoverFilled: true,
				action: () => submitDecisionAndContinue('withdraw-from-review', 'complete'),
				disabled: !actionAvailable('withdraw-from-review'),
				tooltip: actionTooltip('withdraw-from-review'),
			}
		: {
				id: 'send-to-review',
				label: 'Send to review',
				tone: 'orange' as const,
				icon: ScaleIcon,
				hoverFilled: true,
				action: () => submitDecisionAndContinue('send-to-review', 'complete'),
				disabled: !actionAvailable('send-to-review'),
			},
])

function alreadyInState(outcome: OutcomeAction) {
	if (!project.value || outcome === 'tech-review-pass' || outcome === 'tech-review-fail')
		return false
	return hasReviewDecisionState(project.value, outcome === 'project-reject' ? 'reject' : outcome)
}

function actionAvailable(outcome: OutcomeAction) {
	if (outcome === 'tech-review-pass' || outcome === 'tech-review-fail')
		return (
			(techReviewMode.value || inTechReview.value) &&
			!heldBy.value &&
			(outcome === 'tech-review-pass' ? canPassTechReview.value : canRejectTechReview.value) &&
			!generating.value &&
			advancingAction.value === undefined
		)
	if (outcome === 'project-reject')
		return (
			techReviewMode.value &&
			!heldBy.value &&
			canSubmit.value &&
			!generating.value &&
			advancingAction.value === undefined &&
			!alreadyInState('project-reject')
		)
	if (outcome === 'withhold' && techReviewMode.value) return false
	if (heldBy.value) return false
	if (outcome === 'send-to-review')
		return !alreadyInState(outcome) && !pending.value && advancingAction.value === undefined
	return (
		canSubmit.value &&
		!generating.value &&
		advancingAction.value === undefined &&
		(!alreadyInState(outcome) || (outcome === 'reject' && techReviewMode.value)) &&
		(outcome !== 'reject' || !techReviewMode.value || canRejectTechReview.value) &&
		(outcome !== 'approve' || canApprove.value)
	)
}
for (const action of ['approve', 'withhold', 'reject'] as const) {
	useReviewShortcut(
		action,
		() => {
			void submitDecisionAndContinue(action)
		},
		() => actionAvailable(action) && (action !== 'approve' || !techReviewMode.value),
	)
}

async function failLater() {
	if (!actionAvailable('reject')) return
	const id = project.value?.id
	if (!id) return
	advancingAction.value = 'fail-later'
	try {
		await navigation.completeAndNext(id)
	} finally {
		advancingAction.value = undefined
	}
}

async function submitDecisionAndContinue(outcome: OutcomeAction, after: AfterOutcome = 'next') {
	if (!actionAvailable(outcome) || advancingAction.value !== undefined) return
	const id = project.value?.id
	if (!id) return
	advancingAction.value = outcome
	try {
		const submitted = await (outcome === 'tech-review-pass'
			? submitTechReviewPass()
			: outcome === 'tech-review-fail'
				? submitTechReviewReject()
				: outcome === 'project-reject'
					? submitProjectReject()
					: submitDecision(outcome))
		if (!submitted || after === 'stay') return
		if (
			after === 'next' &&
			settings.value.get(moderationSettings.General.AutoGoNextOnReviewOutcome)
		) {
			await navigation.completeAndNext(id)
		} else {
			await queue.completeProject(id)
		}
	} finally {
		advancingAction.value = undefined
	}
}
</script>
