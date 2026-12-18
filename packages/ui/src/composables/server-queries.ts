import type { AbstractModrinthClient } from '@modrinth/api-client'
import dayjs from 'dayjs'

/** Query keys for Archon server data. Shorter forms are prefixes of longer ones for invalidation. */
export const serverKeys = {
	list: () => ['servers'] as const,
	listV1: () => ['servers', 'v1'] as const,
	detail: (serverId: string) => ['servers', 'detail', serverId] as const,
	detailV1: (serverId: string) => ['servers', 'v1', 'detail', serverId] as const,
	content: (serverId: string) => ['content', 'list', 'v1', serverId] as const,
	contentGroups: (serverId: string, worldId: string) =>
		['content', 'groups', 'v1', serverId, worldId] as const,
	startup: (serverId: string) => ['servers', 'startup', 'v1', serverId] as const,
	wsState: (serverId: string) => ['servers', 'ws-state', serverId] as const,
	shareDiff: (serverId: string, ...scope: [worldId?: string, userId?: string]) =>
		['servers', 'share-diff', serverId, ...scope] as const,
	shareFiles: (serverId: string, worldId: string, userId: string | undefined) =>
		['servers', 'share-files', serverId, worldId, userId] as const,
	sharingUpdateTarget: (userId: string, serverId: string | undefined) =>
		['servers', 'sharing-update-target', userId, serverId ?? null] as const,
}

/** Query keys for shared instance data. Shorter forms are prefixes of longer ones for invalidation. */
export const sharedInstanceKeys = {
	instance: (instanceId: string, ...scope: [userId?: string]) =>
		['shared-instances', instanceId, 'instance', ...scope] as const,
	players: (instanceId: string, ...scope: [userId?: string]) =>
		['shared-instances', instanceId, 'players', ...scope] as const,
	invites: (instanceId: string, ...scope: [userId?: string]) =>
		['shared-instances', instanceId, 'invites', ...scope] as const,
	friends: (userId: string | undefined) => ['shared-instances', 'friends', userId] as const,
}

export function serverDetailQueryOptions(client: AbstractModrinthClient, serverId: string) {
	return {
		queryKey: serverKeys.detail(serverId),
		queryFn: () => client.archon.servers_v0.get(serverId),
		staleTime: 30_000,
	}
}

export function serverDetailV1QueryOptions(client: AbstractModrinthClient, serverId: string) {
	return {
		queryKey: serverKeys.detailV1(serverId),
		queryFn: () => client.archon.servers_v1.get(serverId),
		staleTime: 30_000,
	}
}

export function serverInstalledContentQueryOptions(
	client: AbstractModrinthClient,
	serverId: string,
	worldId: string,
) {
	return {
		queryKey: [...serverKeys.content(serverId), 'installed', worldId] as const,
		queryFn: () => client.archon.content_v1.getAddons(serverId, worldId),
		staleTime: 30_000,
	}
}

export function serverListQueryOptions(client: AbstractModrinthClient) {
	return {
		queryKey: serverKeys.list(),
		staleTime: 30_000,
		queryFn: async () => {
			const response = await client.archon.servers_v0.list({ limit: 100 })
			if (response.servers.some((server) => server.is_medal)) {
				const subscriptions = await client.labrinth.billing_internal.getSubscriptions()
				for (const server of response.servers) {
					if (!server.is_medal) continue
					const subscription = subscriptions.find((sub) => sub.metadata?.id === server.server_id)
					if (subscription) {
						server.medal_expires = dayjs(subscription.created).add(5, 'days').toISOString()
					}
				}
			}
			return response
		},
	}
}
