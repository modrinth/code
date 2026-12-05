import type {
	AbstractModrinthClient,
	Labrinth,
	PersistedProjectFlag,
	ProjectFlagRule,
	ProjectFlagRunResult,
} from '@modrinth/api-client'

import { fetchSegmentedWith } from '~/utils/fetch-helpers'

import {
	compareProjectIds,
	evaluateTestProjects,
	formatRequestError,
	projectBatches,
	ruleEvaluationBatchSize,
} from '../test-projects'
import { wouldFlag } from '../tuning/resolve-checks'

type TestedRule = ProjectFlagRunResult['rules'][string]

const activeRuns = new Map<string, AbortController>()

export function cancelFlagBatchTest(id: string) {
	const controller = activeRuns.get(id)
	if (!controller) return false
	controller.abort()
	return true
}

export interface FlagBatchTest {
	id: string
	listName: string
	ruleCount: number
	started_at: string
	completed_at: string
	status: 'completed' | 'canceled'
	projectCount?: number
	num_scanned: number
	num_errors: number
	num_flagged: number
	num_no_flags: number
	approvedCount: number
	local: {
		results: ProjectFlagRunResult[]
		projects: Labrinth.Projects.v3.Project[]
	}
}

export interface LiveFlagBatchTest extends Omit<FlagBatchTest, 'completed_at' | 'status'> {
	status: { running: { num_queued: number } } | 'failed'
	progress: { completed: number; total: number; elapsedMs: number }
	projectCount: number
	canceling?: boolean
	error?: string
}

export interface FlagBatchRequest {
	run: LiveFlagBatchTest
	projectIds: string[]
	rules: ProjectFlagRule[]
}

export function createFlagBatchTest(
	listName: string,
	projectCount: number,
	ruleCount: number,
): LiveFlagBatchTest {
	return {
		id: crypto.randomUUID(),
		listName,
		ruleCount,
		started_at: new Date().toISOString(),
		status: { running: { num_queued: projectCount } },
		progress: { completed: 0, total: projectCount * ruleCount, elapsedMs: 0 },
		projectCount,
		...summarizeResults([]),
		local: { results: [], projects: [] },
	}
}

export function estimateFlagBatchTimeLeft(run: LiveFlagBatchTest, history: FlagBatchTest[]) {
	const { completed, total, elapsedMs } = run.progress
	const remaining = total - completed
	if (run.status === 'failed' || remaining <= 0) return undefined

	const recentRates = history
		.filter(
			(previous) =>
				previous.status === 'completed' &&
				previous.ruleCount === run.ruleCount &&
				previous.num_scanned > 0,
		)
		.sort((a, b) => b.completed_at.localeCompare(a.completed_at))
		.map((previous) => {
			const duration = Date.parse(previous.completed_at) - Date.parse(previous.started_at)
			return duration / (previous.num_scanned * previous.ruleCount)
		})
		.filter((rate) => Number.isFinite(rate) && rate > 0)
		.slice(0, 5)
		.sort((a, b) => a - b)
	const middle = Math.floor(recentRates.length / 2)
	const previousRate = recentRates.length
		? (recentRates[middle] + recentRates[Math.floor((recentRates.length - 1) / 2)]) / 2
		: 0
	const previousChecks = previousRate ? Math.min(run.projectCount, ruleEvaluationBatchSize) : 0
	const measuredChecks = elapsedMs > 0 ? completed : 0
	const sampleChecks = previousChecks + measuredChecks
	if (!sampleChecks) return undefined

	const sampleTime = previousRate * previousChecks + (measuredChecks ? elapsedMs : 0)
	return (sampleTime / sampleChecks) * remaining
}

async function prepareProject(
	client: AbstractModrinthClient,
	id: string,
	details?: Labrinth.Projects.v3.Project,
) {
	const effectiveFlags = new Map<string, PersistedProjectFlag>()
	const errors: string[] = []
	if (details) {
		try {
			const persisted = await client.labrinth.project_flags_internal.getProjectFlags(id)
			for (const flag of persisted) {
				if (flag.retain_when_resolved) {
					effectiveFlags.set(flag.key, { ...flag, active: false })
				}
			}
		} catch (failure) {
			errors.push(`Could not load retained flags: ${formatRequestError(failure)}`)
		}
	}

	return {
		project: {
			id,
			title: details?.name ?? id,
			slug: details?.slug ?? null,
			icon_url: details?.icon_url ?? null,
		},
		inReview: details?.status === 'processing',
		effectiveFlags,
		errors,
		rules: {} as Record<string, TestedRule>,
	}
}

