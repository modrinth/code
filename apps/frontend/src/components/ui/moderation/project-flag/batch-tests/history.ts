import { dbDelete, dbGetAll, dbPut, TEMPORARY_FLAG_TEST_RUN_STORE } from '~/services/moderation/db'

import type { FlagBatchTest } from './evaluation'

export function loadBatchTestHistory(accountId: string) {
	return dbGetAll<FlagBatchTest>(
		TEMPORARY_FLAG_TEST_RUN_STORE,
		IDBKeyRange.bound([accountId], [accountId, []]),
	)
}

export async function saveBatchTest(accountId: string, run: FlagBatchTest) {
	if (!globalThis.indexedDB) throw new Error('IndexedDB unavailable')
	await dbPut(TEMPORARY_FLAG_TEST_RUN_STORE, [accountId, run.id], run)
}

export async function deleteBatchTest(accountId: string, runId: string) {
	if (!globalThis.indexedDB) throw new Error('IndexedDB unavailable')
	await dbDelete(TEMPORARY_FLAG_TEST_RUN_STORE, [accountId, runId])
}
