import assert from 'node:assert/strict'
import { test } from 'node:test'

import {
	createLocalRunStore,
	type LocalRunStorage,
	parseLocalRun,
	runDisplayName,
	withoutIssues,
} from './local-run.ts'

function runJson(extra: Record<string, unknown> = {}) {
	return JSON.stringify({
		id: 'ME1TASWL',
		ruleset_id: null,
		...extra,
		results: [
			{
				project: { id: 'AABBCCDD', title: 'Example' },
				error: null,
				num_flags: 0,
				effective_flags: [],
				rules: {},
				review_outcome: 'approved',
				issue_ids: [],
			},
		],
	})
}

function runFile(extra: Record<string, unknown> = {}, filename = 'run.json') {
	return new File([runJson(extra)], filename, { type: 'application/json' })
}

/** Storage that outlives the stores made over it, like IndexedDB across page reloads. */
function memoryStorage(): LocalRunStorage & { entries: Map<string, unknown> } {
	const entries = new Map<string, unknown>()
	return {
		entries,
		get: async <T>(key: string) => (entries.get(key) as T | undefined) ?? null,
		put: async (key, value) => void entries.set(key, structuredClone(value)),
		update: async <T>(key: string, update: (current: T | null) => T) =>
			void entries.set(key, structuredClone(update((entries.get(key) as T | undefined) ?? null))),
		delete: async (key) => void entries.delete(key),
	}
}

test('reads the optional run name', () => {
	const run = parseLocalRun(runJson({ name: '  10000 realistically balanced projects ' }))
	assert.equal(run.name, '10000 realistically balanced projects')
	assert.equal(runDisplayName(run), '10000 realistically balanced projects')
	assert.equal(run.local.results.length, 1)
})

test('renames legacy flag outcomes when a run file is read', () => {
	const legacy = (key: string, flag_outcome: string) => ({
		key,
		flag_outcome,
		reason: null,
		retain_when_resolved: false,
	})
	const json = JSON.stringify({
		id: 'ME1TASWL',
		results: [
			{
				project: { id: 'AABBCCDD', title: 'Example' },
				error: null,
				num_flags: 2,
				effective_flags: [legacy('withheld', 'withheld'), legacy('review', 'manual_review')],
				rules: {
					rule: {
						name: 'Rule',
						flags: [legacy('withheld', 'withheld'), legacy('high', 'manual_review_high')],
						log: [],
						error: null,
					},
				},
			},
		],
	})
	const [row] = parseLocalRun(json).local.results
	assert.deepEqual(
		row?.effective_flags.map((flag) => flag.flag_outcome),
		['withhold', 'manual_review_low'],
	)
	assert.deepEqual(
		row?.rules.rule?.flags.map((flag) => flag.flag_outcome),
		['withhold', 'manual_review_high'],
	)
	assert.throws(() => parseLocalRun(json.replace('"manual_review_high"', '"approved"')), {
		message:
			'Invalid project result at row 1 (project AABBCCDD): rules.rule.flags[1].flag_outcome is ' +
			'"approved", expected one of manual_review_always, reject, manual_review_high, withhold, ' +
			'manual_review_low.',
	})
})

test('names the project, field and value when a result is invalid', () => {
	const run = (row: Record<string, unknown>) =>
		JSON.stringify({
			id: 'ME1TASWL',
			results: [
				{
					project: { id: 'AABBCCDD', title: 'Example' },
					error: null,
					num_flags: 0,
					effective_flags: [],
					rules: {},
					...row,
				},
			],
		})
	const flagWhen = (op: string) => ({
		key: 'title',
		flag_outcome: 'withhold',
		reason: null,
		retain_when_resolved: false,
		flag_when: { all: [{ name: 'title.min_confidence', op, project_value: 0.4, rule_value: 0.8 }] },
	})

	assert.throws(() => parseLocalRun(run({ num_flags: undefined })), {
		message:
			'Invalid project result at row 1 (project AABBCCDD): num_flags is missing, expected a number.',
	})
	assert.throws(() => parseLocalRun(run({ effective_flags: [flagWhen('~')] })), {
		message:
			'Invalid project result at row 1 (project AABBCCDD): effective_flags[0].flag_when.all[0].op ' +
			'is "~", expected one of > >= < <= == !=.',
	})
	assert.throws(() => parseLocalRun(run({ project: { title: 'Example' } })), {
		message: 'Invalid project result at row 1: project.id is missing, expected non-empty text.',
	})
	assert.throws(() => parseLocalRun(run({ review_outcome: 'maybe', issue_ids: null })), {
		message:
			'Invalid review label for project AABBCCDD: review_outcome is "maybe", expected ' +
			'"approved", "rejected" or "withheld".',
	})
})

