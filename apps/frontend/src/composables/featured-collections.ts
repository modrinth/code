import { type AbstractModrinthClient, getApiErrorMessage, Labrinth } from '@modrinth/api-client'
import { moderationSettings } from '@modrinth/moderation'
import { ref } from 'vue'

import { useModerationSettings } from '~/composables/moderation'

// Temporary until collection flag endpoints are deployed.
export const COLLECTION_FLAGS = false

export const CUMULATIVE_FEATURED_COLLECTION_ID = 'YV97U1kk'
export const FEATURED_COLLECTION_ICON_PATH = '/assets/icons/featured-collection.webp'

const FEATURED_NAME = /\bfeatured\b/i
const POTW_NAME = /Vol\./
const VOLUME_PATTERN = /Vol\.\s*(\d+)/i
const PROJECT_FETCH_SEGMENT = 800

const { CollectionFlag } = Labrinth.Collections

export type FeaturedCollectionSectionId = 'unfeatured' | 'potw' | 'featured'

export const FEATURED_COLLECTION_SECTIONS: {
	id: FeaturedCollectionSectionId
	label: string
}[] = [
	{ id: 'unfeatured', label: 'Unfeatured' },
	{ id: 'potw', label: 'Projects of the week' },
	{ id: 'featured', label: 'Other featured' },
]

const sectionOpenSetting = {
	unfeatured: moderationSettings.General.FeaturedCollectionsUnfeaturedOpen,
	potw: moderationSettings.General.FeaturedCollectionsPotwOpen,
	featured: moderationSettings.General.FeaturedCollectionsFeaturedOpen,
} as const

type ClassifiedCollection = Pick<Labrinth.Collections.Collection, 'name' | 'collection_flags'>

export function featuredCollectionSection(
	collection: ClassifiedCollection,
): FeaturedCollectionSectionId {
	if (COLLECTION_FLAGS) {
		const flags = collection.collection_flags ?? 0
		if ((flags & CollectionFlag.Potw) !== 0) return 'potw'
		if ((flags & CollectionFlag.Featured) !== 0) return 'featured'
		if (flags !== 0) return 'unfeatured'
	}
	const name = collection.name.trim()
	if (POTW_NAME.test(name)) return 'potw'
	if (FEATURED_NAME.test(name)) return 'featured'
	return 'unfeatured'
}

export function groupFeaturedCollections<T extends ClassifiedCollection>(
	collections: readonly T[],
	query = '',
) {
	const groups: Record<FeaturedCollectionSectionId, T[]> = {
		unfeatured: [],
		potw: [],
		featured: [],
	}
	const needle = query.trim().toLowerCase()
	for (const collection of collections) {
		if (needle && !collection.name.toLowerCase().includes(needle)) continue
		groups[featuredCollectionSection(collection)].push(collection)
	}
	return groups
}

export function potwVolume(name: string) {
	const match = name.match(VOLUME_PATTERN)
	if (!match) return null
	const value = Number(match[1])
	return Number.isFinite(value) ? value : null
}

export function flagsWithFeatured(flags: number) {
	return (flags | CollectionFlag.Featured) & ~CollectionFlag.Potw
}

export function flagsWithPotw(flags: number) {
	return flags | CollectionFlag.Featured | CollectionFlag.Potw
}

export function flagsWithoutFeature(flags: number) {
	return flags & ~(CollectionFlag.Featured | CollectionFlag.Potw)
}

export function flagsForSelection(featured: boolean, potw: boolean) {
	if (potw) return flagsWithPotw(0)
	if (featured) return flagsWithFeatured(0)
	return 0
}

export function flagsForBulkMode(flags: number, mode: 'unfeatured' | 'featured' | 'potw') {
	if (mode === 'featured') return flagsWithFeatured(flags)
	if (mode === 'potw') return flagsWithPotw(flags)
	return flagsWithoutFeature(flags)
}

