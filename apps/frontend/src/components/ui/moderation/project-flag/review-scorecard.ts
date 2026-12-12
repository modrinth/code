import type { ReviewLabel } from './local-run'
import type { TuningOutcome } from './tuning/resolve-checks'

export type Review = ReviewLabel['review_outcome']
export type AutoAction = Extract<TuningOutcome, 'reject' | 'withhold' | 'approved'>
export type ManualTier = Exclude<TuningOutcome, AutoAction>

export const reviewOrder: readonly Review[] = ['rejected', 'withheld', 'approved']
export const autoActions: readonly AutoAction[] = ['reject', 'withhold', 'approved']
export const manualTiers: readonly ManualTier[] = [
	'manual_review_always',
	'manual_review_high',
	'manual_review_low',
]

/** The recorded review that agrees with each automatic action. */
export const actionReview: Record<AutoAction, Review> = {
	reject: 'rejected',
	withhold: 'withheld',
	approved: 'approved',
}

export function isAutoAction(outcome: TuningOutcome): outcome is AutoAction {
	return (autoActions as readonly TuningOutcome[]).includes(outcome)
}

/** How the rules action compares with the recorded review: a match, a wrong call (letting a project through more leniently than moderators did, or rejecting one they did not), or only withholding a project moderators approved. */
export type CellSeverity = 'match' | 'wrong' | 'caution'

export function cellSeverity(review: Review, action: AutoAction): CellSeverity {
	const reviewStrictness = reviewOrder.indexOf(review)
	const actionStrictness = reviewOrder.indexOf(actionReview[action])
	if (actionStrictness === reviewStrictness) return 'match'
	if (actionStrictness > reviewStrictness || action === 'reject') return 'wrong'
	return 'caution'
}

/** Confusion counts for one automatic action, over auto-decided projects. A positive is a project moderators gave the matching review. */
export interface ActionScore {
	action: AutoAction
	/** The rules took this action and moderators gave the matching review. */
	truePositives: string[]
	/** The rules took this action but moderators reviewed the project differently. */
	falsePositives: string[]
	/** Moderators gave the matching review but the rules took another action. */
	falseNegatives: string[]
	/** Neither the rules nor moderators took this action. */
	trueNegatives: number
}

/** Share of the action's uses that match the review; null when the rules never took it. */
export function precision({ truePositives, falsePositives }: ActionScore) {
	const total = truePositives.length + falsePositives.length
	return total ? truePositives.length / total : null
}

export interface ReviewScorecard {
	/** Projects with a recorded review and a rules outcome. */
	counted: number
	/** Labelled projects whose evaluation errored. */
	errored: string[]
	/** Projects the rules send to any manual review tier. */
	manual: number
	scores: ActionScore[]
	/** Project ids by recorded review and automatic action. */
	matrix: Record<Review, Record<AutoAction, string[]>>
	/** Project ids by manual review tier and recorded review. */
	tiers: Record<ManualTier, Record<Review, string[]>>
}

function byKey<K extends string, V>(keys: readonly K[], value: () => V) {
	return Object.fromEntries(keys.map((key) => [key, value()])) as Record<K, V>
}

/** Scores the rules outcomes against recorded reviews: how often projects reach manual review, and how well each automatic action matches moderators on the projects it decides. */
export function scoreReviews(
	labels: ReadonlyMap<string, Pick<ReviewLabel, 'review_outcome'>>,
	outcomes: ReadonlyMap<string, TuningOutcome | null>,
): ReviewScorecard {
	const matrix = byKey(reviewOrder, () => byKey(autoActions, (): string[] => []))
	const tiers = byKey(manualTiers, () => byKey(reviewOrder, (): string[] => []))
	const errored: string[] = []
	for (const [id, { review_outcome: review }] of labels) {
		const outcome = outcomes.get(id) ?? null
		if (outcome === null) errored.push(id)
		else if (isAutoAction(outcome)) matrix[review][outcome].push(id)
		else tiers[outcome][review].push(id)
	}

	const manual = manualTiers.reduce(
		(sum, tier) =>
			sum + reviewOrder.reduce((total, review) => total + tiers[tier][review].length, 0),
		0,
	)
	const auto = reviewOrder.reduce(
		(sum, review) =>
			sum + autoActions.reduce((total, action) => total + matrix[review][action].length, 0),
		0,
	)

	const scores = autoActions.map((action): ActionScore => {
		const expectedReview = actionReview[action]
		const truePositives = matrix[expectedReview][action]
		const falsePositives = reviewOrder
			.filter((review) => review !== expectedReview)
			.flatMap((review) => matrix[review][action])
		const falseNegatives = autoActions
			.filter((other) => other !== action)
			.flatMap((other) => matrix[expectedReview][other])
		return {
			action,
			truePositives,
			falsePositives,
			falseNegatives,
			trueNegatives: auto - truePositives.length - falsePositives.length - falseNegatives.length,
		}
	})

	return { counted: auto + manual, errored, manual, scores, matrix, tiers }
}
