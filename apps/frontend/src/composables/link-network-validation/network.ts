import type { QueryClient } from '@tanstack/vue-query'

export function fetchLinkMetadata<T>(
	queryClient: QueryClient,
	queryKey: readonly string[],
	request: (signal: AbortSignal) => Promise<T>,
): Promise<T | null> {
	return queryClient.fetchQuery({
		queryKey,
		queryFn: async ({ signal }) =>
			(await request(AbortSignal.any([signal, AbortSignal.timeout(5000)]))) ?? null,
		networkMode: 'always',
		staleTime: 0,
		gcTime: 0,
		retry: false,
	})
}
