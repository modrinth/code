<template>
	<div
		class="flex shrink-0 items-center gap-2 rounded-xl border border-blue bg-highlight-blue p-2.5 pl-3"
		role="status"
	>
		<TimerIcon class="size-5 shrink-0 text-blue" aria-hidden="true" />
		<span class="min-w-0 grow break-words text-contrast">
			Project {{ due ? 'is scheduled to be' : 'will be' }}
			<span class="font-semibold" :class="outcomeTextClasses[outcome]">{{
				scheduledOutcomeLabels[outcome]
			}}</span
			><template v-if="!due"
				>{{ ' ' }}
				<time :datetime="deadline" :title="formatDateTime(deadline)">
					{{ formatRelativeTime(deadline) }}
				</time></template
			>
		</span>
		<Button
			v-tooltip="cancelScheduledOutcomeLabel(outcome)"
			type="quiet"
			color="orange"
			interaction="filled"
			size="sm"
			:disabled="cancelModal?.pending || disabled"
			@click="promptCancel"
		>
			<SpinnerIcon v-if="cancelModal?.pending" class="animate-spin" aria-hidden="true" />
			<TimerOffIcon v-else aria-hidden="true" />
			Cancel
		</Button>
		<CancelScheduledOutcomeModal ref="cancelModal" />
	</div>
</template>

<script setup lang="ts">
import { SpinnerIcon, TimerIcon, TimerOffIcon } from '@modrinth/assets'
import { Button } from '@modrinth/ui'
import { useTemplateRef } from 'vue'

import CancelScheduledOutcomeModal from '~/components/ui/moderation/CancelScheduledOutcomeModal.vue'
import {
	cancelScheduledOutcomeLabel,
	type ScheduledOutcome,
	scheduledOutcomeLabels,
} from '~/composables/moderation-outcome-schedule'

import { createDateFormatter, createRelativeTimeFormatter } from '../format'

const props = defineProps<{
	project: { id: string; name: string; icon_url?: string | null }
	outcome: ScheduledOutcome
	deadline: string
	due: boolean
	disabled: boolean
}>()

const outcomeTextClasses: Record<ScheduledOutcome, string> = {
	approved: 'text-green',
	withheld: 'text-orange',
	rejected: 'text-red',
}

const cancelModal = useTemplateRef('cancelModal')
function promptCancel(event: MouseEvent) {
	cancelModal.value?.prompt(
		{
			id: props.project.id,
			name: props.project.name,
			icon_url: props.project.icon_url,
			outcome: props.outcome,
			deadline: props.deadline,
		},
		event,
	)
}
const formatRelativeTime = createRelativeTimeFormatter()
const formatDateTime = createDateFormatter({
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'UTC',
})
</script>
