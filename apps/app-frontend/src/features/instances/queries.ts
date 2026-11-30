import { queryOptions } from '@tanstack/vue-query'

import { instanceKeys } from '@/pages/instance/query-options'
import { getLinkedModpackContentCounts } from '@/platform/app-lib/instances/commands'

export const instanceContentKeys = {
	linkedContentCounts: (instanceId: string) =>
		[...instanceKeys.linkedContent(instanceId), 'counts'] as const,
}

export function linkedModpackContentCountsQueryOptions(instanceId: string) {
	return queryOptions({
		queryKey: instanceContentKeys.linkedContentCounts(instanceId),
		networkMode: 'always',
		queryFn: () => getLinkedModpackContentCounts(instanceId),
		staleTime: 30_000,
	})
}
