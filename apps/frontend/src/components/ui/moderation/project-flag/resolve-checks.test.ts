import assert from 'node:assert/strict'
import { test } from 'node:test'

import type {
	Check,
	FlagCondition,
	FlagOutcome,
	LegacyFlagCondition,
	ProjectFlagRunResult,
} from '@modrinth/api-client'

import { isTuningEnabled } from './flag-builder.ts'
import {
	candidateResult,
	conditionMatches,
	flagCondition,
	flagPasses,
	normalizeFlagOutcome,
	projectOutcome,
	resolveFlagCondition,
} from './resolve-checks.ts'
import { previewResult } from './run-preview.ts'
import { parseThresholdJson, thresholdJsonKeys } from './run-results/tuning/threshold-json.ts'
import { updateThresholdSource } from './run-results/tuning/threshold-source.ts'
import { collectTuningParameters, countMatching, type Parameter } from './tuning-parameters.ts'

const score: Check = {
	param: 'score',
	op: '>',
	value: 0.91,
	threshold: 0.95,
	passed: false,
}

test('imports flat threshold maps with rule-qualified keys for duplicate names', () => {
	const enabled: Parameter = {
		ruleId: 'a',
		ruleName: 'First rule',
		name: 'enabled',
		type: 'boolean',
		initial: true,
		ops: ['=='],
		bins: [0, 1],
	}
	const otherEnabled = { ...enabled, ruleId: 'b', ruleName: 'Second rule' }
	const mode: Parameter = {
		ruleId: 'a',
		ruleName: 'First rule',
		name: 'mode',
		type: 'string',
		initial: 'strict',
		ops: ['=='],
		values: [],
	}
	const keys = thresholdJsonKeys([enabled, otherEnabled, mode])
	assert.deepEqual([...keys.keys()], ['/a/enabled', '/b/enabled', 'mode'])
	assert.deepEqual(parseThresholdJson('{"/a/enabled": false, "mode": "relaxed"}', keys), [
		[enabled, false],
		[mode, 'relaxed'],
	])
	assert.throws(() => parseThresholdJson('{"enabled": false}', keys), /Unknown threshold/)
	assert.throws(() => parseThresholdJson('{"/a/enabled": "false"}', keys), /must be a boolean/)
	assert.throws(() => parseThresholdJson('{"mode": {}}', keys), /must be a string/)
	assert.throws(() => parseThresholdJson('[]', keys), /must be a JSON object/)
	assert.throws(() => parseThresholdJson('{', keys), /Enter valid JSON/)
})

function checkPasses(check: Check, settings: Parameters<typeof flagPasses>[1]) {
	return flagPasses({ checks: [check] }, settings)
}

test('uses saved thresholds, overrides, and each comparison operator', () => {
	assert.equal(checkPasses(score, {}), false)
	assert.equal(checkPasses(score, { score: 0.9 }), true)
	for (const [op, expected] of [
		['>', false],
		['>=', true],
		['<', false],
		['<=', true],
		['==', true],
		['!=', false],
	] as const) {
		assert.equal(checkPasses({ ...score, op }, { score: 0.91 }), expected)
		assert.equal(checkPasses({ ...score, op, value: null }, { score: 0.91 }), false)
	}
	assert.equal(
		checkPasses({ ...score, op: '==', value: false, threshold: true }, { score: false }),
		true,
	)
	assert.equal(checkPasses({ ...score, op: '<', value: false, threshold: true }, {}), true)
	assert.equal(checkPasses({ ...score, op: '>=', value: '1', threshold: 1 }, {}), false)
	assert.equal(checkPasses({ ...score, op: '>', value: '𐀀', threshold: '豈' }, {}), true)
	assert.equal(checkPasses({ ...score, param: 'constructor' }, {}), false)
})

test('combines checks with AND and accepts flags with no checks', () => {
	const age: Check = {
		param: 'age',
		op: '<=',
		value: 4,
		threshold: 7,
		passed: true,
	}
	assert.equal(flagPasses({}, {}), true)
	assert.equal(flagPasses({ checks: [] }, {}), true)
	assert.equal(flagPasses({ checks: [score, age] }, {}), false)
	assert.equal(flagPasses({ checks: [score, age] }, { score: 0.9 }), true)
	assert.equal(flagPasses({ checks: [score, age] }, { score: 0.9, age: 3 }), false)
})

