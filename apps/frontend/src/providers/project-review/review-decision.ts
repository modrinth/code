import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'

import { sendThreadReply, type ThreadReply } from '~/helpers/thread-issues'

export type FacetUpdate = {
	id: string
	data: Labrinth.Threads.v3.EditThreadIssueFacet
}

export type ReviewDecisionAction =
	| 'approve'
	| 'withhold'
	| 'reject'
	| 'send-to-review'
	| 'withdraw-from-review'

type ReviewState = {
	reviewOutcome?: Labrinth.Projects.v3.SetReviewOutcome
	inReview?: boolean
}

/** Project review state each moderator decision moves the project into. */
export const reviewDecisionStates: Record<ReviewDecisionAction, ReviewState> = {
	approve: { reviewOutcome: 'approved' },
	withhold: { reviewOutcome: 'withheld' },
	reject: { reviewOutcome: 'rejected' },
	'send-to-review': { inReview: true },
	'withdraw-from-review': { inReview: false },
}

/** Whether the project is already in the state the given decision would move it into. */
export function hasReviewDecisionState(
	project: Pick<Labrinth.Projects.v3.Project, 'in_review' | 'review_outcome'>,
	action: ReviewDecisionAction,
): boolean {
	const { reviewOutcome, inReview } = reviewDecisionStates[action]
	if (inReview !== undefined) return project.in_review === inReview
	return !project.in_review && project.review_outcome === reviewOutcome
}

export interface ReviewDecision extends ThreadReply, ReviewState {
	projectId: string
	techReviewVerdict?: 'unsafe'
	facetUpdates: FacetUpdate[]
	issues?: Labrinth.Threads.v3.NewThreadIssues
	issuesMessage?: string
}

export class ReviewIssuesError extends Error {
	constructor(
		readonly mode: 'message' | 'issues',
		cause: unknown,
	) {
		super(cause instanceof Error ? cause.message : String(cause), { cause })
	}
}

/** Applies a review's findings and optional status change. */
export async function applyReviewDecision(
	decision: ReviewDecision,
	client: Pick<AbstractModrinthClient, 'labrinth'>,
	assertCurrent: () => void,
	onMessageSent: () => void,
): Promise<void> {
	const threads = client.labrinth.threads_v3
	const approving = decision.reviewOutcome === 'approved'
	async function updateFacets() {
		for (const facet of decision.facetUpdates) {
			assertCurrent()
			await threads.editIssueFacet(facet.id, facet.data)
		}
	}
	assertCurrent()
	if (approving) await updateFacets()
	assertCurrent()
	// Send thread messages after the status change so they appear below its message in the thread.
	if (decision.techReviewVerdict) {
		await client.labrinth.tech_review_internal.submitProject(decision.projectId, {
			verdict: decision.techReviewVerdict,
		})
	} else {
		const edit: Labrinth.Projects.v3.EditProjectRequest = {}
		if (decision.reviewOutcome !== undefined) edit.review_outcome = decision.reviewOutcome
		if (decision.inReview !== undefined) edit.in_review = decision.inReview
		if (decision.reviewOutcome !== undefined && decision.body.trim()) {
			edit.review_reason = decision.body.trim()
		}
		if (Object.keys(edit).length > 0) {
			await client.labrinth.projects_v3.edit(decision.projectId, edit)
		}
	}
	assertCurrent()
	if (decision.body.trim()) {
		await sendThreadReply(decision, client, assertCurrent)
		onMessageSent()
	}
	if (decision.issues) {
		assertCurrent()
		try {
			await threads.createIssues(decision.threadId, decision.issues)
		} catch (error) {
			throw new ReviewIssuesError('issues', error)
		}
	}
	if (decision.issuesMessage) {
		assertCurrent()
		try {
			await sendThreadReply(
				{
					threadId: decision.threadId,
					body: decision.issuesMessage,
					images: [],
					privateMessage: false,
				},
				client,
				assertCurrent,
			)
		} catch (error) {
			throw new ReviewIssuesError('message', error)
		}
	}
	if (!approving) await updateFacets()
	assertCurrent()
}
