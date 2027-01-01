import type { ProjectFlag } from '@modrinth/api-client'

/** The review panel keys a flag points at, in order and without duplicates. `location` may be one location or a list. */
export function flagPanelKeys(flag: Pick<ProjectFlag, 'location'>): string[] {
	const locations = Array.isArray(flag.location)
		? flag.location
		: flag.location
			? [flag.location]
			: []
	const keys = locations
		.map((location) => location?.review_panel_key)
		.filter((key): key is string => typeof key === 'string' && key !== '')
	return [...new Set(keys)]
}

/** A flag's locations with their panel titles, sorted alphabetically by the name shown on the badge. */
export function flagLocations(
	flag: Pick<ProjectFlag, 'location'>,
	panelTitle: (key: string) => string | undefined,
): { key: string; title?: string }[] {
	return flagPanelKeys(flag)
		.map((key) => ({ key, title: panelTitle(key) }))
		.sort((a, b) => (a.title || a.key).localeCompare(b.title || b.key, 'en'))
}
