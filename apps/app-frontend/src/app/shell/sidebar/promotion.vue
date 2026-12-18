<script setup lang="ts">
import { ArrowBigUpDashIcon } from '@modrinth/assets'
import { defineMessages, useVIntl } from '@modrinth/ui'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { useResizeObserver } from '@vueuse/core'
import { onMounted, onScopeDispose, ref, watch } from 'vue'

import { useSidebarSize } from '@/app/shell/sidebar/sidebar-size'
import { init_ads_window } from '@/helpers/ads.js'

const { formatMessage } = useVIntl()
const messages = defineMessages({
	upgradeToModrinthPlus: {
		id: 'app.nav.upgrade-to-modrinth-plus',
		defaultMessage: 'Upgrade to Modrinth+',
	},
})
const { adSize } = useSidebarSize()
const adsWrapper = ref<HTMLElement | null>(null)
const upgradeLink = ref<HTMLElement | null>(null)
const emit = defineEmits<{
	'upgrade-height': [height: number]
}>()

useResizeObserver(upgradeLink, () => {
	emit('upgrade-height', upgradeLink.value?.getBoundingClientRect().height ?? 0)
})

let devicePixelRatioWatcher: MediaQueryList | null = null
const adFilled = ref(false)
let unlistenAdFilled: UnlistenFn | undefined
let disposed = false

function initDevicePixelRatioWatcher() {
	if (devicePixelRatioWatcher) {
		devicePixelRatioWatcher.removeEventListener('change', updateAdPosition)
	}

	devicePixelRatioWatcher = window.matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`)
	devicePixelRatioWatcher.addEventListener('change', updateAdPosition)
}

onMounted(async () => {
	updateAdPosition()

	const unlisten = await listen<boolean>('ads-filled', (event) => {
		adFilled.value = event.payload
	})
	if (disposed) unlisten()
	else unlistenAdFilled = unlisten

	window.addEventListener('resize', updateAdPosition)
	initDevicePixelRatioWatcher()
})

onScopeDispose(() => {
	disposed = true
	unlistenAdFilled?.()
	window.removeEventListener('resize', updateAdPosition)
	devicePixelRatioWatcher?.removeEventListener('change', updateAdPosition)
})

watch(adSize, updateAdPosition)

function updateAdPosition() {
	if (adsWrapper.value) {
		init_ads_window()
		initDevicePixelRatioWatcher()
	}
}
</script>

<template>
	<a
		ref="upgradeLink"
		href="https://modrinth.plus?app"
		class="absolute bottom-[calc(var(--right-bar-width)*5/6)] w-full flex justify-center items-center gap-1 px-4 py-3 text-purple font-medium hover:underline z-10"
		target="_blank"
	>
		<ArrowBigUpDashIcon class="text-2xl" />
		{{ formatMessage(messages.upgradeToModrinthPlus) }}
	</a>
	<div ref="adsWrapper" class="ad-parent relative flex w-full justify-center cursor-pointer">
		<a
			href="https://modrinth.com/hosting?from=app-placeholder"
			target="_blank"
			class="flex aspect-[6/5] w-[--right-bar-width] shrink-0 flex-col gap-4 rounded-[inherit]"
			:class="{ invisible: adFilled }"
		>
			<img
				src="https://cdn.modrinth.com/hosting-oct-26-light.webp"
				alt="Get your next server on Modrinth."
				class="hidden rounded-[inherit] [.light_&]:block [.light-mode_&]:block"
			/>
			<img
				src="https://cdn.modrinth.com/hosting-oct-26-dark.webp"
				alt="Get your next server on Modrinth."
				class="rounded-[inherit] [.light_&]:hidden [.light-mode_&]:hidden"
			/>
		</a>
	</div>
</template>
