import type { ReviewLabel } from './local-run'
import type { TuningOutcome } from './tuning/resolve-checks'

const manualReview: TuningOutcome[] = [
	'manual_review_always',
	'manual_review_high',
	'manual_review_low',
]

/** Rules outcomes that agree with each recorded review. A rejected project should be rejected or reach a moderator, not be withheld. */
export const correctOutcomes: Record<ReviewLabel['review_outcome'], readonly TuningOutcome[]> = {
	rejected: ['reject', ...manualReview],
	withheld: ['withhold', ...manualReview],
	approved: ['approved'],
}

/** Whether the rules outcome agrees with the recorded review; false when evaluation errored. */
export function isCorrect(review: ReviewLabel['review_outcome'], outcome: TuningOutcome | null) {
	return outcome !== null && correctOutcomes[review].includes(outcome)
}

/** Whether the rules would deal with the project more leniently than moderators did: approving a rejected or withheld project, or only withholding a rejected one. */
export function isLetThrough(review: ReviewLabel['review_outcome'], outcome: TuningOutcome | null) {
	if (review === 'rejected') return outcome === 'approved' || outcome === 'withhold'
	if (review === 'withheld') return outcome === 'approved'
	return false
}

export type ReviewMatch = 'matches' | 'let_through' | 'too_strict'

/** How the rules outcome compares with the recorded review; null when evaluation errored or the rules send the project to manual review. */
export function reviewMatch(
	review: ReviewLabel['review_outcome'],
	outcome: TuningOutcome | null,
): ReviewMatch | null {
	if (outcome === null || manualReview.includes(outcome)) return null
	if (isCorrect(review, outcome)) return 'matches'
	return isLetThrough(review, outcome) ? 'let_through' : 'too_strict'
}
