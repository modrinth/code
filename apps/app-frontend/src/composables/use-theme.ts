import { prepareThemeColorTransition } from '@modrinth/ui'
import { computed, reactive, ref, watch } from 'vue'

export const THEME_OPTIONS = ['dark', 'light', 'oled', 'retro', 'system'] as const
export const DARK_THEMES = ['dark', 'oled', 'retro'] as const
export const UI_THEME_OPTIONS = ['default', 'liquid-glass'] as const

export type ColorTheme = (typeof THEME_OPTIONS)[number]
export type DarkTheme = (typeof DARK_THEMES)[number]
export type UiTheme = (typeof UI_THEME_OPTIONS)[number]
type Theme = Exclude<ColorTheme, 'system'>
type NativeTheme = 'light' | 'dark'

const PREFERRED_THEME_KEY = 'modrinth-theme'
const PREFERRED_DARK_THEME_KEY = 'modrinth-preferred-dark-theme'
const PREFERRED_UI_THEME_KEY = 'modrinth-ui-theme'

export function isDarkTheme(theme: string): theme is DarkTheme {
	return (DARK_THEMES as readonly string[]).includes(theme)
}

function loadPreferredTheme(): ColorTheme {
	try {
		const stored = window.localStorage.getItem(PREFERRED_THEME_KEY)
		if (stored && (THEME_OPTIONS as readonly string[]).includes(stored)) {
			return stored as ColorTheme
		}
	} catch {
		// storage blocked or full
	}

	for (const option of THEME_OPTIONS) {
		if (option !== 'system' && document.documentElement.classList.contains(`${option}-mode`)) {
			return option
		}
	}

	return 'dark'
}

function loadPreferredDarkTheme(): DarkTheme {
	try {
		const stored = window.localStorage.getItem(PREFERRED_DARK_THEME_KEY)
		if (stored && isDarkTheme(stored)) {
			return stored
		}
	} catch {
		// storage blocked or full
	}

	return 'dark'
}

function loadPreferredUiTheme(): UiTheme {
	try {
		const stored = window.localStorage.getItem(PREFERRED_UI_THEME_KEY)
		if (stored && (UI_THEME_OPTIONS as readonly string[]).includes(stored)) {
			return stored as UiTheme
		}
	} catch {
		// storage blocked or full
	}

	const domTheme = document.documentElement.dataset.uiTheme
	if (domTheme && (UI_THEME_OPTIONS as readonly string[]).includes(domTheme)) {
		return domTheme as UiTheme
	}

	return 'default'
}

const preferred = ref<ColorTheme>(loadPreferredTheme())
const preview = ref<ColorTheme | null>(null)
const preferredDark = ref<DarkTheme>(loadPreferredDarkTheme())
const uiThemePreferred = ref<UiTheme>(loadPreferredUiTheme())
const uiThemePreview = ref<UiTheme | null>(null)
const uiThemeActive = computed<UiTheme>(() => uiThemePreview.value ?? uiThemePreferred.value)
const advancedRendering = ref(true)
const syncAcrossDevices = ref(false)
const nativeThemeQuery = window.matchMedia('(prefers-color-scheme: dark)')
const native = ref<NativeTheme>(nativeThemeQuery.matches ? 'dark' : 'light')
const active = computed<Theme>(() => {
	const selectedTheme = preview.value ?? preferred.value
	if (selectedTheme !== 'system') {
		return selectedTheme
	}

	return native.value === 'light' ? 'light' : preferredDark.value
})

nativeThemeQuery.addEventListener('change', (event) => {
	native.value = event.matches ? 'dark' : 'light'
})

watch([preferred, preview], ([selectedPreferred, selectedPreview]) => {
	const selectedTheme = selectedPreview ?? selectedPreferred
	if (isDarkTheme(selectedTheme)) {
		preferredDark.value = selectedTheme
	}
})

watch(
	preferred,
	(theme) => {
		try {
			window.localStorage.setItem(PREFERRED_THEME_KEY, theme)
		} catch {
			// storage blocked or full
		}
	},
	{ immediate: true },
)

watch(preferredDark, (theme) => {
	try {
		window.localStorage.setItem(PREFERRED_DARK_THEME_KEY, theme)
	} catch {
		// storage blocked or full
	}
})

watch(
	active,
	(theme, previousTheme) => {
		if (previousTheme && previousTheme !== theme) {
			prepareThemeColorTransition()
		}

		const html = document.documentElement
		for (const option of THEME_OPTIONS) {
			html.classList.remove(`${option}-mode`)
		}
		html.classList.add(`${theme}-mode`)
	},
	{ immediate: true },
)

watch(
	uiThemePreferred,
	(nextTheme) => {
		try {
			window.localStorage.setItem(PREFERRED_UI_THEME_KEY, nextTheme)
		} catch {
			// storage blocked or full
		}
	},
	{ immediate: true },
)

watch(
	uiThemeActive,
	(nextTheme, previousTheme) => {
		if (previousTheme && previousTheme !== nextTheme) {
			prepareThemeColorTransition()
		}

		document.documentElement.dataset.uiTheme = nextTheme
	},
	{ immediate: true },
)

watch(
	advancedRendering,
	(enabled) => {
		document.documentElement.dataset.advancedRendering = String(enabled)
	},
	{ immediate: true },
)

function applyAccountAppearance(appearance: { auto: boolean; theme: string }): void {
	if (isDarkTheme(appearance.theme)) {
		preferredDark.value = appearance.theme
	}

	if (appearance.auto) {
		preferred.value = 'system'
		return
	}

	if ((THEME_OPTIONS as readonly string[]).includes(appearance.theme)) {
		preferred.value = appearance.theme as ColorTheme
	}
}

const theme = reactive({
	preferred,
	preview,
	preferredDark,
	active,
	native,
	syncAcrossDevices,
	advancedRendering,
	options: THEME_OPTIONS,
	uiThemePreferred,
	uiThemePreview,
	uiThemeActive,
	uiThemeOptions: UI_THEME_OPTIONS,
	applyAccountAppearance,
})

export function useTheme() {
	return theme
}
