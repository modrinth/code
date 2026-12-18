import { createContext, injectModrinthClient } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, type Ref } from 'vue'

import { flagPanelKeys } from '~/helpers/project-flag-locations'

export const [injectReviewFlags, provideReviewFlags] =
	createContext<ReturnType<typeof createReviewFlags>>('ProjectReviewFlags')

export function createReviewFlags(projectId: Ref<string | undefined>) {
	const { labrinth } = injectModrinthClient()
	const { data, isPending, isError } = useQuery({
		queryKey: computed(() => ['project', 'flags', projectId.value]),
		queryFn: ({ queryKey: [, , id] }) => labrinth.project_flags_internal.getProjectFlags(id!),
		refetchInterval: 10_000,
		enabled: computed(() => !!projectId.value),
	})
	const flags = computed(() =>
		[...(data.value ?? [])].sort(
			(a, b) =>
				Number(flagPanelKeys(a).length > 0) - Number(flagPanelKeys(b).length > 0) ||
				(a.name || a.key).localeCompare(b.name || b.key, 'en'),
		),
	)
	return {
		flags,
		isPending,
		isError,
		forPanel: (key: string) => flags.value.filter((flag) => flagPanelKeys(flag).includes(key)),
	}
}
