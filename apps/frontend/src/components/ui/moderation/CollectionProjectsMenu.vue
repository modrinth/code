<template>
	<FloatingMenu
		class="items-center"
		trigger="hover"
		placement="bottom-end"
		:show-delay="150"
		panel-class="!w-80"
		@open="requestProjects"
	>
		<button
			type="button"
			class="font-inherit inline-flex min-w-12 items-center justify-end rounded-lg border-0 bg-transparent px-2 py-1 tabular-nums text-inherit hover:bg-surface-3 hover:text-contrast"
		>
			{{ countLabel }}
		</button>
		<template #popper>
			<div
				v-if="showLoading"
				class="flex items-center justify-center gap-2 px-3 py-6 text-secondary"
				role="status"
			>
				<SpinnerIcon class="size-4 animate-spin" aria-hidden="true" />
				Loading projects
			</div>
			<div v-else-if="isError" class="flex flex-col items-start gap-2 px-2 py-2">
				<p class="m-0 text-red">{{ collectionErrorMessage(error) }}</p>
				<Button size="sm" @click="refetch()">Try again</Button>
			</div>
			<p v-else-if="menuProjects.length === 0" class="m-0 px-2 py-3 text-center text-secondary">
				No projects
			</p>
			<div v-else class="flex max-h-80 flex-col gap-2 overflow-y-auto overscroll-contain">
				<section v-for="group in projectGroups" :key="group.type" class="flex flex-col">
					<h3 class="m-0 px-2 py-1 text-xs font-bold text-secondary">{{ group.label }}</h3>
					<ul class="m-0 flex list-none flex-col p-0">
						<li
							v-for="project in group.projects"
							:key="project.id"
							class="flex items-center gap-2 rounded-lg px-1 py-1"
						>
							<Avatar :src="project.iconUrl" alt="" size="32px" no-shadow />
							<NuxtLink
								:to="project.to"
								target="_blank"
								rel="noopener noreferrer"
								class="min-w-0 flex-1 truncate text-left font-semibold text-contrast hover:underline"
							>
								{{ project.name }}
							</NuxtLink>
							<Button
								v-tooltip="'Remove from collection'"
								type="quiet"
								size="sm"
								class="shrink-0"
								:disabled="removeProject.isPending.value"
								:aria-label="`Remove ${project.name} from collection`"
								@mousedown.prevent
								@click="remove(project)"
							>
								<SpinnerIcon
									v-if="isRemoving(project.id)"
									class="animate-spin"
									aria-hidden="true"
								/>
								<XIcon v-else aria-hidden="true" />
								Remove
							</Button>
						</li>
					</ul>
				</section>
			</div>
		</template>
	</FloatingMenu>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { SpinnerIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	FloatingMenu,
	getProjectPagePath,
	getProjectTypeSortIndex,
	injectModrinthClient,
	injectNotificationManager,
} from '@modrinth/ui'
import { getPrimaryProjectType } from '@modrinth/utils'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'

import { collectionErrorMessage, fetchCollectionProjects } from '~/composables/featured-collections'
import { modrinthCollectionsQueryKey } from '~/composables/queries/collections'

const props = defineProps<{
	collectionId: string
	projectIds: string[]
}>()

const emit = defineEmits<{
	loaded: [projects: Labrinth.Projects.v3.Project[]]
}>()

const PROJECT_TYPE_LABELS: Record<string, string> = {
	mod: 'Mods',
	resourcepack: 'Resource Packs',
	datapack: 'Data Packs',
	shader: 'Shaders',
	modpack: 'Modpacks',
	plugin: 'Plugins',
	server: 'Servers',
	project: 'Projects',
}

type MenuProject = {
	id: string
	name: string
	iconUrl: string | null
	to: string
	downloads: number
	projectType: string
}

const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
const requested = ref(false)

const queryKey = computed(() => projectsQueryKey(props.collectionId, props.projectIds))

const { data, error, isError, isFetching, refetch } = useQuery({
	queryKey,
	queryFn: ({ queryKey: key }) => fetchCollectionProjects(client, key[3]),
	enabled: computed(() => requested.value && props.projectIds.length > 0),
	staleTime: 1000 * 60 * 5,
})

