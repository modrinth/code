import assert from 'node:assert/strict'
import { test } from 'node:test'

import { cellSeverity, precision, type Review, scoreReviews } from './review-scorecard.ts'
import type { TuningOutcome } from './tuning/resolve-checks.ts'

function build(counts: [Review, TuningOutcome | null, number][]) {
	const labels = new Map<string, { review_outcome: Review }>()
	const outcomes = new Map<string, TuningOutcome | null>()
	for (const [review, outcome, count] of counts) {
		for (let index = 0; index < count; index++) {
			const id = `${review}-${outcome}-${index}`
			labels.set(id, { review_outcome: review })
			outcomes.set(id, outcome)
		}
	}
	return scoreReviews(labels, outcomes)
}

test('scores auto-decided projects per action and counts manual review separately', () => {
	const card = build([
		['rejected', 'reject', 190],
		['rejected', 'manual_review_high', 40],
		['rejected', 'withhold', 766],
		['rejected', 'manual_review_low', 1065],
		['rejected', 'approved', 283],
		['withheld', 'reject', 130],
		['withheld', 'manual_review_high', 23],
		['withheld', 'withhold', 663],
		['withheld', 'manual_review_low', 811],
		['withheld', 'approved', 377],
		['approved', 'reject', 233],
		['approved', 'manual_review_high', 47],
		['approved', 'withhold', 1045],
		['approved', 'manual_review_low', 2834],
		['approved', 'approved', 1014],
		['approved', null, 466],
	])

	assert.equal(card.counted, 9521)
	assert.equal(card.errored.length, 466)
	assert.equal(card.manual, 4820)
	assert.deepEqual(
		card.scores.map((score) => ({
			action: score.action,
			tp: score.truePositives.length,
			fp: score.falsePositives.length,
			fn: score.falseNegatives.length,
			tn: score.trueNegatives,
			precision: Math.round((precision(score) ?? 0) * 100),
		})),
		[
			{ action: 'reject', tp: 190, fp: 363, fn: 1049, tn: 3099, precision: 34 },
			{ action: 'withhold', tp: 663, fp: 1811, fn: 507, tn: 1720, precision: 27 },
			{ action: 'approved', tp: 1014, fp: 660, fn: 1278, tn: 1749, precision: 61 },
		],
	)
	assert.equal(card.matrix.rejected.withhold.length, 766)
	assert.equal(card.tiers.manual_review_low.approved.length, 2834)
})

test('marks lenient calls and wrong rejections as wrong, and withholding an approved project as caution', () => {
	assert.equal(cellSeverity('rejected', 'reject'), 'match')
	assert.equal(cellSeverity('rejected', 'withhold'), 'wrong')
	assert.equal(cellSeverity('rejected', 'approved'), 'wrong')
	assert.equal(cellSeverity('withheld', 'approved'), 'wrong')
	assert.equal(cellSeverity('withheld', 'reject'), 'wrong')
	assert.equal(cellSeverity('approved', 'reject'), 'wrong')
	assert.equal(cellSeverity('approved', 'withhold'), 'caution')
})
