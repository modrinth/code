/// <reference path="../.astro/types.d.ts" />
/// <reference types="astro/client" />

type DocsTheme = 'auto' | 'light' | 'dark' | 'oled'

interface Window {
	docsTheme: {
		next(reverse?: boolean): DocsTheme
		set(preference: DocsTheme): void
	}
}