test('reads flags whose evidence is a plain value', () => {
	const evidenceFlag = (key: string, evidence: unknown) => ({
		key,
		flag_outcome: 'manual_review_low',
		reason: null,
		retain_when_resolved: false,
		evidence,
	})
	const flags = [
		evidenceFlag('fully_generated', 0.28),
		evidenceFlag('cracked_accounts', 'cracked accounts'),
		evidenceFlag('matches', { phrase: 'made with ai' }),
	]
	const json = JSON.stringify({
		id: 'ME1TASWL',
		results: [
			{
				project: { id: 'AABBCCDD', title: 'Example' },
				error: null,
				num_flags: 0,
				effective_flags: [],
				rules: { rule: { name: 'Rule', flags, log: [], error: null } },
			},
		],
	})
	const [row] = parseLocalRun(json).local.results
	assert.deepEqual(
		row?.rules.rule?.flags.map((flag) => flag.evidence),
		[0.28, 'cracked accounts', { phrase: 'made with ai' }],
	)
})

test('imports runs without a name and shows their ID', () => {
	for (const extra of [{}, { name: null }, { name: '' }, { name: '   ' }]) {
		const run = parseLocalRun(runJson(extra))
		assert.equal(run.name, null)
		assert.equal(runDisplayName(run), 'ME1TASWL')
		assert.equal(run.labels.get('AABBCCDD')?.review_outcome, 'approved')
	}
})

test('rejects a name that is not text', () => {
	assert.throws(() => parseLocalRun(runJson({ name: 7000 })), /run name must be text/)
})

test('saves the file name and lists it', async () => {
	const store = createLocalRunStore(memoryStorage())
	const saved = await store.save(runFile({ name: '7000 issue-skewed projects' }))
	assert.equal(saved.name, '7000 issue-skewed projects')
	const [summary] = await store.list()
	assert.equal(summary.name, '7000 issue-skewed projects')
	assert.equal(summary.runId, 'ME1TASWL')
	assert.equal((await store.load(saved.localId))?.name, '7000 issue-skewed projects')
})

test('renames a run without touching the saved file or its results', async () => {
	const storage = memoryStorage()
	const store = createLocalRunStore(storage)
	const saved = await store.save(runFile({ name: 'Original' }))
	const file = storage.entries.get(saved.localId)

	const renamed = await store.rename(saved.localId, '  Renamed run  ')
	assert.equal(renamed.name, 'Renamed run')
	assert.equal(storage.entries.get(saved.localId), file)

	const loaded = await store.load(saved.localId)
	assert.equal(loaded?.name, 'Renamed run')
	assert.equal(loaded?.id, saved.id)
	assert.deepEqual(loaded?.local, saved.local)
	assert.deepEqual([...(loaded?.labels ?? [])], [...saved.labels])
})

test('clearing the name falls back to the run ID', async () => {
	const store = createLocalRunStore(memoryStorage())
	const saved = await store.save(runFile({ name: 'Named' }))
	await store.rename(saved.localId, '   ')
	const loaded = await store.load(saved.localId)
	assert.equal(loaded?.name, null)
	assert.equal(runDisplayName(loaded!), 'ME1TASWL')
	assert.equal((await store.list())[0].name, null)
})

test('keeps an edited name after a reload', async () => {
	const storage = memoryStorage()
	const saved = await createLocalRunStore(storage).save(runFile())
	await createLocalRunStore(storage).rename(saved.localId, 'Balanced sample')

	const reloaded = createLocalRunStore(storage)
	assert.equal((await reloaded.load(saved.localId))?.name, 'Balanced sample')
	assert.equal((await reloaded.list())[0].name, 'Balanced sample')
})

test('lists runs saved before names were stored without a name', async () => {
	const storage = memoryStorage()
	const saved = await createLocalRunStore(storage).save(runFile({ name: 'Ignored' }))
	const index = storage.entries.get('index') as Record<string, unknown>[]
	storage.entries.set(
		'index',
		index.map(({ name: _name, ...entry }) => entry),
	)
	const store = createLocalRunStore(storage)
	assert.equal((await store.list())[0].name, null)
	assert.equal((await store.load(saved.localId))?.name, null)
})

test('drops issues and their toggles from a review', () => {
	const label = {
		review_outcome: 'rejected' as const,
		issue_ids: ['tech-review-unsafe-functionality', 'title-similarities'],
		issue_toggle_ids: new Map([
			['tech-review-unsafe-functionality', ['tech-review-safety-changes']],
			['title-similarities', ['title-similarities-fork']],
		]),
	}
	const dropped = new Set(['tech-review-unsafe-functionality'])
	assert.deepEqual(withoutIssues(label, dropped), {
		review_outcome: 'rejected',
		issue_ids: ['title-similarities'],
		issue_toggle_ids: new Map([['title-similarities', ['title-similarities-fork']]]),
	})
	assert.deepEqual(withoutIssues({ review_outcome: 'approved', issue_ids: null }, dropped), {
		review_outcome: 'approved',
		issue_ids: null,
	})
})
