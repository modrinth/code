import { watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import { setAppZoom } from '@/platform/webview'

export function useAppZoom(onError: (error: unknown) => void) {
	const appSettings = useAppSettings()
	watch(
		() => (appSettings.getFeatureFlag('app_zoom') ? appSettings.appZoom : 100),
		(percentage) => {
			void setAppZoom(percentage).catch(onError)
		},
		{ immediate: true },
	)
}
