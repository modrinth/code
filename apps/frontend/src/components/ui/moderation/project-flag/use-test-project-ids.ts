import { computed, onMounted, onUnmounted, ref, watch } from 'vue'

import { requestToPromise } from '~/services/moderation/db'

import { withTestProjectListStores } from './test-project-ids-db'

export function useTestProjectIds(initialProjectId?: string) {
	const auth = useAuthState()
	const accountId = computed(() => auth.value.user?.id ?? '')
	const accounts = useState<Partial<Record<string, TestProjectLists>>>(
		'moderation-test-project-lists',
		() => ({}),
	)
	const savedLists = computed(() => accounts.value[accountId.value])
	const selectedListName = computed(() => savedLists.value?.selectedName ?? '')
	const projectIds = computed(() => savedLists.value?.lists[selectedListName.value] ?? [])
	const pending = ref(0)
	const busy = computed(() => !savedLists.value || pending.value > 0)
	const loadError = ref('')
	let channel: BroadcastChannel | undefined

	async function update(
		operation: (accountId: string) => Promise<TestProjectLists>,
		notify = false,
	) {
		const id = accountId.value
		if (!id) return
		pending.value++
		try {
			const lists = await operation(id)
			const current = accounts.value[id]
			if (!current || lists.revision > current.revision) accounts.value[id] = lists
			if (notify) channel?.postMessage(id)
		} finally {
			pending.value--
		}
	}

	async function refresh(projectId?: string) {
		const id = accountId.value
		loadError.value = ''
		try {
			await update((accountId) => loadTestProjectLists(accountId, projectId), !!projectId)
		} catch {
			if (id === accountId.value) loadError.value = 'Could not load saved project lists.'
		}
	}

	onMounted(() => {
		if (typeof BroadcastChannel !== 'undefined') {
			channel = new BroadcastChannel('modrinth-moderation-test-project-lists')
			channel.onmessage = ({ data }) => {
				if (data === accountId.value) void refresh()
			}
		}
		watch(accountId, () => void refresh(initialProjectId), { immediate: true })
	})
	onUnmounted(() => {
		channel?.close()
		channel = undefined
	})

	return {
		savedLists,
		selectedListName,
		projectIds,
		busy,
		loadError,
		reload: () => refresh(initialProjectId),
		selectList: (name: string) => update((id) => selectTestProjectList(id, name), true),
		saveList: (previousName: string, name: string, projectIds: string[]) =>
			update((id) => saveTestProjectList(id, previousName, name, projectIds), true),
	}
}

const DEFAULT_LIST = 'Default'

interface ProjectList {
	name: string
	projectIds: string[]
}

interface AccountLists {
	selectedName: string
	listNames: string[]
	revision: number
}

interface TestProjectLists extends AccountLists {
	lists: Record<string, string[]>
}

function readLegacyLists(accountId: string) {
	const namedKey = `moderation-project-flag-test-project-lists:${accountId}`
	const legacyKey = `moderation-project-flag-test-projects:${accountId}`
	const entries = new Map<string, string>()
	for (const key of [namedKey, legacyKey]) {
		const value = localStorage.getItem(key)
		if (value !== null) entries.set(key, value)
	}

	const saved = entries.get(namedKey)
	const named = saved
		? (JSON.parse(saved) as { lists: Record<string, string[]>; selectedName: string })
		: undefined
	if (named && Object.keys(named.lists).length) {
		const names = Object.keys(named.lists)
		return {
			lists: named.lists,
			selectedName: Object.hasOwn(named.lists, named.selectedName) ? named.selectedName : names[0],
			entries,
		}
	}

	const old = entries.get(legacyKey)
	const legacy = old ? (JSON.parse(old) as Partial<Record<string, string[]>>) : {}
	const legacyIds = legacy.shared ?? Object.values(legacy).flatMap((ids) => ids ?? [])
	return {
		lists: { [DEFAULT_LIST]: [...new Set(legacyIds)] },
		selectedName: DEFAULT_LIST,
		entries,
	}
}

async function snapshot(
	store: IDBObjectStore,
	accountId: string,
	account: AccountLists,
): Promise<TestProjectLists> {
	const range = IDBKeyRange.bound([accountId], [accountId, []])
	const records: ProjectList[] = await requestToPromise(store.getAll(range))
	return {
		...account,
		lists: Object.fromEntries(records.map(({ name, projectIds }) => [name, projectIds])),
	}
}

async function loadTestProjectLists(accountId: string, initialProjectId?: string) {
	const { state, migrated } = await withTestProjectListStores(async (lists, accounts) => {
		let account: AccountLists | undefined = await requestToPromise(accounts.get(accountId))
		let migrated: Map<string, string> | undefined
		if (!account) {
			const legacy = readLegacyLists(accountId)
			const entries = Object.entries(legacy.lists)
			for (const [name, projectIds] of entries) {
				lists.put({ name, projectIds }, [accountId, name])
			}
			account = {
				selectedName: legacy.selectedName,
				listNames: entries.map(([name]) => name),
				revision: 0,
			}
			accounts.put(account, accountId)
			migrated = legacy.entries
		}

		if (initialProjectId) {
			const key = [accountId, account.selectedName]
			const selected: ProjectList = await requestToPromise(lists.get(key))
			if (!selected.projectIds.includes(initialProjectId)) {
				lists.put({ ...selected, projectIds: [...selected.projectIds, initialProjectId] }, key)
				account.revision++
				accounts.put(account, accountId)
			}
		}
		return { state: await snapshot(lists, accountId, account), migrated }
	})

	for (const [key, value] of migrated ?? []) {
		try {
			if (localStorage.getItem(key) === value) localStorage.removeItem(key)
		} catch {
			// Keep the legacy copy if local storage is unavailable after migration.
		}
	}
	return state
}

async function selectTestProjectList(accountId: string, name: string) {
	return withTestProjectListStores(async (lists, accounts) => {
		const account: AccountLists = await requestToPromise(accounts.get(accountId))
		if (!account.listNames.includes(name)) throw new Error('This project list no longer exists.')
		if (account.selectedName !== name) {
			account.selectedName = name
			account.revision++
			accounts.put(account, accountId)
		}
		return snapshot(lists, accountId, account)
	})
}

async function saveTestProjectList(
	accountId: string,
	previousName: string,
	name: string,
	projectIds: string[],
) {
	return withTestProjectListStores(async (lists, accounts) => {
		const account: AccountLists = await requestToPromise(accounts.get(accountId))
		if (previousName && !account.listNames.includes(previousName)) {
			throw new Error('This project list was renamed in another view.')
		}
		if (name !== previousName && account.listNames.includes(name)) {
			throw new Error('A project list with this name already exists.')
		}
		if (name !== previousName) {
			if (previousName) lists.delete([accountId, previousName])
			account.listNames = [...account.listNames.filter((entry) => entry !== previousName), name]
		}
		lists.put({ name, projectIds: [...projectIds] }, [accountId, name])
		account.selectedName = name
		account.revision++
		accounts.put(account, accountId)
		return snapshot(lists, accountId, account)
	})
}
