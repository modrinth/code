import type { Ref } from 'vue'

import { createContext } from '#ui/providers/create-context'

export const [injectContentHeaderTarget, provideContentHeaderTarget] = createContext<
	Ref<HTMLElement | null>
>('ContentHeaderTarget', 'contentHeaderTarget')
