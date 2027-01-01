<script setup lang="ts">
import type { FileItem, UploadState } from '@modrinth/ui'
import {
	commonMessages,
	defineMessages,
	FilePageLayout,
	injectNotificationManager,
	provideFileManager,
	ReadyTransition,
	useDebugLogger,
	useFileRouteState,
	useVIntl,
} from '@modrinth/ui'
import { type QueryKey, useQuery, useQueryClient } from '@tanstack/vue-query'
import { invoke } from '@tauri-apps/api/core'
import { computed, ref, watch } from 'vue'

import { injectInstancePage } from '@/features/instances/instance-context'
import {
	instanceKeys,
	invalidateInstanceContent,
	screenshotKeys,
} from '@/features/instances/queries'
import { worldKeys } from '@/features/worlds/queries'
import { toError } from '@/helpers/errors'
import { gameSettingsKeys } from '@/helpers/game-options'
import { get_full_path } from '@/helpers/instance'
import { syncedOptionsKeys } from '@/helpers/synced-options'
import { highlightInFolder } from '@/helpers/utils'
import { reconcileInstance } from '@/platform/app-lib/instances/commands'

const instancePage = injectInstancePage()
const queryClient = useQueryClient()
const instanceId = instancePage.instanceId

const { formatMessage } = useVIntl()
const { addNotification, handleError } = injectNotificationManager()
const debug = useDebugLogger('Files')

const messages = defineMessages({
	readOnly: {
		id: 'instance.files.managed-content-read-only',
		defaultMessage: 'Manage your installed content via the Content tab',
	},
	saveAs: {
		id: 'instance.files.save-as',
		defaultMessage: 'Save as...',
	},
	addingFiles: {
		id: 'instance.files.adding-files',
		defaultMessage: 'Adding files ({completed}/{total})',
	},
})

const instanceRootQuery = useQuery(
	computed(() => ({
		queryKey: instanceKeys.rootPath(instancePage.instanceId.value),
		networkMode: 'always' as const,
		queryFn: () => get_full_path(instancePage.instanceId.value),
		enabled: !!instancePage.instanceId.value,
		staleTime: Infinity,
	})),
)
const instanceRoot = computed(() => instanceRootQuery.data.value ?? '')
const items = ref<FileItem[]>([])
/** True until the first directory read for the current instance path finishes (initial load only). */
const firstPaintPending = ref(true)
const loading = ref(true)
const error = ref<Error | null>(null)
const routeState = useFileRouteState()
const currentPath = computed(() => routeState.currentPath.value.replace(/^\/+/, ''))

debug('setup: start, instance.id =', instanceId.value)

async function listDirectory(dirPath: string): Promise<FileItem[]> {
	return invoke('plugin:files|file_list', { instanceId: instanceId.value, path: dirPath })
}

function isReadOnly(path: string): boolean {
	const normalized = path.startsWith('/') ? path.slice(1) : path
	return (
		normalized.split('/')[0].toLowerCase() === 'mods' ||
		items.value.some((item) => item.path === normalized && item.readOnly === true)
	)
}

async function writeBytes(id: string, path: string, bytes: Uint8Array, createOnly = false) {
	await invoke('plugin:files|file_write', {
		instanceId: id,
		path,
		bytes: Array.from(bytes),
		createOnly,
	})
}

const directoryQuery = useQuery(
	computed(() => ({
		queryKey: instanceKeys.files(instancePage.instanceId.value, currentPath.value),
		networkMode: 'always' as const,
		queryFn: () => listDirectory(currentPath.value),
		enabled: !!instanceRoot.value,
		staleTime: 0,
	})),
)

watch(
	directoryQuery.data,
	(data) => {
		if (!data) return
		items.value = data
		firstPaintPending.value = false
	},
	{ immediate: true },
)
watch(directoryQuery.isFetching, (fetching) => {
	loading.value = fetching
})
watch(directoryQuery.error, (queryError) => {
	error.value = queryError
	if (queryError && !directoryQuery.data.value) items.value = []
})

await instanceRootQuery.suspense()
await directoryQuery.refetch({ cancelRefetch: false })
firstPaintPending.value = false

async function refresh() {
	debug('refresh: called, currentPath =', currentPath.value, 'instanceRoot =', instanceRoot.value)
	await queryClient.invalidateQueries({ queryKey: instanceKeys.allFiles(instanceId.value) })
}

