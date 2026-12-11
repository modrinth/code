import {
	type ContentDiffItem,
	defineMessages,
	getHostingServerAddress,
	injectAuth,
	injectModrinthClient,
	injectNotificationManager,
	injectPopupNotificationManager,
	serverIconImageQueryOptions,
	serverIconMetadataQueryOptions,
	type ServerPlayTarget,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import { type Ref, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { handleSevereError } from '@/composables/use-error.js'
import { injectInstanceLaunchState } from '@/features/instances/launch-state'
import {
	linkedServerMetadata,
	useLinkedServerCache,
} from '@/features/instances/linked-server/use-linked-server'
import {
	enableInstanceSandbox,
	type InstallSandboxChoice,
} from '@/features/sandbox/enable-instance-sandbox'
import { ensureManagedServerWorldExists } from '@/features/worlds/managed-server'
import { toError } from '@/helpers/errors'
import {
	install_get_shared_instance_preview,
	install_shared_instance,
	install_update_shared_instance,
	installJobInstanceId,
	type SharedInstanceUpdatePreview,
	wait_for_install_job,
} from '@/helpers/install'
import { edit_icon, get, getInstanceIconUrl, list } from '@/helpers/instance'
import { get as getCredentials } from '@/helpers/mr_auth'
import { get_by_instance_id } from '@/helpers/process'
import {
	instanceKeys,
	sharedInstanceUpdatePreviewQueryOptions,
} from '@/pages/instance/query-options'
import { cacheIconBytes } from '@/platform/app-lib/icons/commands'
import { startJoinServer } from '@/platform/app-lib/worlds/commands'
import { injectAppEvents } from '@/providers/app-events'

type LaunchTarget = ServerPlayTarget & {
	sharedInstanceId: string
	name: string
	userId: string
	icon: string | null
	iconPath: string | null
}

type SharedInstancePreview = Awaited<ReturnType<typeof install_get_shared_instance_preview>>

export type ServerPlayModals = {
	showAccountRequired: () => Promise<boolean> | undefined
	showInstallPreview: (
		preview: SharedInstancePreview,
		confirm: (choice: InstallSandboxChoice) => Promise<void>,
	) => void
	showUpdatePreview: () => void
	hideAll: () => void
}

const messages = defineMessages({
	accountChanged: {
		id: 'hosting.play.account-changed',
		defaultMessage: 'Your Modrinth account changed. Press Play server again to continue.',
	},
	worldChanged: {
		id: 'hosting.play.world-changed',
		defaultMessage:
			'This world is no longer active or has not been shared. Open the server panel and press Play server again.',
	},
	notReady: {
		id: 'hosting.play.not-ready',
		defaultMessage:
			'This instance is not available to launch. Check its installation status in your library.',
	},
	noAddress: {
		id: 'hosting.play.no-address',
		defaultMessage: 'This server does not have a connection address yet.',
	},
})

/**
 * Launches a hosting server's shared instance for the current user: installs it when missing,
 * offers an update when the server pushed new content, then joins the server once it is running.
 */
export function useServerPlay(modals: Ref<ServerPlayModals | undefined>) {
	const auth = injectAuth()
	const client = injectModrinthClient()
	const appEvents = injectAppEvents()
	const queryClient = useQueryClient()
	const router = useRouter()
	const linkedServers = useLinkedServerCache()
	const instanceLaunch = injectInstanceLaunchState()
	const { handleError } = injectNotificationManager()
	const popupNotificationManager = injectPopupNotificationManager()
	const { formatMessage } = useVIntl()
	const updateDiffs = ref<ContentDiffItem[]>([])
	const pendingUpdate = ref<{ target: LaunchTarget; instanceId: string }>()
	const activeInstall = ref<{ serverId: string; worldId: string; instanceId: string }>()

	async function cacheServerIcon(serverId: string) {
		const metadata = await queryClient.fetchQuery(serverIconMetadataQueryOptions(serverId, client))
		if (!metadata) return null
		const icon = await queryClient.fetchQuery(
			serverIconImageQueryOptions(serverId, metadata.hash, client),
		)
		const bytes = new Uint8Array(await icon.arrayBuffer())
		return await cacheIconBytes(Array.from(bytes))
	}

	async function assertAccount(target: LaunchTarget) {
		if ((await getCredentials())?.user_id !== target.userId)
			throw new Error(formatMessage(messages.accountChanged))
	}

	async function findInstance(target: LaunchTarget) {
		return (await list()).find(
			(instance) =>
				instance.shared_instance?.id === target.sharedInstanceId &&
				instance.shared_instance.linked_user_id === target.userId,
		)
	}

	async function openAndLaunch(instanceId: string, launch: () => Promise<void>) {
		await instanceLaunch.run(instanceId, async () => {
			await router.push(`/instance/${encodeURIComponent(instanceId)}`)
			const processes = await get_by_instance_id(instanceId)
			queryClient.setQueryData(
				instanceKeys.processes(instanceId),
				Array.isArray(processes) ? processes : [],
			)
			if (Array.isArray(processes) && processes.length) return
			await launch()
		})
	}

	async function join(target: LaunchTarget, instanceId: string) {
		await assertAccount(target)
		const [server, legacy] = await Promise.all([
			client.archon.servers_v1.get(target.serverId),
			client.archon.servers_v0.get(target.serverId),
		])
		if (
			!server.worlds.some(
				(world) =>
					world.id === target.worldId &&
					world.is_active &&
					world.content?.shared_instance_id === target.sharedInstanceId,
			)
		) {
			throw new Error(formatMessage(messages.worldChanged))
		}
		await assertAccount(target)
		const instance = await get(instanceId)
		if (!instance || instance.launch_blocked || instance.install_stage !== 'installed')
			throw new Error(formatMessage(messages.notReady))
		const address = getHostingServerAddress(legacy.net, server.subdomain)
		if (!address) throw new Error(formatMessage(messages.noAddress))
		await assertAccount(target)
		await ensureManagedServerWorldExists(instanceId, target.name, address)
		linkedServers.value[instanceId] = linkedServerMetadata(server, target.sharedInstanceId, address)
		await assertAccount(target)
		try {
			await startJoinServer(instanceId, address)
		} catch (error) {
			handleSevereError(error, { instanceId })
			return
		}
		queryClient.setQueryData(instanceKeys.processes(instanceId), [true])
	}

	async function playExisting(
		target: LaunchTarget,
		existing: NonNullable<Awaited<ReturnType<typeof findInstance>>>,
		approveUpdate: boolean,
	) {
		await assertAccount(target)
		if (target.iconPath && existing.icon_path !== target.iconPath) {
			await edit_icon(existing.id, target.iconPath).catch((error) => {
				console.warn('Could not update the hosting instance icon', error)
			})
		}
		if (existing.launch_blocked || existing.install_stage !== 'installed') {
			await router.push(`/instance/${encodeURIComponent(existing.id)}`)
			return
		}
		const previewKey = instanceKeys.sharedUpdatePreview(existing.id, target.userId)
		if (!approveUpdate)
			await queryClient.invalidateQueries({ queryKey: previewKey, refetchType: 'none' })
		await openAndLaunch(existing.id, async () => {
			await assertAccount(target)
			if (approveUpdate) {
				const job = await install_update_shared_instance(existing.id)
				await wait_for_install_job(appEvents, job.job_id)
				await queryClient.invalidateQueries({ queryKey: previewKey })
			} else {
				const preview = await instanceLaunch.runPreviewCheck(existing.id, () =>
					queryClient.fetchQuery(
						sharedInstanceUpdatePreviewQueryOptions(existing.id, target.userId),
					),
				)
				await assertAccount(target)
				if (preview?.updateAvailable) {
					showUpdate(target, existing.id, preview)
					return
				}
			}
			await join(target, existing.id)
		})
	}

	function invalidateInstanceQueries() {
		return queryClient.invalidateQueries(
			{
				queryKey: instanceKeys.all,
				predicate: (query) => !query.queryKey.includes('shared-update-preview'),
			},
			{ cancelRefetch: false },
		)
	}

	async function launchInstalledInstance(target: LaunchTarget, instanceId: string) {
		try {
			await assertAccount(target)
			const existing = await get(instanceId)
			if (
				!existing ||
				existing.shared_instance?.id !== target.sharedInstanceId ||
				existing.shared_instance?.linked_user_id !== target.userId ||
				existing.launch_blocked ||
				existing.install_stage !== 'installed'
			)
				throw new Error(formatMessage(messages.notReady))
			await playExisting(target, existing, false)
		} catch (error) {
			handleError(toError(error))
		}
	}

	function notifyWhenInstalled(target: LaunchTarget, jobId: string, instanceId: string) {
		void wait_for_install_job(appEvents, jobId)
			.then(async () => {
				const instance = await get(instanceId)
				await assertAccount(target)
				popupNotificationManager.addPopupNotification({
					contentType: 'toast',
					type: 'instance-ready',
					title: target.name,
					entityName: target.name,
					entityIconUrl: getInstanceIconUrl(instance?.icon_path) ?? target.icon,
					onLaunch: () => launchInstalledInstance(target, instanceId),
					onOpenInstance: async () => {
						await router.push(`/instance/${encodeURIComponent(instanceId)}`)
					},
					autoCloseMs: null,
				})
			})
			.catch((error) => handleError(toError(error)))
			.finally(() => {
				if (activeInstall.value?.instanceId === instanceId) activeInstall.value = undefined
				void invalidateInstanceQueries()
			})
	}

	const launchMutation = useMutation({
		mutationFn: async ({
			target,
			instanceId,
			sandbox,
		}: {
			target: LaunchTarget
			instanceId?: string
			sandbox?: boolean
		}) => {
			await assertAccount(target)
			const existing = instanceId ? await get(instanceId) : await findInstance(target)
			if (
				instanceId &&
				(existing?.shared_instance?.id !== target.sharedInstanceId ||
					existing?.shared_instance?.linked_user_id !== target.userId)
			)
				throw new Error(formatMessage(messages.notReady))
			if (existing) {
				await playExisting(target, existing, !!instanceId)
			} else {
				await assertAccount(target)
				const job = await install_shared_instance(
					target.sharedInstanceId,
					target.name,
					null,
					target.name,
					target.iconPath ?? target.icon,
					target.iconPath ?? target.icon,
				)
				const installedId = installJobInstanceId(job)
				if (!installedId) throw new Error(formatMessage(messages.notReady))
				if (sandbox) await enableInstanceSandbox(installedId)
				activeInstall.value = {
					serverId: target.serverId,
					worldId: target.worldId,
					instanceId: installedId,
				}
				notifyWhenInstalled(target, job.job_id, installedId)
				await router.push(`/instance/${encodeURIComponent(installedId)}`)
			}
		},
		onError: (error) => handleError(toError(error)),
		onSettled: () => {
			void invalidateInstanceQueries()
		},
	})

	function showUpdate(
		target: LaunchTarget,
		instanceId: string,
		preview: SharedInstanceUpdatePreview,
	) {
		pendingUpdate.value = { target, instanceId }
		updateDiffs.value = preview.diffs.map((diff) => ({
			type: diff.type,
			projectName: diff.projectName ?? undefined,
			fileName: diff.fileName ? encodeURIComponent(diff.fileName) : undefined,
			currentVersionName: diff.currentVersionName ?? undefined,
			newVersionName: diff.newVersionName ?? undefined,
			fileCount: diff.configFileCount ?? undefined,
			fileNames: diff.configFileNames ?? undefined,
			disabled: diff.disabled,
			external: diff.type === 'added' && !diff.projectId && !!diff.fileName,
		}))
		modals.value?.showUpdatePreview()
	}

	function confirmUpdate() {
		if (!pendingUpdate.value || launchMutation.isPending.value) return
		launchMutation.mutate(pendingUpdate.value)
		pendingUpdate.value = undefined
	}

	async function waitForAuth() {
		if (!auth.isReady || auth.isReady.value) return
		await new Promise<void>((resolve) => {
			const stop = watch(auth.isReady!, (ready) => {
				if (ready) {
					stop()
					resolve()
				}
			})
		})
	}

	const prepareMutation = useMutation({
		mutationFn: async ({ serverId, worldId }: ServerPlayTarget) => {
			await waitForAuth()
			if (!auth.session_token.value && !(await modals.value?.showAccountRequired())) return
			const credentials = await getCredentials()
			if (!credentials) return
			const server = await client.archon.servers_v1.get(serverId)
			const world = server.worlds.find((world) => world.id === worldId && world.is_active)
			const sharedInstanceId = world?.content?.shared_instance_id
			if (!sharedInstanceId) throw new Error(formatMessage(messages.worldChanged))
			const iconPath = await cacheServerIcon(serverId).catch((error) => {
				console.warn('Could not cache the hosting server icon', error)
				return null
			})
			const target: LaunchTarget = {
				serverId,
				worldId,
				sharedInstanceId,
				name: server.name,
				userId: credentials.user_id,
				icon: getInstanceIconUrl(iconPath),
				iconPath,
			}
			await assertAccount(target)
			const existing = await findInstance(target)
			if (existing) {
				await playExisting(target, existing, false)
				return
			}
			const [remote, legacyServer] = await Promise.all([
				client.sharedinstances.instances_v1.get(sharedInstanceId),
				client.archon.servers_v0.get(serverId),
			])
			target.name = remote.name
			if (legacyServer.owner_id === credentials.user_id) {
				await launchMutation.mutateAsync({ target }).catch(() => {})
				return
			}
			const preview = await install_get_shared_instance_preview(sharedInstanceId, target.name)
			await assertAccount(target)
			if (target.icon) preview.iconUrl = target.icon
			modals.value?.showInstallPreview(preview, async ({ sandbox }) => {
				if (launchMutation.isPending.value) return
				await launchMutation.mutateAsync({ target, sandbox }).catch(() => {})
			})
		},
		onError: (error) => handleError(toError(error)),
	})

	async function play(target: ServerPlayTarget) {
		const installing = activeInstall.value
		if (installing?.serverId === target.serverId && installing.worldId === target.worldId) {
			await router.push(`/instance/${encodeURIComponent(installing.instanceId)}`)
			return
		}
		if (prepareMutation.isPending.value || launchMutation.isPending.value) return
		await prepareMutation.mutateAsync(target).catch(() => {})
	}

	watch(
		() => auth.user.value?.id,
		() => {
			modals.value?.hideAll()
			pendingUpdate.value = undefined
		},
	)

	return { play, confirmUpdate, updateDiffs }
}
