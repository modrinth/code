<template>
	<TeleportPopoutMenu
		:icon-only="appearance === 'icon'"
		:size="appearance === 'icon' ? 'xl' : 'xs'"
		:type="appearance === 'icon' ? 'colored-text' : 'outlined'"
		color="orange"
		placement="top-end"
		:label="status.label"
		:tooltip="status.label"
	>
		<template #trigger>
			<StarIcon
				v-if="status.icon === 'star'"
				aria-hidden="true"
				:fill="status.filled ? 'currentColor' : 'none'"
			/>
			<CircleStarIcon v-else-if="status.icon === 'circle-star'" aria-hidden="true" />
			<ListTodoIcon v-else aria-hidden="true" />
			<template v-if="appearance === 'action'">Feature</template>
		</template>
		<template #panel>
			<label class="sr-only" :for="searchId">Search collections</label>
			<Input
				:id="searchId"
				v-model="search"
				type="search"
				autocomplete="off"
				placeholder="Search collections..."
				wrapper-class="w-full"
			/>
			<p v-if="isPending" class="m-0 mt-2 text-sm text-secondary" role="status">
				Loading collections...
			</p>
			<p v-else-if="isError" class="m-0 mt-2 text-sm text-red" role="alert">
				{{ errorMessage(error) }}
			</p>
			<p v-else-if="!hasMatches" class="m-0 mt-2 text-sm text-secondary">No collections found.</p>
			<div
				v-else
				class="mt-2 max-h-[40rem] overflow-y-auto rounded-xl border border-solid border-surface-4 bg-surface-2 p-2 text-primary"
			>
				<Accordion
					v-for="section in sections"
					:key="section.id"
					:open-by-default="isSectionOpen(section.id)"
					button-class="m-0 w-full cursor-pointer border-none bg-transparent p-0 text-left"
					content-class="pb-1"
					@on-open="setSectionOpen(section.id, true)"
					@on-close="setSectionOpen(section.id, false)"
				>
					<template #button="{ open }">
						<span class="flex w-full items-center gap-2 py-1 text-contrast">
							<span class="font-semibold">{{ section.label }}</span>
							<span
								class="rounded-full bg-surface-5 px-2 py-0.5 text-xs font-semibold text-secondary"
							>
								{{ section.collections.length.toLocaleString('en-US') }}
							</span>
							<DropdownIcon
								class="ml-auto size-5 shrink-0 text-secondary transition-transform"
								:class="{ 'rotate-180': open }"
							/>
						</span>
					</template>
					<p v-if="section.collections.length === 0" class="m-0 px-2 py-2 text-sm text-secondary">
						No collections
					</p>
					<div
						v-for="collection in section.collections"
						:key="collection.id"
						class="flex items-center"
					>
						<Checkbox
							:model-value="containsProject(collection)"
							:disabled="isPendingCollection(collection.id)"
							:label="collection.name"
							class="popout-checkbox min-w-0 flex-1"
							@update:model-value="toggleProject.mutate(collection)"
						/>
						<ButtonLink
							v-tooltip="`Open ${collection.name} in a new tab`"
							type="quiet"
							size="sm"
							target="_blank"
							:to="`/collection/${collection.id}`"
							class="!w-8 shrink-0 !rounded-full !px-0"
							:aria-label="`Open ${collection.name} in a new tab`"
						>
							<ExternalIcon aria-hidden="true" />
						</ButtonLink>
					</div>
				</Accordion>
			</div>
		</template>
	</TeleportPopoutMenu>
</template>

<script setup lang="ts">
import { getApiErrorMessage, type Labrinth } from '@modrinth/api-client'
import {
	CircleStarIcon,
	DropdownIcon,
	ExternalIcon,
	ListTodoIcon,
	StarIcon,
} from '@modrinth/assets'
import {
	Accordion,
	ButtonLink,
	Checkbox,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	TeleportPopoutMenu,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, useId } from 'vue'

import {
	FEATURED_COLLECTION_SECTIONS,
	featuredCollectionSection,
	groupFeaturedCollections,
	potwVolume,
	useFeaturedCollectionSections,
} from '~/composables/featured-collections'
import {
	modrinthCollectionsQueryKey,
	modrinthCollectionsQueryOptions,
} from '~/composables/queries/collections'

