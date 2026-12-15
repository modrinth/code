<script setup lang="ts">
import { MonitorIcon, MoonIcon, SunIcon } from '@modrinth/assets'
import { IconButton, injectUserPreferences } from '@modrinth/ui'
import { useKeyModifier } from '@vueuse/core'
import { computed } from 'vue'

import { useFeatureFlags } from '~/composables/featureFlags.ts'
import { useTheme } from '~/composables/nuxt-accessors.ts'
import { getThemeOptions, isDarkTheme } from '~/plugins/theme/themes.ts'

const theme = useTheme()
const flags = useFeatureFlags()

const { updatePreferences } = injectUserPreferences()
const shiftPressed = useKeyModifier('Shift', { initial: false })

const themeLabels = {
	system: 'system',
	light: 'Light',
	dark: 'Dark',
	oled: 'OLED',
	retro: 'Retro',
}

const themeOptions = computed(() => getThemeOptions(flags.value.developerMode, theme.preferred))

function getNextTheme(reverse: boolean) {
	const options = themeOptions.value
	const index = options.indexOf(theme.preferred)
	return options[(index + (reverse ? -1 : 1) + options.length) % options.length]!
}

const label = computed(
	() => 'Switch to ' + themeLabels[getNextTheme(!!shiftPressed.value)] + ' theme',
)

function cycleTheme(event: MouseEvent) {
	const selectedTheme = getNextTheme(event.shiftKey)
	if (selectedTheme !== 'system') {
		if (isDarkTheme(selectedTheme)) {
			theme.preferences.dark = selectedTheme
		} else {
			theme.preferences.light = selectedTheme
		}
	}
	theme.preferred = selectedTheme

	if (!theme.syncAcrossDevices) return

	void updatePreferences({
		appearance:
			selectedTheme === 'system'
				? { auto: true }
				: {
						auto: false,
						theme: selectedTheme,
					},
	}).catch(() => undefined)
}
</script>

<template>
	<IconButton v-tooltip="label" type="quiet" :label="label" @click="cycleTheme">
		<MonitorIcon v-if="theme.preferred === 'system'" aria-hidden="true" />
		<SunIcon v-else-if="theme.active === 'light'" aria-hidden="true" />
		<MoonIcon v-else aria-hidden="true" />
	</IconButton>
</template>
