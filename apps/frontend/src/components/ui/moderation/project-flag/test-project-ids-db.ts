const TEST_PROJECT_LISTS_DB = 'modrinth-moderation-test-project-lists'
const TEST_PROJECT_LISTS_STORE = 'lists'
const TEST_PROJECT_LIST_ACCOUNTS_STORE = 'accounts'

function openTestProjectListsDatabase(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		if (!globalThis.indexedDB) {
			reject(new Error('IndexedDB unavailable'))
			return
		}
		const request = indexedDB.open(TEST_PROJECT_LISTS_DB, 1)
		request.onupgradeneeded = () => {
			request.result.createObjectStore(TEST_PROJECT_LISTS_STORE)
			request.result.createObjectStore(TEST_PROJECT_LIST_ACCOUNTS_STORE)
		}
		request.onsuccess = () => resolve(request.result)
		request.onerror = () => reject(request.error)
	})
}

export async function withTestProjectListStores<T>(
	operation: (lists: IDBObjectStore, accounts: IDBObjectStore) => Promise<T>,
): Promise<T> {
	const db = await openTestProjectListsDatabase()
	try {
		const tx = db.transaction(
			[TEST_PROJECT_LISTS_STORE, TEST_PROJECT_LIST_ACCOUNTS_STORE],
			'readwrite',
		)
		const committed = new Promise<void>((resolve, reject) => {
			tx.oncomplete = () => resolve()
			tx.onabort = () => reject(tx.error ?? new Error('Project list changes were canceled'))
		})
		try {
			const [result] = await Promise.all([
				operation(
					tx.objectStore(TEST_PROJECT_LISTS_STORE),
					tx.objectStore(TEST_PROJECT_LIST_ACCOUNTS_STORE),
				),
				committed,
			])
			return result
		} catch (error) {
			try {
				tx.abort()
			} catch {
				// IndexedDB may have already aborted the transaction.
			}
			throw error
		}
	} finally {
		db.close()
	}
}
