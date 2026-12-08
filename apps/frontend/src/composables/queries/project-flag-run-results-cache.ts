import type { ProjectFlagRunResults } from '@modrinth/api-client'

import { dbDelete, dbGet, dbPut, FLAG_RUN_RESULTS_STORE } from '~/services/moderation/db'

/** How many finished runs keep their full results in this browser. */
const MAX_CACHED_RUNS = 3
const RECENT_KEY = '__recent'

/**
 * Full results of a finished run saved in this browser, so reloading the page does not
 * download every result again. Finished runs never change, so entries are only evicted.
 */
export async function getCachedRunResults(runId: string) {
	try {
		return await dbGet<ProjectFlagRunResults>(FLAG_RUN_RESULTS_STORE, runId)
	} catch {
		return null
	}
}

export async function setCachedRunResults(runId: string, results: ProjectFlagRunResults) {
	try {
		await dbPut(FLAG_RUN_RESULTS_STORE, runId, results)
		const recent = [runId, ...((await dbGet<string[]>(FLAG_RUN_RESULTS_STORE, RECENT_KEY)) ?? [])]
		const kept = [...new Set(recent)]
		await dbPut(FLAG_RUN_RESULTS_STORE, RECENT_KEY, kept.slice(0, MAX_CACHED_RUNS))
		await Promise.all(kept.slice(MAX_CACHED_RUNS).map((id) => dbDelete(FLAG_RUN_RESULTS_STORE, id)))
	} catch {
		// Caching is best effort; the results are still in memory.
	}
}

export async function deleteCachedRunResults(runId: string) {
	try {
		await dbDelete(FLAG_RUN_RESULTS_STORE, runId)
	} catch {
		// The entry is evicted later anyway.
	}
}