test('ranks flag outcomes by precedence', () => {
	const flag = (flag_outcome: FlagOutcome) => ({ flag_outcome })
	assert.equal(projectOutcome([flag('manual_review_low'), flag('withhold')], {}), 'withhold')
	assert.equal(
		projectOutcome([flag('withhold'), flag('manual_review_high')], {}),
		'manual_review_high',
	)
	assert.equal(projectOutcome([flag('manual_review_high'), flag('reject')], {}), 'reject')
	assert.equal(
		projectOutcome([flag('reject'), flag('manual_review_always')], {}),
		'manual_review_always',
	)
})

test('prefers a known deprecated draft outcome over the mapped flag outcome', () => {
	assert.equal(
		normalizeFlagOutcome({ flag_outcome: 'manual_review_low', draft_flag_outcome: 'reject' }),
		'reject',
	)
	assert.equal(
		normalizeFlagOutcome({ flag_outcome: 'manual_review_low', draft_flag_outcome: 'withhold' }),
		'withhold',
	)
	const unknown = { flag_outcome: 'withhold', draft_flag_outcome: 'approved' } as never
	assert.equal(normalizeFlagOutcome(unknown), 'withhold')
	assert.equal(normalizeFlagOutcome({ flag_outcome: 'manual_review_low' }), 'manual_review_low')
	assert.equal(
		projectOutcome(
			[
				{ flag_outcome: 'manual_review_low', draft_flag_outcome: 'reject' },
				{ flag_outcome: 'withhold', draft_flag_outcome: 'withhold' },
			],
			{},
		),
		'reject',
	)
})

test('previews a run row with its deprecated draft outcomes', () => {
	const row: ProjectFlagRunResult = {
		project: { id: 'project', title: 'Project', slug: null, icon_url: null },
		rules: {
			rule: {
				name: 'Rule',
				flags: [
					{
						key: 'flag',
						flag_outcome: 'manual_review_low',
						draft_flag_outcome: 'reject',
						reason: null,
						retain_when_resolved: false,
						would_flag: true,
					},
				],
				log: [],
				error: null,
			},
		},
		effective_flags: [],
		num_flags: 0,
		proposed_review_outcome: null,
		error: null,
		evaluated_at: '',
	}
	const preview = previewResult(row, {})
	assert.equal(preview.outcome, 'reject')
	assert.equal(preview.proposed_review_outcome, 'rejected')
})

test('calculates approval, manual review, and withheld outcomes from passing flags', () => {
	const review = { flag_outcome: 'manual_review_low' } as const
	const withheld = { flag_outcome: 'withhold', checks: [score] } as const
	assert.equal(projectOutcome([], {}), 'approved')
	assert.equal(projectOutcome([withheld], {}), 'approved')
	assert.equal(projectOutcome([review, withheld], {}), 'manual_review_low')
	assert.equal(projectOutcome([review, withheld], { score: 0.9 }), 'withhold')
})

test('matches candidate output emitted by flags::resolve_flag_candidates with tuning enabled', () => {
	const candidates: { key: string; checks: Check[]; passed: boolean }[] = [
		{
			key: 'high_score',
			checks: [
				{ op: '>', param: 'ai_threshold', passed: true, threshold: 0.95, value: 0.97 },
				{ op: '<=', param: 'max_account_age_days', passed: true, threshold: 7, value: 7 },
			],
			passed: true,
		},
		{
			key: 'exact_boundary',
			checks: [{ op: '>', param: 'ai_threshold', passed: false, threshold: 0.95, value: 0.95 }],
			passed: false,
		},
		{
			key: 'missing_age',
			checks: [
				{ op: '!=', param: 'max_account_age_days', passed: false, threshold: 7, value: null },
			],
			passed: false,
		},
		{ key: 'always', checks: [], passed: true },
		{
			key: 'new_account',
			checks: [
				{
					op: '<=',
					param: 'new_account.max_age_hours',
					passed: false,
					threshold: 12,
					value: 2161,
				},
			],
			passed: false,
		},
	]
	for (const candidate of candidates) {
		assert.equal(flagPasses(candidate, {}), candidate.passed, candidate.key)
		for (const check of candidate.checks) {
			assert.equal(checkPasses(check, {}), check.passed, check.param)
		}
	}
})

