const DB_NAME = 'modrinth-moderation'
const DB_VERSION = 7
export const FLAG_RUN_RESULTS_STORE = 'flag-run-results'
export const LOCAL_FLAG_RUNS_STORE = 'local-flag-runs'

function hasIndexedDb(): boolean {
	return typeof window !== 'undefined' && typeof indexedDB !== 'undefined'
}

function openDatabase(): Promise<IDBDatabase> {
	return new Promise((resolve, reject) => {
		const request = indexedDB.open(DB_NAME, DB_VERSION)

		request.onupgradeneeded = (event) => {
			const db = request.result
			if (event.oldVersion < 2 && db.objectStoreNames.contains('kv')) {
				db.deleteObjectStore('kv')
			}
			if (db.objectStoreNames.contains('checklist')) {
				db.deleteObjectStore('checklist')
			}
			if (!db.objectStoreNames.contains('queue')) {
				db.createObjectStore('queue')
			}
			if (db.objectStoreNames.contains('flag-test-runs')) {
				db.deleteObjectStore('flag-test-runs')
			}
			if (!db.objectStoreNames.contains(FLAG_RUN_RESULTS_STORE)) {
				db.createObjectStore(FLAG_RUN_RESULTS_STORE)
			}
			if (!db.objectStoreNames.contains(LOCAL_FLAG_RUNS_STORE)) {
				db.createObjectStore(LOCAL_FLAG_RUNS_STORE)
			}
		}

		request.onsuccess = () => resolve(request.result)
		request.onerror = () => reject(request.error ?? new Error('Failed to open IndexedDB'))
		request.onblocked = () => reject(new Error('IndexedDB open request blocked'))
	})
}

export function requestToPromise<T>(request: IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		request.onsuccess = () => resolve(request.result)
		request.onerror = () => reject(request.error ?? new Error('IndexedDB request failed'))
	})
}

export async function dbGet<T>(store: string, key: IDBValidKey): Promise<T | null> {
	if (!hasIndexedDb()) return null
	const db = await openDatabase()
	try {
		const tx = db.transaction(store, 'readonly')
		const result = await requestToPromise<T | undefined>(tx.objectStore(store).get(key))
		return result ?? null
	} finally {
		db.close()
	}
}

export async function dbPut<T>(store: string, key: IDBValidKey, value: T): Promise<void> {
	if (!hasIndexedDb()) return
	const db = await openDatabase()
	try {
		const tx = db.transaction(store, 'readwrite')
		tx.objectStore(store).put(value, key)
		await new Promise<void>((resolve, reject) => {
			tx.oncomplete = () => resolve()
			tx.onabort = () => reject(tx.error ?? new Error('IndexedDB transaction aborted'))
		})
	} finally {
		db.close()
	}
}

/**
 * Reads a value and writes `update`'s result in one transaction, so writes from other tabs can't land between
 * the read and the write. `update` must be synchronous; an error it throws aborts the transaction and is
 * rethrown.
 */
export async function dbUpdate<T>(
	store: string,
	key: IDBValidKey,
	update: (current: T | null) => T,
): Promise<void> {
	if (!hasIndexedDb()) return
	const db = await openDatabase()
	try {
		const tx = db.transaction(store, 'readwrite')
		const objectStore = tx.objectStore(store)
		let failure: unknown
		const request = objectStore.get(key)
		request.onsuccess = () => {
			try {
				objectStore.put(update((request.result as T | undefined) ?? null), key)
			} catch (cause) {
				failure = cause
				tx.abort()
			}
		}
		await new Promise<void>((resolve, reject) => {
			tx.oncomplete = () => resolve()
			tx.onabort = () => reject(failure ?? tx.error ?? new Error('IndexedDB transaction aborted'))
		})
	} finally {
		db.close()
	}
}

export async function dbDelete(store: string, key: IDBValidKey): Promise<void> {
	if (!hasIndexedDb()) return
	const db = await openDatabase()
	try {
		const tx = db.transaction(store, 'readwrite')
		tx.objectStore(store).delete(key)
		await new Promise<void>((resolve, reject) => {
			tx.oncomplete = () => resolve()
			tx.onerror = () => reject(tx.error ?? new Error('IndexedDB transaction failed'))
		})
	} finally {
		db.close()
	}
}
