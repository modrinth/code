import assert from 'node:assert/strict'
import { test } from 'node:test'

import type { DetectedIssue, ProjectFlagRunResult } from '@modrinth/api-client'

import {
	detection,
	detectionPrecision,
	detectionRecall,
	detectionStats,
	flagTargets,
	isTargetIssue,
	reviewsByIssue,
} from './issue-detection.ts'
import { parseLocalRun, type ReviewLabel } from './local-run.ts'

function review(
	review_outcome: ReviewLabel['review_outcome'],
	issue_ids: string[] | null,
	toggles?: Record<string, string[]>,
): ReviewLabel {
	return {
		review_outcome,
		issue_ids,
		...(toggles && { issue_toggle_ids: new Map(Object.entries(toggles)) }),
	}
}

const target = (issue_id: string, ...toggle_ids: string[]): DetectedIssue => ({
	issue_id,
	toggle_ids,
})

test('matches on the issue alone when a target names no toggles', () => {
	const targets = [target('title-similarities')]
	assert.equal(detection(review('rejected', ['title-similarities']), targets), 'detected')
	assert.equal(detection(review('withheld', ['summary-insufficient']), targets), 'off_target')
	assert.equal(detection(review('approved', []), targets), 'clean')
})

test('matches a target with any one of its toggles', () => {
	const targets = [
		target('title-similarities', 'title-similarities-fork', 'title-similarities-modpack'),
	]
	const reviewWith = (...toggles: string[]) =>
		review('rejected', ['title-similarities'], { 'title-similarities': toggles })

	assert.equal(detection(reviewWith('title-similarities-modpack'), targets), 'detected')
	assert.equal(
		detection(reviewWith('title-similarities-fork', 'title-similarities-other'), targets),
		'detected',
	)
	assert.equal(detection(reviewWith('title-similarities-other'), targets), 'off_target')
	assert.equal(detection(reviewWith(), targets), 'off_target')
})

test('matches when any target in the list matches', () => {
	const targets = [
		target('title-similarities', 'title-similarities-fork'),
		target('summary-insufficient'),
	]
	assert.equal(detection(review('withheld', ['summary-insufficient']), targets), 'detected')
	assert.equal(
		detection(
			review('withheld', ['title-similarities'], {
				'title-similarities': ['title-similarities-fork'],
			}),
			targets,
		),
		'detected',
	)
})

test('counts reviews whose issues could not all be identified as unknown', () => {
	const toggleTarget = [target('title-similarities', 'title-similarities-fork')]
	assert.equal(detection(review('rejected', null), [target('title-similarities')]), 'unknown')
	assert.equal(detection(review('rejected', ['title-similarities']), toggleTarget), 'unknown')
	assert.equal(
		detection(review('rejected', ['title-similarities'], { other: ['x'] }), toggleTarget),
		'unknown',
	)
	assert.equal(detection(review('rejected', []), toggleTarget), 'unknown')
	assert.equal(
		detection(review('rejected', ['title-similarities', 'summary-insufficient']), [
			...toggleTarget,
			target('summary-insufficient'),
		]),
		'detected',
		'another target can still match without the missing toggles',
	)
	assert.equal(
		detection(review('rejected', ['summary-insufficient']), toggleTarget),
		'off_target',
		'a review without the target issue needs no toggles',
	)
})

test('marks only the review issues that match a target', () => {
	const label = review('rejected', ['title-similarities', 'summary-insufficient'], {
		'title-similarities': ['title-similarities-modpack'],
	})
	const targets = [
		target('title-similarities', 'title-similarities-fork', 'title-similarities-modpack'),
	]
	assert.equal(isTargetIssue(label, 'title-similarities', targets), true)
	assert.equal(isTargetIssue(label, 'summary-insufficient', targets), false)
	assert.equal(
		isTargetIssue(label, 'title-similarities', [
			target('title-similarities', 'title-similarities-fork'),
		]),
		false,
	)
})

test('counts precision over known reviews and recall over every review with a target issue', () => {
	const labels = new Map<string, ReviewLabel>([
		['hit-1', review('rejected', ['title-similarities'])],
		['hit-2', review('withheld', ['title-similarities', 'summary-insufficient'])],
		['other', review('withheld', ['summary-insufficient'])],
		['clean', review('approved', [])],
		['unknown', review('rejected', null)],
		['missed-1', review('rejected', ['title-similarities'])],
		['missed-2', review('withheld', ['title-similarities'])],
	])
	const flagged = ['hit-1', 'hit-2', 'other', 'clean', 'unknown', 'unreviewed']
	const targets = [target('title-similarities')]
	const stats = detectionStats(flagged, targets, labels, reviewsByIssue(labels.keys(), labels))

	assert.deepEqual(stats, { detected: 2, offTarget: 1, clean: 1, unknown: 1, withTarget: 4 })
	assert.equal(detectionPrecision(stats), 0.5)
	assert.equal(detectionRecall(stats), 0.5)
})

