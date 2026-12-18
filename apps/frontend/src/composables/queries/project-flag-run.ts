import type {
	AbstractModrinthClient,
	ListProjectFlagRunResultsParams,
	ProjectFlagRun,
	ProjectFlagRunResult,
	ProjectFlagRunResults,
} from '@modrinth/api-client'
import { type QueryFunctionContext, queryOptions, skipToken } from '@tanstack/vue-query'

import { isTuningRun } from '~/components/ui/moderation/project-flag/run-preview'

import { getCachedRunResults, setCachedRunResults } from './project-flag-run-results-cache'

const PAGE_LIMIT = 200
const REFRESH_INTERVAL = 10_000
const BULK_RESULTS_REFRESH_INTERVAL = 30_000
const COMPLETED_RESULTS_CACHE_TIME = 3 * 60 * 60_000

export const projectFlagRunHistoryKey = ['moderation', 'project-flag', 'runs', 'history'] as const
export const projectFlagRunActivityKey = ['moderation', 'project-flag', 'runs', 'activity'] as const
export const projectFlagHiddenRunIdsKey = ['moderation', 'project-flag', 'hidden-run-ids'] as const

/**
 * Whether a run has stopped writing results. An `unknown` status means Temporal couldn't be reached, so the run
 * may still be running.
 */
function runFinished(run: Pick<ProjectFlagRun, 'status'>) {
	return typeof run.status === 'string' && run.status !== 'unknown'
}

export function projectFlagRunActivityOptions(client: AbstractModrinthClient) {
	return queryOptions({
		queryKey: projectFlagRunActivityKey,
		queryFn: () => client.labrinth.project_flags_internal.getRunActivity(),
		refetchInterval: REFRESH_INTERVAL,
	})
}

export function projectFlagRunHistoryOptions(client: AbstractModrinthClient) {
	return queryOptions({
		queryKey: projectFlagRunHistoryKey,
		queryFn: async ({ client: queryClient, queryKey, signal }) => {
			const api = client.labrinth.project_flags_internal
			const runs = new Map<string, ProjectFlagRun>()
			for (let offset = 0; ; offset += PAGE_LIMIT) {
				signal.throwIfAborted()
				const page = await api.listRuns({ limit: PAGE_LIMIT, offset })
				for (const run of page) runs.set(run.id, run)
				if (page.length < PAGE_LIMIT) break
			}

			// Temporal can describe a new run before it appears in the visibility index.
			signal.throwIfAborted()
			const cachedRuns = queryClient.getQueryData<ProjectFlagRun[]>(queryKey) ?? []
			const missingRuns = cachedRuns.filter((run) => !runs.has(run.id))
			const describedRuns = await Promise.all(missingRuns.map(({ id }) => api.getRun(id)))
			for (const run of describedRuns) {
				if (run) runs.set(run.id, run)
			}
			// Temporal can still list a deleted run while its visibility index catches up.
			for (const id of queryClient.getQueryData<string[]>(projectFlagHiddenRunIdsKey) ?? []) {
				runs.delete(id)
			}
			return [...runs.values()].sort((a, b) => Date.parse(b.started_at) - Date.parse(a.started_at))
		},
		refetchInterval: (query) =>
			query.state.data?.some((run) => !runFinished(run)) ? REFRESH_INTERVAL : false,
	})
}

export function projectFlagRunDetailOptions(client: AbstractModrinthClient, id: string) {
	return queryOptions({
		queryKey: ['moderation', 'project-flag', 'runs', id, 'detail'] as const,
		queryFn: () => client.labrinth.project_flags_internal.getRun(id),
		refetchInterval: REFRESH_INTERVAL,
	})
}

type RunResultFilters = Omit<ListProjectFlagRunResultsParams, 'limit' | 'offset'>

function runResultsKey(run: Pick<ProjectFlagRun, 'id' | 'status'>, filters: RunResultFilters) {
	return [
		'moderation',
		'project-flag',
		'runs',
		run.id,
		'results',
		runFinished(run),
		filters,
	] as const
}

function resultsStaleTime(run: Pick<ProjectFlagRun, 'status'>) {
	return runFinished(run) ? COMPLETED_RESULTS_CACHE_TIME : REFRESH_INTERVAL
}

function bulkResultsRefreshInterval(total = 0) {
	return total > PAGE_LIMIT ? BULK_RESULTS_REFRESH_INTERVAL : REFRESH_INTERVAL
}

function bulkResultsStaleTime(run: Pick<ProjectFlagRun, 'status'>, total?: number) {
	return runFinished(run) ? COMPLETED_RESULTS_CACHE_TIME : bulkResultsRefreshInterval(total)
}

export function freshAllRunResults(
	queryClient: QueryFunctionContext['client'],
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
) {
	const query = queryClient
		.getQueryCache()
		.find<ProjectFlagRunResults>({ queryKey: runResultsKey(run, {}) })
	if (!query || query.isStaleByTime(bulkResultsStaleTime(run, query.state.data?.total))) return
	const data = query.state.data
	if (data && data.results.length === data.total) return data
}

export function projectFlagRunTuningOptions(
	client: AbstractModrinthClient,
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
) {
	return queryOptions({
		queryKey: ['moderation', 'project-flag', 'runs', run.id, 'tuning'] as const,
		queryFn: async ({ client: queryClient, signal }) => {
			const all =
				freshAllRunResults(queryClient, run) ??
				(runFinished(run) ? await getCachedRunResults(run.id) : null)
			if (all) return isTuningRun(all.results)

			// The server counts every candidate as a flag, including failed checks.
			const api = client.labrinth.project_flags_internal
			for (let offset = 0; ; offset += PAGE_LIMIT) {
				const page = await api.getRunResults(
					run.id,
					{ status: 'flagged', limit: PAGE_LIMIT, offset },
					signal,
				)
				if (isTuningRun(page.results)) return true
				if (page.results.length < PAGE_LIMIT || offset + PAGE_LIMIT >= page.total) return false
			}
		},
		staleTime: COMPLETED_RESULTS_CACHE_TIME,
		gcTime: COMPLETED_RESULTS_CACHE_TIME,
	})
}

