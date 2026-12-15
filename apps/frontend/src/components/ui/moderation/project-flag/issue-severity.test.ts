import assert from 'node:assert/strict'
import { test } from 'node:test'

import { highestSeverity, issueSeverity, reviewIssueSeverities } from './issue-severity.ts'

function review(issues: Record<string, string[] | undefined>) {
	return {
		issue_ids: Object.keys(issues),
		issue_toggle_ids: new Map(
			Object.entries(issues).flatMap(([id, toggles]) => (toggles ? [[id, toggles]] : [])),
		),
	}
}

/** The severity of one issue on a review that has only it, with these toggles. */
const severityOf = (issue: string, toggles?: string[]) =>
	issueSeverity(issue, review({ [issue]: toggles }))

test('rates issues by their listed severity', () => {
	assert.equal(severityOf('reupload-reupload'), 'critical')
	assert.equal(severityOf('title-similarities', ['title-similarities-fork']), 'high')
	assert.equal(severityOf('versions-incorrect-additional-files'), 'high')
	assert.equal(severityOf('links'), 'low')
	assert.equal(severityOf('title-useless-info'), 'low')
})

test('leaves issues without a listed severity unrated', () => {
	assert.equal(severityOf('re-review-ignored'), 'unrated')
	assert.equal(severityOf('constructor'), 'unrated')
})

test('raises an issue one level for its raising toggle', () => {
	assert.equal(severityOf('categories-inaccurate'), 'low')
	assert.equal(severityOf('categories-inaccurate', ['categories-optimization-misused']), 'high')
	assert.equal(severityOf('description-insufficient', ['description-unfinished']), 'high')
	assert.equal(severityOf('license-no-source', ['license-fork']), 'high')
	assert.equal(severityOf('rules-ai-generated', ['rules-ai-fork']), 'critical')
	assert.equal(
		issueSeverity(
			'categories-inaccurate',
			review({
				'categories-inaccurate': [],
				'description-insufficient': ['categories-optimization-misused'],
			}),
		),
		'low',
		'a toggle only counts for the issue it was picked under',
	)
})

test('lowers disclosures raised only for wording problems', () => {
	assert.equal(severityOf('disclosures'), 'high')
	assert.equal(
		severityOf('disclosures', ['aic-disclosure-non_english', 'paid-disclosure-formatting']),
		'low',
	)
	assert.equal(
		severityOf('disclosures', ['aic-disclosure-non_english', 'ai-disclosure-missing']),
		'high',
	)
})

test('rates prohibited content by its most serious toggle', () => {
	const prohibited = (...names: string[]) =>
		severityOf(
			'rules-prohibited-content',
			names.map((name) => `rules-prohibited-content-${name}`),
		)
	assert.equal(severityOf('rules-prohibited-content'), 'critical')
	assert.equal(prohibited('objectionable'), 'critical')
	assert.equal(prohibited('profanity'), 'low')
	assert.equal(prohibited('profanity', 'false-endorsement'), 'low')
	assert.equal(prohibited('profanity', 'harmful'), 'critical')
	assert.equal(prohibited('ip-infringement'), 'high')
	assert.equal(prohibited('profanity', 'ip-infringement'), 'high')
})

test('rates piracy High over the illegal activity toggle it sits under', () => {
	const prohibited = (...names: string[]) =>
		severityOf(
			'rules-prohibited-content',
			names.map((name) => `rules-prohibited-content-${name}`),
		)
	assert.equal(prohibited('illegal-activity'), 'critical')
	assert.equal(prohibited('illegal-activity', 'illegal-activity-piracy'), 'high')
	assert.equal(
		prohibited('illegal-activity', 'illegal-activity-piracy', 'objectionable'),
		'critical',
	)
})

test('rates game version issues High alongside a loaders issue', () => {
	assert.equal(severityOf('metadata-game-versions'), 'low')
	assert.equal(
		issueSeverity(
			'metadata-game-versions',
			review({ 'metadata-game-versions': undefined, 'metadata-loaders': undefined }),
		),
		'high',
	)
})

test('lists a review’s issues most important first', () => {
	const label = review({
		links: undefined,
		're-review-ignored': undefined,
		'reupload-reupload': undefined,
		'title-similarities': undefined,
	})
	assert.deepEqual(
		reviewIssueSeverities(label).map((issue) => issue.severity),
		['critical', 'high', 'low', 'unrated'],
	)
	assert.equal(highestSeverity(['low', 'unrated', 'high']), 'high')
	assert.equal(highestSeverity([]), null)
})
