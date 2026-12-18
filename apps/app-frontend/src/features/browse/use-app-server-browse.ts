import type { Labrinth } from '@modrinth/api-client'
import {
	CheckIcon,
	ClipboardCopyIcon,
	GlobeIcon,
	PlayIcon,
	PlusIcon,
	SpinnerIcon,
	StopCircleIcon,
} from '@modrinth/assets'
import type { ButtonMenuOption, CardAction } from '@modrinth/ui'
import { commonMessages, defineMessages, useDebugLogger, useVIntl } from '@modrinth/ui'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import type { Ref } from 'vue'
import { onUnmounted, ref, shallowRef } from 'vue'
import type { Router } from 'vue-router'

import { useAppEvent } from '@/composables/use-app-event'
import { getServerAddress } from '@/features/servers/address'
import { fetchCachedServerStatus, getFreshCachedServerStatus } from '@/features/servers/queries'
import { worldKeys } from '@/features/worlds/queries'
import { kill, list as listInstances } from '@/helpers/instance'
import { get_by_instance_id } from '@/helpers/process'
import { globalSyncedOptionsQueryOptions } from '@/helpers/synced-options'
import type { GameInstance } from '@/helpers/types'
import { addServerToInstance } from '@/platform/app-lib/worlds/commands'
import { openExternalUrl } from '@/platform/external-links'

interface BrowseServerInstance {
	id: string
	name: string
	path: string
}

interface ContextMenuHandle {
	open: (event: MouseEvent, options: ButtonMenuOption[]) => void
}

export interface UseAppServerBrowseOptions {
	instance: Readonly<Ref<BrowseServerInstance | null>>
	isFromWorlds: Readonly<Ref<boolean>>
	allInstalledIds: Readonly<Ref<Set<string>>>
	markInstalled: (projectIds: string[]) => void
	installingServerProjects: Ref<string[]>
	playServerProject: (projectId: string) => Promise<void>
	showAddServerToInstanceModal: (serverName: string, serverAddress: string) => void
	handleError: (error: unknown) => void
	router: Router
}

const messages = defineMessages({
	addToInstance: {
		id: 'app.browse.add-to-instance',
		defaultMessage: 'Add to instance',
	},
	addToInstanceName: {
		id: 'app.browse.add-to-instance-name',
		defaultMessage: 'Add to {instanceName}',
	},
	added: {
		id: 'app.browse.added',
		defaultMessage: 'Added',
	},
	alreadyAdded: {
		id: 'app.browse.already-added',
		defaultMessage: 'Already added',
	},
})

