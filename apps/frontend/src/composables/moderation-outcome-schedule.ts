import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import { injectModrinthClient, injectNotificationManager } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'

export type ScheduledOutcome = NonNullable<Labrinth.Moderation.Internal.OutcomeSchedule['outcome']>

export const scheduledOutcomeLabels: Record<ScheduledOutcome, string> = {
	approved: 'approved',
	withheld: 'withheld',
	rejected: 'rejected',
}

export const scheduledOutcomeNouns: Record<ScheduledOutcome, string> = {
	approved: 'approval',
	withheld: 'withhold',
	rejected: 'rejection',
}

/** Describes cancelling a scheduled outcome, which leaves the project for manual review. */
export function cancelScheduledOutcomeLabel(outcome: ScheduledOutcome) {
	return `Cancel the scheduled ${scheduledOutcomeNouns[outcome]}, and send to review`
}

export const outcomeScheduleQueryOptions = (projectId: string, client: AbstractModrinthClient) => ({
	queryKey: ['moderation-outcome-schedule', projectId] as const,
	queryFn: async () =>
		(await client.labrinth.moderation_internal.getProjectAutoApprove(projectId)).schedule,
})

/** Cancels a project's scheduled review outcome for the rest of its current review. */
export function useCancelScheduledOutcome() {
	const client = injectModrinthClient()
	const queryClient = useQueryClient()
	const { addNotification } = injectNotificationManager()

	return useMutation({
		mutationFn: (projectId: string) =>
			client.labrinth.moderation_internal.cancelProjectAutoApprove(projectId),
		onSuccess: async (schedule, projectId) => {
			queryClient.setQueryData(outcomeScheduleQueryOptions(projectId, client).queryKey, schedule)
			await queryClient.invalidateQueries({ queryKey: ['moderation-projects'] })
		},
		onError: (error) => {
			addNotification({
				title: 'Couldn’t cancel the scheduled outcome',
				text: error instanceof Error ? error.message : String(error),
				type: 'error',
			})
		},
	})
}
