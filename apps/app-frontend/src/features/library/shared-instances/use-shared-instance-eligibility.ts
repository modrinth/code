import { injectAuth } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

import { can_current_user_use_shared_instances } from '@/helpers/instance'
import { instanceKeys } from '@/pages/instance/query-options'

export function useSharedInstanceEligibility() {
	const auth = injectAuth()
	const eligibilityQuery = useQuery({
		queryKey: computed(() => instanceKeys.sharedEligibility(auth.user.value?.id)),
		queryFn: can_current_user_use_shared_instances,
		enabled: () => !!auth.session_token.value && !!auth.user.value?.id,
		retry: false,
		staleTime: Infinity,
		refetchOnWindowFocus: false,
		refetchOnReconnect: false,
	})
	const currentUserCanUseSharedInstances = computed(
		() => !auth.session_token.value || eligibilityQuery.data.value !== false,
	)

	return { eligibilityQuery, currentUserCanUseSharedInstances }
}