test('patches only selected threshold literals in a rule', () => {
	const source = `import "FlagBuilder" as flags;

/* Example map
const thresholds = #{ sample: 1 };
*/

const thresholds = #{
	"ai.score": 0.95, // Keep this note
	other: true,
};

flags::resolve_flag_candidates([])`
	assert.equal(updateThresholdSource(source, { 'ai.score': 1 }), source.replace('0.95', '1.0'))
	assert.throws(() => updateThresholdSource(source, { missing: 0 }), /missing/)
	assert.throws(() => updateThresholdSource(source, { 'ai.score': false }), /type/)
})

test('keeps identically named thresholds scoped to their rules', () => {
	const results: ProjectFlagRunResult[] = [
		{
			project: { id: 'project', title: 'Project', slug: null, icon_url: null },
			rules: Object.fromEntries(
				(
					[
						['a', 'First rule', 0.8],
						['b', 'Second rule', 0.95],
					] as const
				).map(([id, name, threshold]) => [
					id,
					{
						name,
						flags: [
							{
								key: 'score',
								flag_outcome: 'manual_review_low' as const,
								reason: null,
								retain_when_resolved: false,
								checks: [{ ...score, threshold }],
							},
						],
						log: [],
						error: null,
					},
				]),
			),
			effective_flags: [],
			num_flags: 0,
			proposed_review_outcome: null,
			error: null,
			evaluated_at: '',
		},
	]
	const { parameters } = collectTuningParameters(results)
	assert.deepEqual(
		parameters.map(({ ruleId, name, initial }) => [ruleId, name, initial]),
		[
			['a', 'score', 0.8],
			['b', 'score', 0.95],
		],
	)
})

test('resolves nested conditions after overriding a threshold', () => {
	const disabled: Check = {
		param: 'enabled',
		op: '==',
		value: true,
		threshold: false,
		passed: false,
	}
	const falseMatch: Check = {
		param: 'fallback',
		op: '==',
		value: false,
		threshold: false,
		passed: true,
	}
	const missing: Check = {
		param: 'missing',
		op: '!=',
		value: null,
		threshold: false,
		passed: false,
	}
	const condition: LegacyFlagCondition = {
		kind: 'all',
		passed: false,
		conditions: [{ kind: 'any', passed: true, conditions: [disabled, falseMatch, missing] }, score],
	}
	assert.equal(flagPasses({ flag_when: condition }, {}), false)
	assert.equal(flagPasses({ flag_when: condition }, { score: 0.9 }), true)
	assert.equal(flagPasses({ flag_when: condition }, { score: 0.9, fallback: true }), false)
	assert.equal(
		flagPasses({ flag_when: condition }, { score: 0.9, fallback: true, enabled: true }),
		true,
	)
	assert.equal(
		projectOutcome([{ flag_when: condition, flag_outcome: 'withhold' }], { score: 0.9 }),
		'withhold',
	)
	const normalized = flagCondition({ flag_when: condition })
	assert.ok(normalized && 'all' in normalized)
	const resolved = resolveFlagCondition(normalized, { score: 0.9, fallback: true })
	assert.ok('all' in resolved)
	assert.deepEqual(resolved.all[1], {
		name: 'score',
		project_value: 0.91,
		op: '>',
		rule_value: 0.9,
	})
	assert.equal(conditionMatches(resolved.all[0]), false)
	assert.equal(conditionMatches(resolved), false)
	assert.equal(condition.conditions[1].passed, false)
})

test('collects tunable values only from the current condition when both fields exist', () => {
	const condition: LegacyFlagCondition = {
		kind: 'all',
		passed: false,
		conditions: [
			score,
			{
				kind: 'any',
				passed: true,
				conditions: [{ param: 'enabled', op: '==', value: false, threshold: false, passed: true }],
			},
		],
	}
	const result: ProjectFlagRunResult = {
		project: { id: 'project', title: 'Project', slug: null, icon_url: null },
		rules: {
			rule: {
				name: 'Rule',
				flags: [
					{
						key: 'flag',
						flag_outcome: 'manual_review_low',
						reason: null,
						retain_when_resolved: false,
						flag_when: condition,
						checks: [{ ...score, param: 'legacy_only' }],
					},
				],
				log: [],
				error: null,
			},
		},
		effective_flags: [],
		num_flags: 0,
		proposed_review_outcome: null,
		error: null,
		evaluated_at: '',
	}
	assert.deepEqual(
		collectTuningParameters([result]).parameters.map(({ name, initial }) => [name, initial]),
		[
			['enabled', false],
			['score', 0.95],
		],
	)
})

