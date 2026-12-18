import { queryOptions } from '@tanstack/vue-query'

import { dbDelete, dbGet, dbPut, dbUpdate, LOCAL_FLAG_RUNS_STORE } from '~/services/moderation/db'

import { createLocalRunStore } from './local-run'

/** Run files saved in this browser's IndexedDB. */
export const localRunStore = createLocalRunStore({
	get: <T>(key: string) => dbGet<T>(LOCAL_FLAG_RUNS_STORE, key),
	put: (key, value) => dbPut(LOCAL_FLAG_RUNS_STORE, key, value),
	update: (key, update) => dbUpdate(LOCAL_FLAG_RUNS_STORE, key, update),
	delete: (key) => dbDelete(LOCAL_FLAG_RUNS_STORE, key),
})

export const localRunsKey = ['moderation', 'project-flag', 'local-runs'] as const

/** Run files saved in this browser, most recently saved first. */
export function localRunsOptions() {
	return queryOptions({
		queryKey: localRunsKey,
		queryFn: localRunStore.list,
		staleTime: Infinity,
		enabled: import.meta.client,
	})
}

/** A saved run file, read and checked again; null when it is no longer saved. */
export function localRunOptions(localId: string) {
	return queryOptions({
		queryKey: [...localRunsKey, localId] as const,
		shallow: true,
		queryFn: () => localRunStore.load(localId),
		staleTime: Infinity,
		enabled: import.meta.client,
	})
}
