import type { AbstractModrinthClient } from '@modrinth/api-client'
import { MODRINTH_USER_ID } from '@modrinth/utils'

export const modrinthCollectionsQueryKey = ['user', MODRINTH_USER_ID, 'collections'] as const

export const modrinthCollectionsQueryOptions = (client: AbstractModrinthClient) => ({
	queryKey: modrinthCollectionsQueryKey,
	queryFn: () => client.labrinth.users_v2.getCollections(MODRINTH_USER_ID),
})