test('evaluates current conditions without stored results and preserves explicit candidate outcomes', () => {
	const condition: FlagCondition = {
		all: [
			{ name: 'files', project_value: 0, op: '>', rule_value: 0 },
			{
				any: [
					{ name: 'category', project_value: false, op: '==', rule_value: false },
					{ name: 'absent', project_value: null, op: '!=', rule_value: true },
				],
			},
		],
	}
	assert.equal(flagPasses({ flag_when: condition }, {}), false)
	assert.equal(flagPasses({ flag_when: condition }, { files: -1 }), true)
	assert.equal(flagPasses({ flag_when: condition }, { files: -1, category: true }), false)
	assert.equal(candidateResult({ would_flag: false, passed: true }), false)
	assert.equal(candidateResult({ passed: true }), true)
	assert.equal(flagPasses({ would_flag: false }, {}), false)
	assert.equal(flagPasses({}, {}), true)
})

test('counts recorded values that match a threshold for each operator', () => {
	const values = [0.1, 0.5, 0.5, 0.8, 0.9]
	const expected = { '>': 2, '>=': 4, '<': 1, '<=': 3, '==': 2, '!=': 3 } as const
	for (const [op, count] of Object.entries(expected)) {
		assert.equal(countMatching(values, op as keyof typeof expected, 0.5), count, op)
		assert.equal(
			countMatching(values, op as keyof typeof expected, 0.5),
			values.filter((value) =>
				conditionMatches({
					name: 'x',
					op: op as keyof typeof expected,
					project_value: value,
					rule_value: 0.5,
				}),
			).length,
			op,
		)
		assert.equal(
			countMatching(values, op as keyof typeof expected, 0.5, 1, 4),
			countMatching(values.slice(1, 4), op as keyof typeof expected, 0.5),
			op,
		)
	}
	assert.equal(countMatching([], '>', 1), 0)
})

test('partitions histogram observations at exact bin boundaries', () => {
	const rows: ProjectFlagRunResult[] = [0, 1, 1, 1.25, 48].map((value, index) => ({
		project: { id: String(index), title: 'Project', slug: null, icon_url: null },
		rules: {
			rule: {
				name: 'Rule',
				flags: [
					{
						key: 'score',
						flag_outcome: 'manual_review_low',
						reason: null,
						retain_when_resolved: false,
						checks: [{ ...score, value, threshold: 1 }],
					},
				],
				log: [],
				error: null,
			},
		},
		effective_flags: [],
		num_flags: 0,
		proposed_review_outcome: null,
		error: null,
		evaluated_at: '',
	}))
	const [parameter] = collectTuningParameters(rows).parameters
	assert.ok(parameter.type === 'number')
	const { bins, observed, step } = parameter
	assert.deepEqual(bins[0], { min: 0, max: 1, start: 0, end: 1 })
	assert.deepEqual(bins[1], { min: 1, max: 2, start: 1, end: 4 })
	assert.equal(countMatching(observed, '>', 1, bins[1].start, bins[1].end), 1)
	assert.equal(countMatching(observed, '==', 1, bins[1].start, bins[1].end), 2)
	assert.equal(bins.at(-1)?.end, observed.length)
	assert.ok(step <= (parameter.max - parameter.min) / 2000)
})

test('detects a top-level tuning flag in FlagBuilder', () => {
	assert.equal(isTuningEnabled('const tuning = true;\nfn x() {}'), true)
	assert.equal(isTuningEnabled('export let tuning = true;'), true)
	assert.equal(isTuningEnabled('const tuning = false;'), false)
	assert.equal(isTuningEnabled('// const tuning = true;\nconst tuning = false;'), false)
	assert.equal(isTuningEnabled('/*\nconst tuning = true;\n*/'), false)
	assert.equal(isTuningEnabled('const note = "\nconst tuning = true;";'), false)
})