export function useAppServerBrowse(options: UseAppServerBrowseOptions) {
	const { formatMessage } = useVIntl()
	const queryClient = useQueryClient()
	const debugLog = useDebugLogger('BrowseServer')
	const globalSyncedOptionsQuery = useQuery(globalSyncedOptionsQueryOptions())
	const serverPings = shallowRef<Record<string, number | undefined>>({})
	const runningServerProjects = ref<Record<string, string>>({})
	const preparingServerProjects = ref<string[]>([])
	const lastServerHits = shallowRef<Labrinth.Search.v3.ResultSearchProject[]>([])
	const contextMenuRef = ref<ContextMenuHandle | null>(null)
	let serverPingsActive = true

	async function checkServerRunningStates(hits: Labrinth.Search.v3.ResultSearchProject[]) {
		debugLog('checkServerRunningStates', { hitCount: hits.length })
		const packs = await listInstances().catch((error) => {
			options.handleError(error)
			return []
		})
		const newRunning: Record<string, string> = {}
		for (const hit of hits) {
			const inst = packs.find((pack: GameInstance) => pack.link?.project_id === hit.project_id)
			if (inst) {
				const processes = await get_by_instance_id(inst.id).catch(() => [])
				if (Array.isArray(processes) && processes.length > 0) {
					newRunning[hit.project_id] = inst.id
				}
			}
		}
		debugLog('runningServerProjects updated', newRunning)
		runningServerProjects.value = newRunning
	}

	async function handleStopServerProject(projectId: string) {
		debugLog('handleStopServerProject', projectId)
		const instanceId = runningServerProjects.value[projectId]
		if (!instanceId) return
		await kill(instanceId).catch(() => {})
		const { [projectId]: _, ...rest } = runningServerProjects.value
		runningServerProjects.value = rest
	}

	async function handlePlayServerProject(projectId: string) {
		if (preparingServerProjects.value.includes(projectId)) return

		debugLog('handlePlayServerProject', projectId)
		preparingServerProjects.value.push(projectId)
		try {
			await options.playServerProject(projectId)
			checkServerRunningStates(lastServerHits.value)
		} finally {
			preparingServerProjects.value = preparingServerProjects.value.filter((id) => id !== projectId)
		}
	}

	async function handleAddServerToInstance(project: Labrinth.Search.v3.ResultSearchProject) {
		debugLog('handleAddServerToInstance', { projectId: project.project_id, name: project.name })
		const address = getServerAddress(project.minecraft_java_server)
		if (!address) return

		if (options.instance.value) {
			const instanceId = options.instance.value.id
			try {
				await addServerToInstance(
					instanceId,
					project.name,
					address,
					'prompt',
					project.project_id,
					project.minecraft_java_server?.content?.kind,
				)
				options.markInstalled([project.project_id])
				await queryClient.invalidateQueries({ queryKey: worldKeys.instance(instanceId) })
			} catch (error) {
				options.handleError(error)
			}
		} else {
			options.showAddServerToInstanceModal(project.name, address)
		}
	}

	async function pingServerHits(hits: Labrinth.Search.v3.ResultSearchProject[]) {
		debugLog('pingServerHits', { hitCount: hits.length })
		const pingsToFetch = hits.flatMap((hit) => {
			const address = hit.minecraft_java_server?.address
			if (!address) return []
			return [{ hit, address }]
		})
		const nextPings = { ...serverPings.value }
		for (const { hit, address } of pingsToFetch) {
			const cachedStatus = getFreshCachedServerStatus(queryClient, address)
			if (cachedStatus) {
				nextPings[hit.project_id] = cachedStatus.ping
			}
		}
		serverPings.value = nextPings

		await Promise.all(
			pingsToFetch.map(async ({ hit, address }) => {
				if (getFreshCachedServerStatus(queryClient, address)) return

				try {
					const status = await fetchCachedServerStatus(queryClient, address)
					if (!serverPingsActive) return
					serverPings.value = { ...serverPings.value, [hit.project_id]: status.ping }
				} catch (error) {
					console.error(`Failed to ping server ${address}:`, error)
					if (!serverPingsActive) return
					serverPings.value = { ...serverPings.value, [hit.project_id]: undefined }
				}
			}),
		)
	}

	function updateServerHits(hits: Labrinth.Search.v3.ResultSearchProject[]) {
		lastServerHits.value = hits
		pingServerHits(hits)
		checkServerRunningStates(hits)
	}

	function getServerModpackContent(project: Labrinth.Search.v3.ResultSearchProject) {
		const content = project.minecraft_java_server?.content
		if (content?.kind === 'modpack') {
			const { project_name, project_icon, project_id } = content
			if (!project_name) return undefined
			return {
				name: project_name,
				icon: project_icon ?? undefined,
				onclick:
					project_id !== project.project_id
						? () => {
								options.router.push(`/project/${project_id}`)
							}
						: undefined,
				showCustomModpackTooltip: project_id === project.project_id,
			}
		}
		return undefined
	}

	function getServerCardActions(
		serverResult: Labrinth.Search.v3.ResultSearchProject,
	): CardAction[] {
		const isInstalled = options.allInstalledIds.value.has(serverResult.project_id)

		if (options.isFromWorlds.value && options.instance.value) {
			return [
				{
					key: 'add-to-instance',
					label: formatMessage(isInstalled ? messages.added : messages.addToInstance),
					icon: isInstalled ? CheckIcon : PlusIcon,
					disabled: isInstalled,
					color: 'brand',
					type: 'outlined',
					onClick: () => handleAddServerToInstance(serverResult),
				},
			]
		}

		const actions: CardAction[] = []

		if (!globalSyncedOptionsQuery.data.value?.multiplayer_servers) {
			actions.push({
				key: 'add',
				label: '',
				icon: isInstalled ? CheckIcon : PlusIcon,
				disabled: isInstalled,
				circular: true,
				tooltip: isInstalled
					? formatMessage(messages.alreadyAdded)
					: options.instance.value
						? formatMessage(messages.addToInstanceName, {
								instanceName: options.instance.value.name,
							})
						: formatMessage(commonMessages.addServerToInstanceButton),
				onClick: () => handleAddServerToInstance(serverResult),
			})
		}

		if (runningServerProjects.value[serverResult.project_id]) {
			actions.push({
				key: 'stop',
				label: formatMessage(commonMessages.stopButton),
				icon: StopCircleIcon,
				color: 'red',
				type: 'outlined',
				onClick: () => handleStopServerProject(serverResult.project_id),
			})
		} else {
			const isInstalling = options.installingServerProjects.value.includes(serverResult.project_id)
			const isPreparing = preparingServerProjects.value.includes(serverResult.project_id)
			const isBusy = isInstalling || isPreparing
			actions.push({
				key: 'play',
				label: formatMessage(
					isInstalling ? commonMessages.installingLabel : commonMessages.playButton,
				),
				icon: isBusy ? SpinnerIcon : PlayIcon,
				iconClass: isBusy ? 'animate-spin' : undefined,
				disabled: isBusy,
				color: 'brand',
				type: 'outlined',
				onClick: () => handlePlayServerProject(serverResult.project_id),
			})
		}

		return actions
	}

	function handleRightClick(event: MouseEvent, result: Labrinth.Search.v3.ResultSearchProject) {
		const url = getProjectUrl(result)
		contextMenuRef.value?.open(event, [
			{
				id: 'open_link',
				label: formatMessage(commonMessages.openInModrinthButton),
				icon: GlobeIcon,
				action: () => void openExternalUrl(url),
			},
			{
				id: 'copy_link',
				label: formatMessage(commonMessages.copyLinkButton),
				icon: ClipboardCopyIcon,
				action: () => void navigator.clipboard.writeText(url),
			},
		])
	}

	useAppEvent('process', (event) => {
		debugLog('process event', event)
		if (event.event === 'finished') {
			const projectId = Object.entries(runningServerProjects.value).find(
				([, path]) => path === event.instance_id,
			)?.[0]
			if (projectId) {
				const { [projectId]: _, ...rest } = runningServerProjects.value
				runningServerProjects.value = rest
			}
		}
	})

	onUnmounted(() => {
		serverPingsActive = false
	})

	return {
		serverPings,
		contextMenuRef,
		updateServerHits,
		getServerModpackContent,
		getServerCardActions,
		handleRightClick,
	}
}

function getProjectUrl(item: Labrinth.Search.v3.ResultSearchProject) {
	const projectType = item.project_types?.[0]
	return `https://modrinth.com/${projectType ?? 'project'}/${item.slug ?? item.project_id}`
}