const props = withDefaults(
	defineProps<{
		projectId: string
		appearance?: 'icon' | 'action'
	}>(),
	{ appearance: 'icon' },
)

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const { isSectionOpen, setSectionOpen } = useFeaturedCollectionSections()
const searchId = useId()
const search = ref('')
const pendingIds = ref<string[]>([])

const {
	data: collections,
	isPending,
	isError,
	error,
} = useQuery(modrinthCollectionsQueryOptions(client))

const status = computed(() => {
	const containing = (collections.value ?? []).filter((collection) =>
		collection.projects.includes(props.projectId),
	)
	const potw = containing.filter((collection) => featuredCollectionSection(collection) === 'potw')
	if (potw.length > 0) {
		const volume = potw.reduce<number | null>((highest, collection) => {
			const value = potwVolume(collection.name)
			if (value == null) return highest
			return highest == null || value > highest ? value : highest
		}, null)
		return {
			icon: 'star' as const,
			filled: true,
			label: volume == null ? 'Featured in POTW' : `Featured in POTW Vol. ${volume}`,
		}
	}

	const featured = containing.filter(
		(collection) => featuredCollectionSection(collection) === 'featured',
	)
	if (featured.length === 1) {
		return {
			icon: 'circle-star' as const,
			filled: false,
			label: `Featured in ${featured[0].name}`,
		}
	}
	if (featured.length > 1) {
		return {
			icon: 'circle-star' as const,
			filled: false,
			label: `Featured in ${featured.length.toLocaleString('en-US')} collections`,
		}
	}
	if (containing.length > 0) {
		return {
			icon: 'list-todo' as const,
			filled: false,
			label: 'Saved in staff collection',
		}
	}
	return { icon: 'star' as const, filled: false, label: 'Feature' }
})

const sections = computed(() => {
	const query = search.value.trim().toLowerCase()
	const groups = groupFeaturedCollections(collections.value ?? [], query)
	return FEATURED_COLLECTION_SECTIONS.map((section) => ({
		...section,
		collections: groups[section.id].slice().sort((a, b) => a.name.localeCompare(b.name)),
	})).filter((section) => query.length === 0 || section.collections.length > 0)
})

const hasMatches = computed(() => sections.value.length > 0)

const toggleProject = useMutation({
	mutationFn: async (collection: Labrinth.Collections.Collection) => {
		const projects = nextProjects(collection)
		await client.labrinth.collections.edit(collection.id, { new_projects: projects })
	},
	onMutate: async (collection) => {
		pendingIds.value = [...pendingIds.value, collection.id]
		await queryClient.cancelQueries({ queryKey: modrinthCollectionsQueryKey })
		const previous = queryClient.getQueryData<Labrinth.Collections.Collection[]>(
			modrinthCollectionsQueryKey,
		)
		const projects = nextProjects(collection)
		queryClient.setQueryData<Labrinth.Collections.Collection[]>(
			modrinthCollectionsQueryKey,
			(current) =>
				current?.map((item) => (item.id === collection.id ? { ...item, projects } : item)),
		)
		return { previous }
	},
	onError: (error, _collection, context) => {
		if (context?.previous) {
			queryClient.setQueryData(modrinthCollectionsQueryKey, context.previous)
		}
		addNotification({
			title: 'Could not update collection',
			text: errorMessage(error),
			type: 'error',
		})
	},
	onSettled: (_result, _error, collection) => {
		const next = [...pendingIds.value]
		const index = next.indexOf(collection.id)
		if (index >= 0) next.splice(index, 1)
		pendingIds.value = next
		void queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
})

function nextProjects(collection: Labrinth.Collections.Collection) {
	return collection.projects.includes(props.projectId)
		? collection.projects.filter((id) => id !== props.projectId)
		: [...collection.projects, props.projectId]
}

function containsProject(collection: Labrinth.Collections.Collection) {
	return collection.projects.includes(props.projectId)
}

function isPendingCollection(id: string) {
	return pendingIds.value.includes(id)
}

function errorMessage(value: unknown) {
	return getApiErrorMessage(value, 'Failed to load collections.')
}
</script>

<style scoped lang="scss">
.popout-checkbox {
	padding: var(--gap-sm) var(--gap-md);
	white-space: nowrap;

	&:hover {
		filter: brightness(0.95);
	}
}
</style>
