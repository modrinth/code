<template>
	<NewModal
		ref="modal"
		:header="target ? `Cancel scheduled ${noun}?` : undefined"
		max-width="32rem"
	>
		<div v-if="target" class="flex flex-col gap-4">
			<div class="flex items-center gap-3 rounded-xl bg-surface-2 p-3">
				<Avatar :src="target.icon_url" size="3rem" class="shrink-0 !shadow-none" />
				<div class="flex min-w-0 flex-col">
					<span class="truncate font-semibold text-contrast">{{ target.name }}</span>
					<span class="truncate text-sm text-secondary">
						{{ deadlinePassed ? 'Scheduled to be' : 'Will be' }}
						<span class="font-semibold" :class="outcomeTextClasses[target.outcome]">{{
							scheduledOutcomeLabels[target.outcome]
						}}</span
						><template v-if="target.deadline && !deadlinePassed"
							>{{ ' ' }}
							<time :datetime="target.deadline" :title="formatDateTime(target.deadline)">
								{{ formatRelativeTime(target.deadline) }}
							</time></template
						>
					</span>
				</div>
			</div>
			<p class="m-0">
				The automatic {{ noun }} will be cancelled and the project will be sent to manual review. It
				stays in the review queue until a moderator approves, withholds, or rejects it.
			</p>
			<p class="m-0 text-sm text-secondary">
				Nothing will be scheduled again for the rest of this review. Shift-click Cancel to skip this
				confirmation.
			</p>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button :disabled="cancel.isPending.value" @click="modal?.hide()">
					<XIcon aria-hidden="true" />
					Keep scheduled
				</Button>
				<Button
					type="colored"
					color="orange"
					:disabled="cancel.isPending.value"
					@click="confirmCancel"
				>
					<SpinnerIcon v-if="cancel.isPending.value" class="animate-spin" aria-hidden="true" />
					<TimerOffIcon v-else aria-hidden="true" />
					Cancel and send to review
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { SpinnerIcon, TimerOffIcon, XIcon } from '@modrinth/assets'
import { Avatar, Button, NewModal } from '@modrinth/ui'
import { computed, ref } from 'vue'

import {
	createDateFormatter,
	createRelativeTimeFormatter,
} from '~/components/project-review/format'
import {
	type ScheduledOutcome,
	scheduledOutcomeLabels,
	scheduledOutcomeNouns,
	useCancelScheduledOutcome,
} from '~/composables/moderation-outcome-schedule'

export type CancelScheduledOutcomeTarget = {
	id: string
	name: string
	icon_url: string | null | undefined
	outcome: ScheduledOutcome
	deadline: string | null | undefined
}

const outcomeTextClasses: Record<ScheduledOutcome, string> = {
	approved: 'text-green',
	withheld: 'text-orange',
	rejected: 'text-red',
}

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const target = ref<CancelScheduledOutcomeTarget>()
const noun = computed(() => (target.value ? scheduledOutcomeNouns[target.value.outcome] : ''))
const deadlinePassed = computed(() => {
	const deadline = target.value?.deadline
	return !!deadline && new Date(deadline).getTime() <= Date.now()
})

const cancel = useCancelScheduledOutcome()
const formatRelativeTime = createRelativeTimeFormatter()
const formatDateTime = createDateFormatter({
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'UTC',
})

/** Asks to confirm the cancellation, or cancels at once when the click held Shift. */
function prompt(project: CancelScheduledOutcomeTarget, event?: MouseEvent) {
	if (cancel.isPending.value) return
	if (event?.shiftKey) {
		cancel.mutate(project.id)
		return
	}
	target.value = project
	modal.value?.show(event)
}

async function confirmCancel() {
	if (!target.value) return
	const cancelled = await cancel
		.mutateAsync(target.value.id)
		.then(() => true)
		.catch(() => false)
	if (cancelled) modal.value?.hide()
}

defineExpose({
	prompt,
	pending: cancel.isPending,
	pendingProjectId: cancel.variables,
})
</script>