test('counts recall only over the reviews in scope', () => {
	const labels = new Map<string, ReviewLabel>([
		['rejected', review('rejected', ['title-similarities'])],
		['approved', review('approved', ['title-similarities'])],
	])
	const targets = [target('title-similarities')]
	const stats = detectionStats(['rejected'], targets, labels, reviewsByIssue(['rejected'], labels))
	assert.equal(stats.withTarget, 1)
	assert.equal(detectionRecall(stats), 1)
})

test('has no precision or recall without known reviews or projects with a target issue', () => {
	const labels = new Map([['unknown', review('rejected', null)]])
	const stats = detectionStats(
		['unknown'],
		[target('x')],
		labels,
		reviewsByIssue(labels.keys(), labels),
	)
	assert.equal(detectionPrecision(stats), null)
	assert.equal(detectionRecall(stats), null)
})

function flagRow(id: string, flags: Record<string, DetectedIssue[] | undefined>) {
	return {
		project: { id, title: id, slug: null, icon_url: null },
		rules: {
			rule: {
				name: 'Rule',
				log: [],
				error: null,
				flags: Object.entries(flags).map(([key, detects_issues]) => ({
					key,
					flag_outcome: 'manual_review_low' as const,
					reason: null,
					retain_when_resolved: false,
					...(detects_issues && { detects_issues }),
				})),
			},
		},
		effective_flags: [],
		num_flags: 0,
		proposed_review_outcome: null,
		error: null,
		evaluated_at: '',
	} satisfies ProjectFlagRunResult
}

test('reads each flag’s targets from the run’s rule results', () => {
	const fork = target('title-similarities', 'title-similarities-fork')
	const targets = flagTargets([
		flagRow('A', { name: [fork], generic: [], legacy: undefined }),
		flagRow('B', { name: [fork, target('summary-insufficient')] }),
	])
	assert.deepEqual(targets.get('name'), [fork, target('summary-insufficient')])
	assert.deepEqual(targets.get('generic'), [])
	assert.equal(targets.has('legacy'), false)
})

test('reads review toggles from a run file’s issue list', () => {
	const row = (extra: Record<string, unknown>) => ({
		project: { id: 'AABBCCDD', title: 'Example' },
		error: null,
		num_flags: 0,
		effective_flags: [],
		rules: {},
		review_outcome: 'rejected',
		issue_ids: ['title-similarities', 'summary-insufficient'],
		...extra,
	})
	const parse = (extra: Record<string, unknown>) =>
		parseLocalRun(JSON.stringify({ id: 'RUN', results: [row(extra)] })).labels.get('AABBCCDD')

	const label = parse({
		issues: [
			{ id: 'title-similarities', toggleIds: ['title-similarities-fork'] },
			{ id: 'title-similarities', toggleIds: ['title-similarities-modpack'] },
			{ id: 'summary-insufficient' },
		],
	})
	assert.deepEqual(
		label?.issue_toggle_ids,
		new Map([['title-similarities', ['title-similarities-fork', 'title-similarities-modpack']]]),
	)
	assert.equal(parse({})?.issue_toggle_ids, undefined)
})

test('rejects run files whose flag targets are malformed', () => {
	const json = (detects_issues: unknown) =>
		JSON.stringify({
			id: 'RUN',
			results: [
				{
					project: { id: 'AABBCCDD', title: 'Example' },
					error: null,
					num_flags: 0,
					effective_flags: [],
					rules: {
						rule: {
							name: 'Rule',
							log: [],
							error: null,
							flags: [
								{
									key: 'name',
									flag_outcome: 'manual_review_low',
									reason: null,
									retain_when_resolved: false,
									detects_issues,
								},
							],
						},
					},
				},
			],
		})
	const [result] = parseLocalRun(json([target('title-similarities')])).local.results
	assert.deepEqual(result?.rules.rule?.flags[0]?.detects_issues, [target('title-similarities')])
	assert.throws(
		() => parseLocalRun(json([{ issue_id: 'title-similarities' }])),
		/detects_issues\[0\]\.toggle_ids/,
	)
})
