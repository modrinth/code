import { type ComputedRef, type Ref, ref } from 'vue'

import {
	type RouteLinkTransition,
	useProvidedRouteScope,
	useRouteLinkTransition,
} from '#ui/composables/route-transitions'
import { createContext } from '#ui/providers/create-context'
import type { RouteExitPredicate } from '#ui/providers/route-scope'

export interface ContentHeaderContext {
	target: Ref<HTMLElement | null>
	browseTransition: ComputedRef<RouteLinkTransition>
}

export const [injectContentHeader, provideContentHeader] = createContext<ContentHeaderContext>(
	'ContentHeader',
	'contentHeader',
)

export function useContentHeaderHost(isBrowseRoute: RouteExitPredicate): ContentHeaderContext {
	const scope = useProvidedRouteScope()
	const context: ContentHeaderContext = {
		target: ref<HTMLElement | null>(null),
		browseTransition: useRouteLinkTransition(isBrowseRoute, scope),
	}
	provideContentHeader(context)
	return context
}
