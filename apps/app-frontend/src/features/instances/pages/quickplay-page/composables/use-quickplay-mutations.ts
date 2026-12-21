import { injectNotificationManager } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import type { ComputedRef } from 'vue'

import { instanceKeys } from '@/features/instances/queries'
import { worldKeys } from '@/features/worlds/queries'
import { sortWorlds } from '@/features/worlds/world-utils'
import { set_synced_option } from '@/helpers/instance'
import { syncedOptionsKeys } from '@/helpers/synced-options'
import {
	addServerToInstance,
	deleteWorld,
	desyncServer,
	editServerInInstance,
	removeServerFromInstance,
	renameWorld,
	resetWorldIcon,
	setWorldDisplayStatus,
} from '@/platform/app-lib/worlds/commands'
import type { DesyncServerMode, ServerWorld, World } from '@/platform/app-lib/worlds/types'

import type {
	AddServerValues,
	EditServerValues,
	EditWorldValues,
	RemoveWorldValues,
} from '../types'

type WorldsKey = ReturnType<typeof worldKeys.instance>

interface WorldsMutationContext {
	key: WorldsKey
	previous: World[] | undefined
}

function isServerAt(world: World, index: number): world is ServerWorld {
	return world.type === 'server' && world.index === index
}

function isWorldAt(world: World, path: string) {
	return world.type === 'singleplayer' && world.path === path
}

function nextServerIndex(worlds: World[]) {
	return worlds.reduce(
		(max, world) => (world.type === 'server' ? Math.max(max, world.index + 1) : max),
		0,
	)
}

export function useQuickplayMutations(instanceId: ComputedRef<string>) {
	const queryClient = useQueryClient()
	const { handleError } = injectNotificationManager()
	const targetInstanceIds = new WeakMap<object, string>()

	function bindTarget(values: object) {
		targetInstanceIds.set(values, instanceId.value)
	}

	function targetOf(values: object) {
		return targetInstanceIds.get(values) ?? instanceId.value
	}

	async function applyOptimistic(
		values: object,
		update?: (worlds: World[]) => World[],
	): Promise<WorldsMutationContext> {
		bindTarget(values)
		const key = worldKeys.instance(targetOf(values))
		await queryClient.cancelQueries({ queryKey: key })
		const previous = queryClient.getQueryData<World[]>(key)
		if (previous && update) {
			const next = update(previous)
			sortWorlds(next)
			queryClient.setQueryData(key, next)
		}
		return { key, previous }
	}

	function rollback(error: Error, context: WorldsMutationContext | undefined) {
		if (context?.previous) queryClient.setQueryData(context.key, context.previous)
		handleError(error)
	}

	function invalidateWorlds(context: WorldsMutationContext | undefined, servers = false) {
		if (!context) return
		const keys = [
			context.key,
			worldKeys.recent(),
			...(servers
				? [instanceKeys.installedProjectIds(context.key[1], 'worlds'), syncedOptionsKeys.servers]
				: []),
		]
		return Promise.all(keys.map((queryKey) => queryClient.invalidateQueries({ queryKey })))
	}

	const addServerMutation = useMutation({
		networkMode: 'always',
		mutationFn: (values: AddServerValues) =>
			addServerToInstance(targetOf(values), values.name, values.address, values.packStatus),
		onMutate: (values) =>
			applyOptimistic(values, (worlds) => [
				...worlds,
				{
					type: 'server',
					index: nextServerIndex(worlds),
					name: values.name,
					address: values.address,
					pack_status: values.packStatus,
					display_status: 'normal',
				},
			]),
		onError: (error, _values, context) => rollback(error, context),
		onSettled: (_data, _error, _values, context) => invalidateWorlds(context, true),
	})

	const editServerMutation = useMutation({
		networkMode: 'always',
		mutationFn: async (values: EditServerValues) => {
			const { server, name, address, packStatus, displayStatus } = values
			const id = targetOf(values)
			await editServerInInstance(id, server, name, address, packStatus)
			if (displayStatus !== server.display_status) {
				await setWorldDisplayStatus(id, 'server', address, displayStatus)
			}
		},
		onMutate: (values) => {
			const { server, name, address, packStatus, displayStatus } = values
			return applyOptimistic(values, (worlds) =>
				worlds.map((world) =>
					isServerAt(world, server.index)
						? {
								...world,
								name,
								address,
								pack_status: packStatus,
								display_status: displayStatus,
							}
						: world,
				),
			)
		},
		onError: (error, _values, context) => rollback(error, context),
		onSettled: (_data, _error, _values, context) => invalidateWorlds(context, true),
	})

	const editWorldMutation = useMutation({
		networkMode: 'always',
		mutationFn: async (values: EditWorldValues) => {
			const { path, name, removeIcon, displayStatus, previousDisplayStatus } = values
			const id = targetOf(values)
			await renameWorld(id, path, name)
			if (removeIcon) await resetWorldIcon(id, path)
			if (displayStatus !== previousDisplayStatus) {
				await setWorldDisplayStatus(id, 'singleplayer', path, displayStatus)
			}
		},
		onMutate: (values) => {
			const { path, name, removeIcon, displayStatus } = values
			return applyOptimistic(values, (worlds) =>
				worlds.map((world) =>
					isWorldAt(world, path)
						? {
								...world,
								name,
								icon: removeIcon ? undefined : world.icon,
								display_status: displayStatus,
							}
						: world,
				),
			)
		},
		onError: (error, _values, context) => rollback(error, context),
		onSettled: (_data, _error, _values, context) => invalidateWorlds(context),
	})

	const removeWorldMutation = useMutation({
		networkMode: 'always',
		mutationFn: async (values: RemoveWorldValues) => {
			const { world, scope } = values
			const id = targetOf(values)
			if (world.type === 'singleplayer') {
				await deleteWorld(id, world.path)
				return
			}
			if (scope === 'here' && world.source === 'user_synced') {
				const updated = await set_synced_option(id, 'multiplayer_servers', false)
				queryClient.setQueryData(instanceKeys.detail(id), updated)
			}
			await removeServerFromInstance(id, world)
		},
		onMutate: (values) =>
			applyOptimistic(values, (worlds) =>
				worlds.filter((existing) =>
					values.world.type === 'server'
						? !isServerAt(existing, values.world.index)
						: !isWorldAt(existing, values.world.path),
				),
			),
		onError: (error, _values, context) => rollback(error, context),
		onSettled: async (_data, _error, values, context) => {
			if (values.world.type === 'server') {
				const id = targetOf(values)
				await Promise.all([
					queryClient.invalidateQueries({ queryKey: instanceKeys.detail(id) }),
					queryClient.invalidateQueries({ queryKey: instanceKeys.list() }),
					queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.instance(id) }),
				])
			}
			await invalidateWorlds(context, values.world.type === 'server')
		},
	})

	const desyncServerMutation = useMutation({
		networkMode: 'always',
		mutationFn: async (values: { server: ServerWorld; mode: DesyncServerMode }) => {
			const { server, mode } = values
			if (!server.server_id) throw new Error(`Server ${server.address} is not synced`)
			await desyncServer(targetOf(values), server.server_id, mode)
		},
		onMutate: (values) => applyOptimistic(values),
		onError: (error, _values, context) => rollback(error, context),
		onSettled: (_data, _error, _values, context) => invalidateWorlds(context, true),
	})

	return {
		addServerMutation,
		editServerMutation,
		editWorldMutation,
		removeWorldMutation,
		desyncServerMutation,
	}
}
