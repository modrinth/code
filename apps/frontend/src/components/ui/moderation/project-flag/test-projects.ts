import {
	type AbstractModrinthClient,
	type EvalProjectFlagRuleRequest,
	type Labrinth,
	ModrinthApiError,
	ModrinthServerError,
	type ProjectFlagEvaluationResult,
} from '@modrinth/api-client'
import { queryOptions } from '@tanstack/vue-query'

const projectIdPattern = /^[A-Za-z0-9]{1,11}$/
const base62Digits = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'
const projectDetailsBatchSize = 100
export const ruleEvaluationBatchSize = 20

export function* projectBatches<T>(items: T[], batchSize: number) {
	for (let offset = 0; offset < items.length; offset += batchSize) {
		yield items.slice(offset, offset + batchSize)
	}
}

export function testProjectDetailsOptions(client: AbstractModrinthClient, ids: string[]) {
	return queryOptions({
		queryKey: ['moderation', 'project-flag', 'test-projects', ids] as const,
		queryFn: async ({ signal }) => {
			const projects: Labrinth.Projects.v2.Project[] = []
			for (const batch of projectBatches(ids, projectDetailsBatchSize)) {
				signal.throwIfAborted()
				projects.push(...(await client.labrinth.projects_v2.getMultiple(batch)))
			}
			return projects
		},
		enabled: ids.length > 0,
		staleTime: 60_000,
	})
}

export function compareProjectIds(a: string, b: string) {
	return a.length - b.length || (a < b ? -1 : Number(a > b))
}

export function normalizeProjectId(input: string) {
	return input.trim().replace(/^0+(?=.)/, '')
}

export function isProjectId(id: string) {
	if (!projectIdPattern.test(id)) return false
	const value = Array.from(id).reduce(
		(acc, digit) => acc * 62n + BigInt(base62Digits.indexOf(digit)),
		0n,
	)
	return value < 1n << 64n
}

export function isEvaluationTimeout(message: string | null | undefined) {
	return (
		!!message &&
		/<no response>\s+\[TimeoutError\]|\bETIMEDOUT\b|aborted due to timeout|project flag rule evaluation timed out|^Timed out(?::|$)/i.test(
			message,
		)
	)
}

export async function evaluateTestProjects(
	client: AbstractModrinthClient,
	request: EvalProjectFlagRuleRequest,
	signal?: AbortSignal,
) {
	const results: ProjectFlagEvaluationResult[] = []
	const requestErrors = new Map<string, string>()

	async function evaluateBatch(ids: string[], retryIds?: string[]) {
		if (signal?.aborted) return
		try {
			const evaluated = await client.labrinth.project_flags_internal.evalRule(
				{ ...request, project_ids: ids },
				signal,
			)
			for (const result of evaluated) {
				if (retryIds && isEvaluationTimeout(result.error)) {
					retryIds.push(result.project_id)
				} else {
					results.push(result)
				}
			}
		} catch (failure) {
			if (signal?.aborted) return
			const message = formatRequestError(failure)
			const status = failure instanceof ModrinthApiError ? failure.statusCode : undefined
			const timedOut =
				status === undefined
					? (failure instanceof Error && failure.name === 'TimeoutError') ||
						isEvaluationTimeout(message)
					: status === 408 || status === 504
			if (retryIds && timedOut) {
				retryIds.push(...ids)
				return
			}
			for (const id of ids) requestErrors.set(id, timedOut ? `Timed out: ${message}` : message)
		}
	}

	for (const batch of projectBatches(request.project_ids, ruleEvaluationBatchSize)) {
		if (signal?.aborted) break
		const retryIds: string[] = []
		await evaluateBatch(batch, retryIds)
		for (const retryBatch of projectBatches(retryIds, Math.ceil(batch.length / 2))) {
			await evaluateBatch(retryBatch)
		}
	}
	return { results, requestErrors }
}

export function formatRequestError(failure: unknown) {
	if (!(failure instanceof ModrinthServerError) || !failure.v1Error) {
		return failure instanceof Error && failure.message ? failure.message : 'Test request failed.'
	}

	const { description, details } = failure.v1Error
	if (details == null) return description
	const causes = Array.isArray(details) ? details : [details]
	return [
		description,
		...causes.map((cause) => (typeof cause === 'string' ? cause : JSON.stringify(cause, null, 2))),
	].join('\n')
}
