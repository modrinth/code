import { queryOptions } from '@tanstack/vue-query'

import { search_user } from '@/helpers/users'

export const userSearchKeys = {
	search: (query: string) => ['users', 'search', query] as const,
}

export function userSearchQueryOptions(query: string) {
	return queryOptions({
		queryKey: userSearchKeys.search(query),
		queryFn: () => search_user(query),
		enabled: query.length > 0,
		staleTime: 60_000,
	})
}