function updateProject(
	state: Awaited<ReturnType<typeof prepareProject>>,
	ruleId: string,
	rule: TestedRule,
	isFinal: boolean,
): ProjectFlagRunResult {
	state.rules[ruleId] = rule
	if (rule.error !== null) state.errors.push(`${ruleId}: ${rule.error}`)
	for (const flag of rule.flags) {
		if (!wouldFlag(flag)) continue
		state.effectiveFlags.set(flag.key, {
			...flag,
			active: true,
			retain_when_resolved:
				flag.retain_when_resolved ||
				(state.effectiveFlags.get(flag.key)?.retain_when_resolved ?? false),
		})
	}
	const flags = [...state.effectiveFlags.values()].sort((a, b) => a.key.localeCompare(b.key))
	const error = state.errors.length ? state.errors.join('\n') : null
	let outcome: ProjectFlagRunResult['proposed_review_outcome'] = null
	if (isFinal && state.inReview && error === null) {
		if (!flags.length) outcome = 'approved'
		if (flags.some((flag) => flag.flag_outcome === 'withheld')) outcome = 'withheld'
	}

	return {
		project: state.project,
		rules: { ...state.rules },
		effective_flags: flags,
		num_flags: flags.length,
		error,
		proposed_review_outcome: outcome,
		evaluated_at: new Date().toISOString(),
	}
}

function summarizeResults(results: ProjectFlagRunResult[]) {
	return {
		num_scanned: results.length,
		num_errors: results.filter((result) => result.error !== null).length,
		num_flagged: results.filter((result) => result.num_flags > 0).length,
		num_no_flags: results.filter((result) => result.error === null && result.num_flags === 0)
			.length,
		approvedCount: results.filter((result) => result.proposed_review_outcome === 'approved').length,
	}
}

function prepareUntilCanceled<T>(request: Promise<T>, signal: AbortSignal): Promise<T> {
	return new Promise((resolve, reject) => {
		const onAbort = () => reject(signal.reason)
		signal.addEventListener('abort', onAbort, { once: true })
		void request.then(resolve, reject).finally(() => {
			signal.removeEventListener('abort', onAbort)
		})
	})
}

export async function runFlagBatchTest(
	client: AbstractModrinthClient,
	{ run, projectIds, rules }: FlagBatchRequest,
	onProgress: (run: LiveFlagBatchTest) => void,
): Promise<FlagBatchTest> {
	const controller = new AbortController()
	const { signal } = controller
	activeRuns.set(run.id, controller)
	const started = performance.now()
	const resultsById = new Map<string, ProjectFlagRunResult>()
	let projects: Labrinth.Projects.v3.Project[] = []
	let completed = 0
	let queued = projectIds.length

	try {
		projects = await prepareUntilCanceled(
			fetchSegmentedWith(projectIds, (ids) => client.labrinth.projects_v3.getMultiple(ids), 100),
			signal,
		)
		const projectsById = new Map(projects.map((project) => [project.id, project]))
		const orderedRules = [...rules].sort((a, b) => compareProjectIds(a.id, b.id))

		for (const ids of projectBatches(projectIds, ruleEvaluationBatchSize)) {
			const batch = []
			for (const group of projectBatches(ids, 4)) {
				signal.throwIfAborted()
				batch.push(
					...(await prepareUntilCanceled(
						Promise.all(group.map((id) => prepareProject(client, id, projectsById.get(id)))),
						signal,
					)),
				)
			}
			for (const [index, rule] of orderedRules.entries()) {
				signal.throwIfAborted()
				const { results, requestErrors } = await evaluateTestProjects(
					client,
					{
						project_ids: ids,
						params: rule.params,
					},
					signal,
				)
				const evaluatedById = new Map(results.map((result) => [result.project_id, result]))
				const isFinal = index === orderedRules.length - 1
				for (const project of batch) {
					const { id } = project.project
					const result = evaluatedById.get(id)
					const requestError = requestErrors.get(id)
					if (signal.aborted && !result && !requestError) continue
					const testedRule = {
						name: rule.name,
						flags: result?.flags ?? [],
						log: result?.log ?? [],
						error: result ? result.error : (requestError ?? 'No evaluation returned.'),
					}
					resultsById.set(id, updateProject(project, rule.id, testedRule, isFinal))
					completed++
					if (isFinal) queued--
				}
				signal.throwIfAborted()
				const snapshot = [...resultsById.values()]
				onProgress({
					...run,
					...summarizeResults(snapshot),
					status: { running: { num_queued: queued } },
					progress: { ...run.progress, completed, elapsedMs: performance.now() - started },
					local: { results: snapshot, projects },
				})
			}
		}
	} catch (error) {
		if (!signal.aborted) throw error
	} finally {
		activeRuns.delete(run.id)
	}

	const results = [...resultsById.values()]
	return {
		id: run.id,
		listName: run.listName,
		ruleCount: run.ruleCount,
		started_at: run.started_at,
		completed_at: new Date().toISOString(),
		status: signal.aborted ? 'canceled' : 'completed',
		projectCount: run.projectCount,
		...summarizeResults(results),
		local: { results, projects },
	}
}
