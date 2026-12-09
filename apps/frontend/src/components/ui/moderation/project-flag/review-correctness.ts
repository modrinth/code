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