const countLabel = computed(() => props.projectIds.length.toLocaleString('en-US'))
const showLoading = computed(() => !data.value && (!isError.value || isFetching.value))
const menuProjects = computed(() => {
	const projects = data.value
	if (!projects) return []
	const byId = new Map(projects.map((project) => [project.id, project]))
	return props.projectIds.map((id) => {
		const project = byId.get(id)
		if (!project) {
			return {
				id,
				name: id,
				iconUrl: null,
				to: `/project/${id}`,
				downloads: 0,
				projectType: 'unknown',
			}
		}
		return {
			id: project.id,
			name: project.name,
			iconUrl: project.icon_url || null,
			to: getProjectPagePath(project),
			downloads: project.downloads,
			projectType: getPrimaryProjectType(project),
		}
	})
})

const projectGroups = computed(() => {
	const groups = new Map<string, MenuProject[]>()
	for (const project of menuProjects.value) {
		const list = groups.get(project.projectType) ?? []
		list.push(project)
		groups.set(project.projectType, list)
	}
	return [...groups.keys()]
		.sort((a, b) => groupSortIndex(a) - groupSortIndex(b) || a.localeCompare(b))
		.map((type) => ({
			type,
			label: PROJECT_TYPE_LABELS[type] ?? 'Unknown',
			projects: (groups.get(type) ?? []).slice().sort(compareDownloads),
		}))
})

watch(
	data,
	(projects) => {
		if (projects) emit('loaded', projects)
	},
	{ immediate: true },
)

function requestProjects() {
	requested.value = true
}

function groupSortIndex(type: string) {
	if (type === 'unknown') return getProjectTypeSortIndex('project') + 1
	return getProjectTypeSortIndex(type)
}

function compareDownloads(a: MenuProject, b: MenuProject) {
	return b.downloads - a.downloads || a.name.localeCompare(b.name, 'en', { sensitivity: 'base' })
}

type RemoveInput = {
	project: MenuProject
	nextIds: string[]
}

const removeProject = useMutation({
	mutationFn: (input: RemoveInput) =>
		client.labrinth.collections.edit(props.collectionId, { new_projects: input.nextIds }),
	onMutate: async (input) => {
		await queryClient.cancelQueries({ queryKey: modrinthCollectionsQueryKey })
		await queryClient.cancelQueries({ queryKey: ['collection', props.collectionId, 'projects'] })
		const previousCollections = queryClient.getQueryData<Labrinth.Collections.Collection[]>(
			modrinthCollectionsQueryKey,
		)
		if (data.value) {
			queryClient.setQueryData(
				projectsQueryKey(props.collectionId, input.nextIds),
				data.value.filter((project) => project.id !== input.project.id),
			)
		}
		queryClient.setQueryData<Labrinth.Collections.Collection[]>(
			modrinthCollectionsQueryKey,
			(current) => {
				if (!current) return current
				return current.map((collection) =>
					collection.id === props.collectionId
						? {
								...collection,
								projects: collection.projects.filter((id) => id !== input.project.id),
							}
						: collection,
				)
			},
		)
		return { previousCollections }
	},
	onSuccess: (_result, input) => {
		addNotification({
			title: 'Removed from collection',
			text: input.project.name,
			type: 'success',
		})
	},
	onError: (removeError, _input, context) => {
		if (context?.previousCollections) {
			queryClient.setQueryData(modrinthCollectionsQueryKey, context.previousCollections)
		}
		addNotification({
			title: 'Could not remove project',
			text: collectionErrorMessage(removeError),
			type: 'error',
		})
	},
	onSettled: async () => {
		await queryClient.invalidateQueries({ queryKey: modrinthCollectionsQueryKey })
	},
})

function remove(project: MenuProject) {
	if (removeProject.isPending.value) return
	removeProject.mutate({
		project,
		nextIds: props.projectIds.filter((id) => id !== project.id),
	})
}

function isRemoving(id: string) {
	return removeProject.isPending.value && removeProject.variables.value?.project.id === id
}

function projectsQueryKey(collectionId: string, projectIds: readonly string[]) {
	return ['collection', collectionId, 'projects', [...projectIds].sort()] as const
}
</script>
