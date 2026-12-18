import type { AbstractModrinthClient } from '@modrinth/api-client'

import { STALE_TIME } from './project'

export const projectFlagDeploymentQueryOptions = (client: AbstractModrinthClient) => ({
	queryKey: ['moderation', 'project-flag', 'deployment'] as const,
	queryFn: () => client.labrinth.project_flags_internal.getDeployment(),
})

/** Every flag key that has been applied to any project. */
export const projectFlagKeysQueryOptions = (client: AbstractModrinthClient) => ({
	queryKey: ['moderation', 'project-flag', 'keys'] as const,
	queryFn: () => client.labrinth.project_flags_internal.listFlagKeys(),
	staleTime: STALE_TIME,
})