export function projectFlagRunResultsPageOptions(
	client: AbstractModrinthClient,
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
	limit: number,
	offset: number,
	filters: RunResultFilters = {},
) {
	const done = runFinished(run)
	return queryOptions({
		queryKey: [
			'moderation',
			'project-flag',
			'runs',
			run.id,
			'results-page',
			done,
			limit,
			offset,
			filters,
		] as const,
		queryFn: async ({ client: queryClient, signal }) => {
			const page = await client.labrinth.project_flags_internal.getRunResults(
				run.id,
				{ ...filters, limit, offset },
				signal,
			)
			if (
				offset === 0 &&
				page.results.length === page.total &&
				Object.values(filters).every((value) => value === undefined)
			) {
				signal.throwIfAborted()
				queryClient.setQueryData(runResultsKey(run, {}), page)
			}
			return page
		},
		staleTime: resultsStaleTime(run),
		gcTime: done ? COMPLETED_RESULTS_CACHE_TIME : undefined,
		refetchInterval: done ? false : REFRESH_INTERVAL,
	})
}

export function projectFlagRunResultPageOffsetOptions(
	client: AbstractModrinthClient,
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
	projectId: string | undefined,
	pageSize: number,
	filters: RunResultFilters,
) {
	const done = runFinished(run)
	return queryOptions({
		queryKey: [
			'moderation',
			'project-flag',
			'runs',
			run.id,
			'result-page-offset',
			done,
			projectId,
			pageSize,
			filters,
		] as const,
		queryFn: async ({ signal }) => {
			for (let offset = 0; ; offset += PAGE_LIMIT) {
				const page = await client.labrinth.project_flags_internal.getRunResults(
					run.id,
					{ ...filters, offset, limit: PAGE_LIMIT },
					signal,
				)
				const index = page.results.findIndex(({ project }) => project.id === projectId)
				if (index >= 0) {
					return { projectId, offset: Math.floor((offset + index) / pageSize) * pageSize }
				}
				if (page.results.length < PAGE_LIMIT || offset + PAGE_LIMIT >= page.total) {
					return { projectId, offset: 0 }
				}
			}
		},
		staleTime: resultsStaleTime(run),
		gcTime: done ? COMPLETED_RESULTS_CACHE_TIME : undefined,
	})
}

export function projectFlagRunResultsProgressOptions(
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
	filters: RunResultFilters,
) {
	return queryOptions<number>({
		queryKey: [
			'moderation',
			'project-flag',
			'runs',
			run.id,
			'results-progress',
			runFinished(run),
			filters,
		],
		queryFn: skipToken,
	})
}

export function projectFlagRunResultsOptions(
	client: AbstractModrinthClient,
	run: Pick<ProjectFlagRun, 'id' | 'status'>,
	filters: RunResultFilters = {},
) {
	const done = runFinished(run)
	return queryOptions({
		queryKey: runResultsKey(run, filters),
		shallow: true,
		queryFn: async ({ client: queryClient, signal }) => {
			const { queryKey } = projectFlagRunResultsProgressOptions(run, filters)
			const setProgress = (percent: number) => queryClient.setQueryData(queryKey, percent)
			const { status, ...otherFilters } = filters
			if (status && Object.values(otherFilters).every((value) => value === undefined)) {
				const all = freshAllRunResults(queryClient, run)
				if (all) {
					const results = all.results.filter((row) => {
						switch (status) {
							case 'flagged':
								return row.effective_flags.length > 0
							case 'approvable':
								return row.proposed_review_outcome === 'approved'
							case 'errors':
								return row.error !== null
							case 'no_flags':
								return row.error === null && row.effective_flags.length === 0
						}
					})
					setProgress(100)
					return { ...all, results, total: results.length }
				}
			}
			const persist = done && Object.values(filters).every((value) => value === undefined)
			if (persist) {
				const cached = await getCachedRunResults(run.id)
				signal.throwIfAborted()
				if (cached) {
					setProgress(100)
					return cached
				}
			}
			setProgress(0)
			const api = client.labrinth.project_flags_internal
			const firstPage = await api.getRunResults(run.id, { ...filters, limit: PAGE_LIMIT }, signal)
			const results = new Map<string, ProjectFlagRunResult>(
				firstPage.results.map((result) => [result.project.id, result]),
			)
			for (let offset = PAGE_LIMIT; offset < firstPage.total; offset += PAGE_LIMIT) {
				setProgress(Math.floor((offset / firstPage.total) * 100))
				const page = await api.getRunResults(
					run.id,
					{ ...filters, limit: PAGE_LIMIT, offset },
					signal,
				)
				for (const result of page.results) results.set(result.project.id, result)
				if (page.results.length < PAGE_LIMIT) break
			}
			signal.throwIfAborted()
			setProgress(100)
			const all = { ...firstPage, results: [...results.values()] }
			if (persist) void setCachedRunResults(run.id, all)
			return all
		},
		staleTime: (query) => bulkResultsStaleTime(run, query.state.data?.total),
		gcTime: done ? COMPLETED_RESULTS_CACHE_TIME : undefined,
		refetchInterval: (query) =>
			done ? false : bulkResultsRefreshInterval(query.state.data?.total),
	})
}