async function handleCreateItem(name: string, type: 'file' | 'directory') {
	const id = instanceId.value
	const targetPath = currentPath.value ? `${currentPath.value}/${name}` : name
	try {
		if (type === 'directory') {
			await invoke('plugin:files|file_create_directory', {
				instanceId: id,
				path: targetPath,
			})
		} else {
			await writeBytes(id, targetPath, new Uint8Array(), true)
		}
		await changed(id, targetPath)
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.createFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleRenameItem(path: string, newName: string) {
	const id = instanceId.value
	const parentDir = path.includes('/') ? path.substring(0, path.lastIndexOf('/')) : ''
	const newPath = parentDir ? `${parentDir}/${newName}` : newName
	try {
		await invoke('plugin:files|file_rename', {
			instanceId: id,
			source: path,
			destination: newPath,
		})
		await changed(id, path, newPath)
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.renameFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleMoveItem(source: string, destination: string) {
	const id = instanceId.value
	try {
		await invoke('plugin:files|file_rename', { instanceId: id, source, destination })
		await changed(id, source, destination)
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.moveFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleDeleteItem(path: string, recursive: boolean) {
	const id = instanceId.value
	try {
		await invoke('plugin:files|file_delete', { instanceId: id, path, recursive })
		await changed(id, path)
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.deleteFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	}
}

async function handleReadFile(path: string): Promise<string> {
	const bytes = await invoke<number[]>('plugin:files|file_read', {
		instanceId: instanceId.value,
		path,
	})
	return new TextDecoder().decode(new Uint8Array(bytes))
}

async function handleReadFileAsBlob(path: string): Promise<Blob> {
	const bytes = await invoke<number[]>('plugin:files|file_read', {
		instanceId: instanceId.value,
		path,
	})
	return new Blob([new Uint8Array(bytes)])
}

async function handleWriteFile(path: string, content: string) {
	const id = instanceId.value
	await writeBytes(id, path, new TextEncoder().encode(content))
	await changed(id, path)
}

async function handleDownloadFile(path: string, _fileName: string) {
	await invoke('plugin:files|file_save_as', {
		instanceId: instanceId.value,
		filePath: path,
	})
}

const uploadState = ref<UploadState>({
	isUploading: false,
	currentFileName: null,
	currentFileProgress: 0,
	uploadedBytes: 0,
	totalBytes: 0,
	completedFiles: 0,
	totalFiles: 0,
})

async function handleUploadFiles(files: File[]) {
	const id = instanceId.value
	if (files.length === 0) return
	const directory = currentPath.value
	const written: string[] = []

	uploadState.value = {
		isUploading: true,
		currentFileName: '',
		currentFileProgress: 0,
		uploadedBytes: 0,
		totalBytes: files.reduce((sum, f) => sum + f.size, 0),
		completedFiles: 0,
		totalFiles: files.length,
	}
	try {
		for (const file of files) {
			uploadState.value.currentFileName = file.name
			const buffer = await file.arrayBuffer()
			const targetPath = directory ? `${directory}/${file.name}` : file.name
			await writeBytes(id, targetPath, new Uint8Array(buffer))
			written.push(targetPath)
			uploadState.value.completedFiles++
			uploadState.value.uploadedBytes += file.size
			uploadState.value.currentFileProgress = 1
		}
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.uploadFailedLabel),
			text: e instanceof Error ? e.message : '',
			type: 'error',
		})
	} finally {
		uploadState.value.isUploading = false
		await changed(id, ...written)
	}
}

async function handleExtractFile(path: string, override: boolean, dry: boolean) {
	const id = instanceId.value
	try {
		const result = await invoke<
			| { modpack_name: string | null; conflicting_files: string[] }
			| { roots: string[]; error: { message: string; code: string } | null }
		>('plugin:files|file_extract_zip', {
			instanceId: id,
			filePath: path,
			overrideConflicts: override,
			dryRun: dry,
		})
		if (!('roots' in result)) return result
		await changed(id, ...result.roots)
		if (result.error) throw toError(result.error)
	} catch (e) {
		addNotification({
			title: formatMessage(commonMessages.extractFailedLabel),
			text: toError(e).message,
			type: 'error',
		})
	}
}

async function changed(id: string, ...paths: string[]) {
	if (!paths.length) return
	const roots = new Set(paths.map((path) => path.replace(/^\/+/, '').split('/')[0].toLowerCase()))
	const affects = (...names: string[]) => names.some((name) => roots.has(name))
	const keys: QueryKey[] = [instanceKeys.allFiles(id)]
	if (affects('screenshots')) keys.push(screenshotKeys.instance(id), screenshotKeys.global())
	if (affects('saves', 'servers.dat')) keys.push(worldKeys.instance(id), worldKeys.recent())
	if (affects('servers.dat'))
		keys.push(syncedOptionsKeys.servers, instanceKeys.installedProjectIds(id, 'worlds'))
	if (affects('options.txt')) keys.push(gameSettingsKeys.synced, gameSettingsKeys.local(id))
	if (affects('command_history.txt')) keys.push(syncedOptionsKeys.commandHistory)

	const updates = keys.map((queryKey) => queryClient.invalidateQueries({ queryKey }))
	if (affects('mods', 'resourcepacks', 'shaderpacks', 'datapacks')) {
		updates.push(
			reconcileInstance(id, ['content'], 'mutation').then(() =>
				invalidateInstanceContent(queryClient, id),
			),
		)
	}
	await Promise.all(updates).catch((error) => handleError(toError(error)))
}

watch(instanceId, () => {
	debug('watch instance.id: changed to', instanceId.value)
	firstPaintPending.value = true
})

provideFileManager({
	isReadOnly,
	readOnlyReason: computed(() => formatMessage(messages.readOnly)),
	items,
	loading,
	error,
	currentPath,
	navigateTo: routeState.navigateTo,
	editingFile: routeState.editingFile,
	startEditing: routeState.startEditing,
	stopEditing: routeState.stopEditing,
	createItem: handleCreateItem,
	renameItem: handleRenameItem,
	moveItem: handleMoveItem,
	deleteItem: handleDeleteItem,
	readFile: handleReadFile,
	readFileAsBlob: handleReadFileAsBlob,
	writeFile: handleWriteFile,
	downloadFile: handleDownloadFile,
	uploadFiles: handleUploadFiles,
	uploadState,
	extractFile: handleExtractFile,
	refresh,
	basePath: instanceRoot,
	openInFolder: (path: string) => highlightInFolder(path),
	downloadButtonLabel: formatMessage(messages.saveAs),
	uploadingLabel: (completed: number, total: number) =>
		formatMessage(messages.addingFiles, { completed, total }),
})
</script>

<template>
	<ReadyTransition :pending="firstPaintPending">
		<div>
			<FilePageLayout :show-refresh-button="true" />
		</div>
	</ReadyTransition>
</template>
