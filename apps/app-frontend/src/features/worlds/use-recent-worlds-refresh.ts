import { useQueryClient } from '@tanstack/vue-query'
import { type MaybeRefOrGetter, toValue } from 'vue'

import { useAppEvent } from '@/composables/use-app-event'

import { worldKeys } from './queries'

export function useRecentWorldsRefresh(enabled: MaybeRefOrGetter<boolean>) {
	const queryClient = useQueryClient()
	function refresh() {
		if (toValue(enabled))
			void queryClient.invalidateQueries({ queryKey: worldKeys.recent() }, { cancelRefetch: false })
	}

	useAppEvent('process', (event) => {
		if (event.event === 'finished') refresh()
	})
	useAppEvent('instance', (event) => {
		if (event.event === 'removed' || event.event === 'server_joined') refresh()
	})
}
