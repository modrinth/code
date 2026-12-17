import { createSharedComposable, useMediaQuery } from '@vueuse/core'
import { animate, useMotionValue, useReducedMotion } from 'motion-v'
import { computed, type MaybeRefOrGetter, onScopeDispose, ref, toValue, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'

export const SIDEBAR_WIDTH = 300
export const LARGE_SIDEBAR_WIDTH = 336
export const LARGE_SIDEBAR_MIN_WINDOW_WIDTH = 1136

export type AdSize = 'small' | 'large'

export const useSidebarSize = createSharedComposable((hasPlus?: MaybeRefOrGetter<boolean>) => {
	const appSettings = useAppSettings()
	const largeWindow = useMediaQuery(`(min-width: ${LARGE_SIDEBAR_MIN_WINDOW_WIDTH}px)`)
	const large = computed(
		() =>
			appSettings.getFeatureFlag('large_ad_slot') && largeWindow.value && !toValue(hasPlus),
	)
	const width = computed(() => (large.value ? LARGE_SIDEBAR_WIDTH : SIDEBAR_WIDTH))
	const reducedMotion = useReducedMotion()

	const widthValue = useMotionValue(width.value)
	const animatedWidth = ref(width.value)
	onScopeDispose(widthValue.on('change', (value) => (animatedWidth.value = value)))

	watch(width, (target) => {
		if (reducedMotion.value) {
			widthValue.set(target)
			return
		}
		animate(widthValue, target, { duration: 0.2, ease: 'easeInOut' })
	})

	const adSize = computed<AdSize>(() =>
		large.value && animatedWidth.value >= LARGE_SIDEBAR_WIDTH ? 'large' : 'small',
	)

	return { width, animatedWidth, adSize }
})