export function featureFlagTitle(flags: number) {
	if ((flags & CollectionFlag.Potw) !== 0) return 'Marked as Project of the week'
	if ((flags & CollectionFlag.Featured) !== 0) return 'Collection featured'
	return 'Collection unfeatured'
}

export function collectionErrorMessage(error: unknown) {
	return getApiErrorMessage(error, 'Something went wrong.')
}

export function imageExtension(file: File) {
	const ext = file.type.split('/').pop()
	if (!ext) throw new Error('Invalid icon file type.')
	return ext
}

export async function fetchCollectionProjects(
	client: AbstractModrinthClient,
	ids: readonly string[],
) {
	if (ids.length === 0) return []
	const segments: string[][] = []
	for (let index = 0; index < ids.length; index += PROJECT_FETCH_SEGMENT) {
		segments.push(ids.slice(index, index + PROJECT_FETCH_SEGMENT))
	}
	const results = await Promise.all(
		segments.map((segment) => client.labrinth.projects_v3.getMultiple(segment)),
	)
	return results.flat()
}

function appendProjectIds(existing: readonly string[], incoming: readonly string[]) {
	const next = [...existing]
	const seen = new Set(next)
	for (const id of incoming) {
		if (seen.has(id)) continue
		seen.add(id)
		next.push(id)
	}
	return next
}

export async function addProjectsToCollection(
	client: AbstractModrinthClient,
	collectionId: string,
	projectIds: readonly string[],
) {
	const collection = await client.labrinth.collections.get(collectionId)
	const next = appendProjectIds(collection.projects, projectIds)
	const added = next.length - collection.projects.length
	if (added > 0) {
		await client.labrinth.collections.edit(collectionId, { new_projects: next })
	}
	return added
}

export async function removeProjectsFromCollection(
	client: AbstractModrinthClient,
	collectionId: string,
	projectIds: readonly string[],
) {
	const collection = await client.labrinth.collections.get(collectionId)
	const remove = new Set(projectIds)
	const next = collection.projects.filter((id) => !remove.has(id))
	if (next.length === collection.projects.length) return
	await client.labrinth.collections.edit(collectionId, { new_projects: next })
}

async function loadFeaturedCollectionIcon() {
	const response = await fetch(FEATURED_COLLECTION_ICON_PATH)
	if (!response.ok) throw new Error('Could not load the featured collection icon.')
	const blob = await response.blob()
	return new File([blob], 'featured-collection.webp', { type: 'image/webp' })
}

export function useCollectionIconFile() {
	const file = ref<File | null>(null)
	const preview = ref<string | null>(null)
	const loading = ref(false)
	let request = 0

	function clear() {
		request += 1
		file.value = null
		preview.value = null
		loading.value = false
	}

	function setFromFileList(files: File[]) {
		const next = files[0]
		if (!next) return
		const current = ++request
		loading.value = false
		file.value = next
		const reader = new FileReader()
		reader.onload = () => {
			if (current !== request) return
			preview.value = typeof reader.result === 'string' ? reader.result : null
		}
		reader.readAsDataURL(next)
	}

	async function setFeaturedIcon() {
		const current = ++request
		loading.value = true
		preview.value = FEATURED_COLLECTION_ICON_PATH
		try {
			const next = await loadFeaturedCollectionIcon()
			if (current !== request) return
			file.value = next
		} catch (error) {
			if (current !== request) return
			preview.value = null
			file.value = null
			throw error
		} finally {
			if (current === request) loading.value = false
		}
	}

	return { file, preview, loading, clear, setFromFileList, setFeaturedIcon }
}

export function useFeaturedCollectionSections() {
	const settings = useModerationSettings()

	function isSectionOpen(id: FeaturedCollectionSectionId) {
		return settings.value.get(sectionOpenSetting[id])
	}

	function setSectionOpen(id: FeaturedCollectionSectionId, open: boolean) {
		if (settings.value.get(sectionOpenSetting[id]) === open) return
		settings.value.set(sectionOpenSetting[id], open)
	}

	return { isSectionOpen, setSectionOpen }
}
