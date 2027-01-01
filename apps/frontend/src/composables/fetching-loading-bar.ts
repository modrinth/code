import { injectLoadingState } from '@modrinth/ui'
import { onBeforeUnmount, type Ref, watch } from 'vue'

/** Shows the page loading bar while `fetching` is true. */
export function useFetchingLoadingBar(fetching: Readonly<Ref<boolean>>) {
	if (import.meta.server) return
	const loadingState = injectLoadingState()
	let token: symbol | undefined
	const release = () => {
		if (!token) return
		loadingState.end(token)
		token = undefined
	}
	watch(
		fetching,
		(isFetching) => {
			if (isFetching) token ??= loadingState.begin()
			else release()
		},
		{ immediate: true },
	)
	onBeforeUnmount(release)
}
