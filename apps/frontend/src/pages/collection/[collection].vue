<template>
	<div v-if="isLoading" class="flex min-h-[50vh] items-center justify-center">
		<SpinnerIcon class="h-12 w-12 animate-spin text-brand" />
	</div>
	<template v-else-if="collection && creator">
		<ConfirmModal
			v-if="canEdit"
			ref="deleteModal"
			:title="formatMessage(messages.deleteModalTitle)"
			:description="formatMessage(messages.deleteModalDescription)"
			:has-to-type="false"
			:proceed-label="formatMessage(commonMessages.deleteLabel)"
			@proceed="deleteCollection()"
		/>
		<NewModal
			v-if="canEdit"
			ref="editModal"
			:header="formatMessage(messages.editCollection)"
			max-width="550px"
			width="550px"
		>
			<div class="flex w-full flex-col gap-6">
				<div class="flex flex-col gap-2.5">
					<span class="text-md font-semibold text-contrast">
						{{ formatMessage(messages.iconLabel) }}
					</span>
					<div class="flex items-center gap-4">
						<Avatar
							:src="deletedIcon ? null : previewImage ? previewImage : collection.icon_url"
							:alt="collection.name"
							size="108px"
							no-shadow
						/>
						<div class="flex flex-col items-start gap-2">
							<FileButton
								id="collection-icon-input"
								:disabled="!globals?.max_collection_icon_size"
								:max-size="globals?.max_collection_icon_size"
								accept="image/png,image/jpeg,image/gif,image/webp"
								:prompt="formatMessage(messages.uploadIconAriaLabel)"
								:aria-label="formatMessage(messages.uploadIconAriaLabel)"
								@change="showPreviewImage"
							>
								<UploadIcon aria-hidden="true" />
							</FileButton>
							<Button
								v-if="!deletedIcon && (previewImage || collection.icon_url)"
								@click="removeIcon"
							>
								<TrashIcon aria-hidden="true" />
								{{ formatMessage(messages.removeIconButton) }}
							</Button>
						</div>
					</div>
				</div>
				<div class="flex flex-col gap-2.5">
					<label class="text-md font-semibold text-contrast" for="collection-title">
						{{ formatMessage(commonMessages.titleLabel) }}
					</label>
					<Input
						id="collection-title"
						v-model="current.name"
						:maxlength="255"
						:placeholder="formatMessage(messages.namePlaceholder)"
						autocomplete="off"
					/>
				</div>
				<div class="flex flex-col gap-2.5">
					<label class="text-md font-semibold text-contrast" for="collection-description">
						{{ formatMessage(commonMessages.descriptionLabel) }}
					</label>
					<Textarea
						id="collection-description"
						v-model="current.description"
						:maxlength="255"
						:placeholder="formatMessage(messages.descriptionPlaceholder)"
					/>
				</div>
				<div class="flex flex-col gap-2.5">
					<label for="collection-visibility" class="text-md font-semibold text-contrast">
						{{ formatMessage(commonMessages.visibilityLabel) }}
					</label>
					<SegmentedControl
						id="collection-visibility"
						v-model="current.status"
						:aria-label="formatMessage(commonMessages.visibilityLabel)"
						:items="['listed', 'unlisted', 'private']"
						:format-label="
							(item) =>
								item === 'listed'
									? formatMessage(commonMessages.publicLabel)
									: formatMessage(commonMessages[`${item}Label`])
						"
					/>
				</div>
				<div class="flex justify-end gap-2.5">
					<Button type="outlined" @click="() => editModal?.hide()">
						<XIcon aria-hidden="true" />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button type="colored" color="brand" :disabled="saving" @click="save()">
						<SpinnerIcon v-if="saving" class="animate-spin" aria-hidden="true" />
						<SaveIcon v-else aria-hidden="true" />
						{{
							saving
								? formatMessage(commonMessages.savingButton)
								: formatMessage(commonMessages.saveButton)
						}}
					</Button>
				</div>
			</div>
		</NewModal>
		<NormalPage
			:sidebar="cosmetics.leftContentLayout ? 'left' : 'right'"
			:class="{
				'min-[1060px]:[--ad-slot-height:280px] min-[1060px]:[--ad-slot-width:336px] min-[1060px]:[--page-sidebar-width:21rem]':
					flags.largeAdSlot && !auth.user,
			}"
		>
			<template #header>
				<div class="flex flex-col gap-4">
					<ClientOnly>
						<nuxt-link
							v-if="returnLink"
							:to="returnLink.link"
							class="flex w-fit items-center gap-1 text-brand-blue hover:underline"
						>
							<ChevronLeftIcon aria-hidden="true" />
							{{ formatMessage(returnLink.message, { user: creator.username }) }}
						</nuxt-link>
					</ClientOnly>
					<div class="grid grid-cols-[auto_1fr] gap-4 sm:grid-cols-[auto_1fr_auto]">
						<Avatar :src="collection.icon_url" :raw-src="collection.raw_icon_url" size="64px" />
						<div class="flex flex-col gap-3">
							<h1 class="heading-2xl">
								{{ collection.name }}
							</h1>
							<div class="flex items-center gap-2">
								<template v-if="canEdit || collection.status !== 'listed'">
									<div class="flex items-center gap-1">
										<template v-if="collection.status === 'listed'">
											<GlobeIcon aria-hidden="true" />
											{{ formatMessage(commonMessages.publicLabel) }}
										</template>
										<template v-else-if="collection.status === 'unlisted'">
											<LinkIcon aria-hidden="true" />
											{{ formatMessage(commonMessages.unlistedLabel) }}
										</template>
										<template v-else-if="collection.status === 'private'">
											<LockIcon aria-hidden="true" />
											{{ formatMessage(commonMessages.privateLabel) }}
										</template>
										<template v-else-if="collection.status === 'rejected'">
											<XIcon aria-hidden="true" />
											{{ formatMessage(commonMessages.rejectedLabel) }}
										</template>
									</div>
									<span class="text-secondary">•</span>
								</template>
								<span>
									<IntlFormatted
										:message-id="messages.projectsCountLabel"
										:values="{
											count: formatCompactNumber(projects?.length || 0),
											type: formatMessage(
												getProjectTypeSentenceMessage(
													projectTypes.length === 1 ? projectTypes[0] : 'project',
												),
												{
													count: formatCompactNumberPlural(projects?.length || 0),
												},
											),
										}"
									>
										<template #stat="{ children }">
											<span>
												<component :is="() => normalizeChildren(children)" />
											</span>
										</template>
									</IntlFormatted>
								</span>
							</div>
						</div>
						<div class="col-span-2 flex items-center gap-2 sm:col-span-1">
							<template v-if="canEdit">
								<Button size="xl" @click="openEditModal">
									<EditIcon aria-hidden="true" />
									{{ formatMessage(commonMessages.editButton) }}
								</Button>
								<TeleportOverflowMenu
									type="quiet"
									size="xl"
									:label="formatMessage(commonMessages.moreOptionsButton)"
									:options="[
										{
											id: 'delete',
											label: formatMessage(commonMessages.deleteLabel),
											tone: 'red',
											action: () => deleteModal?.show(),
										},
									]"
								>
									<MoreVerticalIcon aria-hidden="true" />
									<template #delete>
										<TrashIcon aria-hidden="true" />
										{{ formatMessage(commonMessages.deleteLabel) }}
									</template>
								</TeleportOverflowMenu>
							</template>
						</div>
					</div>
					<HorizontalRule />
				</div>
			</template>
			<template #sidebar>
				<SidebarCard
					v-if="collection.description"
					:title="formatMessage(commonMessages.descriptionLabel)"
				>
					<div
						v-if="supportsMarkdown"
						class="description-body"
						v-html="renderString(collection.description)"
					/>
					<p v-else class="m-0 break-words">{{ collection.description }}</p>
				</SidebarCard>
				<SidebarCard
					v-if="collection.id !== 'following'"
					:title="formatMessage(messages.curatedByLabel)"
				>
					<div class="flex items-center gap-2">
						<nuxt-link
							:to="`/user/${creator.username}`"
							aria-hidden="true"
							tabindex="-1"
							class="flex shrink-0"
						>
							<Avatar :src="creator.avatar_url" size="32px" circle />
						</nuxt-link>
						<div class="flex min-w-0 flex-col gap-0.5">
							<nuxt-link
								:to="`/user/${creator.username}`"
								class="truncate leading-[1.2] text-primary hover:underline"
							>
								{{ creator.username }}
							</nuxt-link>
							<CreatorStatusStats
								v-if="showCreatorStats && creator?.id"
								:id="creator.id"
								kind="user"
								class="!mt-0"
							/>
						</div>
					</div>
				</SidebarCard>
				<AdPlaceholder v-if="!auth.user" />
				<SidebarCard
					v-if="collection.id !== 'following'"
					:title="formatMessage(commonMessages.detailsLabel)"
				>
					<div class="flex flex-col gap-2">
						<span
							v-tooltip="formatDateTime(collection.created)"
							class="flex w-fit items-center gap-2"
						>
							<CalendarIcon aria-hidden="true" />
							{{
								formatMessage(messages.createdAtLabel, {
									ago: formatRelativeTime(collection.created),
								})
							}}
						</span>
						<span
							v-if="showUpdatedDate"
							v-tooltip="formatDateTime(collection.updated)"
							class="flex w-fit items-center gap-2"
						>
							<UpdatedIcon aria-hidden="true" />
							{{
								formatMessage(messages.updatedAtLabel, {
									ago: formatRelativeTime(collection.updated),
								})
							}}
						</span>
					</div>
				</SidebarCard>
			</template>
			<NavTabs
				v-if="projects && projectTypes.length > 1"
				:links="[
					{
						label: formatMessage(commonMessages.allProjectType),
						href: `/collection/${collection.id}`,
					},
					...projectTypes.map((x) => {
						return {
							label: formatMessage(getProjectTypeCategoryMessage(x)),
							href: `/collection/${collection.id}/${x}s`,
						}
					}),
				]"
				replace
				page-nav
			/>

			<ProjectList
				v-if="projects && projects?.length > 0"
				:projects="displayedProjects"
				:layout="cosmetics.searchDisplayMode.collection"
			>
				<template v-if="canEdit || collection.id === 'following'" #actions="{ project }">
					<Button
						v-if="canEdit"
						class="remove-btn"
						:disabled="removing"
						@click="() => removeProject(project)"
					>
						<SpinnerIcon v-if="removing" class="animate-spin" aria-hidden="true" />
						<XIcon v-else aria-hidden="true" />
						{{ formatMessage(messages.removeProjectButton) }}
					</Button>
					<Button v-if="collection.id === 'following'" @click="unfollowProject(project)">
						<HeartMinusIcon aria-hidden="true" />
						{{ formatMessage(messages.unfollowProjectButton) }}
					</Button>
				</template>
			</ProjectList>
			<EmptyState v-else :icon="PackageOpenIcon" :heading="formatMessage(messages.noProjectsLabel)">
				<template #actions>
					<ButtonLink
						v-if="auth.user && auth.user.id === creator.id"
						type="colored"
						color="brand"
						class="mx-auto w-min"
						to="/discover/mods"
					>
						<CompassIcon class="size-5" />
						{{ formatMessage(messages.discoverModsButton) }}
					</ButtonLink>
				</template>
			</EmptyState>
		</NormalPage>
	</template>
</template>

<script setup>
import {
	CalendarIcon,
	ChevronLeftIcon,
	CompassIcon,
	EditIcon,
	GlobeIcon,
	HeartMinusIcon,
	LinkIcon,
	LockIcon,
	MoreVerticalIcon,
	PackageOpenIcon,
	SaveIcon,
	SpinnerIcon,
	TrashIcon,
	UpdatedIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	ButtonLink,
	catalogProjectTypes,
	commonMessages,
	commonProjectTypeCategoryMessages,
	commonProjectTypeSentenceMessages,
	ConfirmModal,
	defineMessage,
	defineMessages,
	EmptyState,
	FileButton,
	filterProjectsByType,
	HorizontalRule,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	IntlFormatted,
	NavTabs,
	NewModal,
	normalizeChildren,
	NormalPage,
	parseProjectTypeRouteParam,
	ProjectList,
	SegmentedControl,
	SidebarCard,
	TeleportOverflowMenu,
	Textarea,
	useCompactNumber,
	useFormatDateTime,
	useGlobals,
	useRelativeTime,
	useSavable,
	useVIntl,
} from '@modrinth/ui'
import { isAdmin, renderString } from '@modrinth/utils'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import dayjs from 'dayjs'
import { onServerPrefetch } from 'vue'

import CreatorStatusStats from '~/components/CreatorStatusStats.vue'
import AdPlaceholder from '~/components/ui/AdPlaceholder.vue'
import { useShowCreatorStatsOnPublicPages } from '~/composables/creator-project-stats'

useSeoMeta({
	robots: 'noindex',
})

const { data: globals } = useGlobals()

const { handleError } = injectNotificationManager()
const api = injectModrinthClient()
const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()
const { formatCompactNumber, formatCompactNumberPlural } = useCompactNumber()
const formatDateTime = useFormatDateTime({
	timeStyle: 'short',
	dateStyle: 'long',
})

const route = useNativeRoute()
const router = useRouter()
const auth = await useAuth()
const showCreatorStats = useShowCreatorStatsOnPublicPages()
const cosmetics = useCosmetics()
const flags = useFeatureFlags()
const queryClient = useQueryClient()
async function fetchProjectsByIds(projectIds) {
	const segmentSize = 800
	const segments = []
	for (let i = 0; i < projectIds.length; i += segmentSize) {
		segments.push(projectIds.slice(i, i + segmentSize))
	}
	const results = await Promise.all(
		segments.map((ids) => api.labrinth.projects_v3.getMultiple(ids)),
	)
	return results.flat()
}

async function fetchFollowedProjects(userId) {
	return api.labrinth.users_v3.getFollowedProjects(userId)
}

const messages = defineMessages({
	collectionDescription: {
		id: 'collection.description',
		defaultMessage: '{description} - View the collection {name} by {username} on Modrinth',
	},
	collectionTitle: {
		id: 'collection.title',
		defaultMessage: '{name} - Collection',
	},
	removeIconButton: {
		id: 'collection.button.remove-icon',
		defaultMessage: 'Remove icon',
	},
	iconLabel: {
		id: 'collection.icon-label',
		defaultMessage: 'Icon',
	},
	editCollection: {
		id: 'collection.edit',
		defaultMessage: 'Edit collection',
	},
	namePlaceholder: {
		id: 'collection.name-placeholder',
		defaultMessage: 'Enter collection name...',
	},
	descriptionPlaceholder: {
		id: 'collection.description-placeholder',
		defaultMessage: 'This is a collection of...',
	},
	createdAtLabel: {
		id: 'collection.label.created-at',
		defaultMessage: 'Created {ago}',
	},
	collectionNotFoundError: {
		id: 'collection.error.not-found',
		defaultMessage: 'Collection not found',
	},
	curatedByLabel: {
		id: 'collection.label.curated-by',
		defaultMessage: 'Curated by',
	},
	deleteModalDescription: {
		id: 'collection.delete-modal.description',
		defaultMessage: 'This will permanently delete this collection. This action cannot be undone.',
	},
	deleteModalTitle: {
		id: 'collection.delete-modal.title',
		defaultMessage: 'Are you sure you want to delete this collection?',
	},
	followingCollectionDescription: {
		id: 'collection.description.following',
		defaultMessage: "Auto-generated collection of all the projects you're following.",
	},
	noProjectsLabel: {
		id: 'collection.label.no-projects',
		defaultMessage: 'No projects in collection yet',
	},
	discoverModsButton: {
		id: 'collection.button.discover-mods',
		defaultMessage: 'Discover mods',
	},
	uploadIconAriaLabel: {
		id: 'collection.aria-label.upload-icon',
		defaultMessage: 'Upload icon',
	},
	projectsCountLabel: {
		id: 'collection.label.projects-count',
		defaultMessage: '{count, plural, =0 {No projects yet} other {<stat>{count}</stat> {type}}}',
	},
	removeProjectButton: {
		id: 'collection.button.remove-project',
		defaultMessage: 'Remove project',
	},
	unfollowProjectButton: {
		id: 'collection.button.unfollow-project',
		defaultMessage: 'Unfollow project',
	},
	updatedAtLabel: {
		id: 'collection.label.updated-at',
		defaultMessage: 'Updated {ago}',
	},
})

const returnLink = computed(() => {
	const from = router.options?.history?.state?.back
	if (from?.startsWith('/dashboard/collections')) {
		return {
			link: from,
			message: defineMessage({
				id: 'collection.return-link.dashboard-collections',
				defaultMessage: 'Your collections',
			}),
		}
	} else if (from?.startsWith('/user/')) {
		return {
			link: from,
			message: defineMessage({
				id: 'collection.return-link.user',
				defaultMessage: `{user}'s profile`,
			}),
		}
	}
	return null
})

const collectionId = useRouteId('collection')
const isFollowingCollection = computed(() => collectionId === 'following')

// Static collection for "following" page
const followingCollection = computed(() =>
	isFollowingCollection.value
		? {
				id: 'following',
				icon_url: 'https://cdn.modrinth.com/follow-collection.png',
				name: formatMessage(commonMessages.followedProjectsLabel),
				description: formatMessage(messages.followingCollectionDescription),
				status: 'private',
				user: auth.value.user?.id,
				created: auth.value.user?.created,
				updated: auth.value.user?.created,
			}
		: null,
)

// Query for regular collections
const {
	data: fetchedCollection,
	refetch: refreshFetchedCollection,
	error: collectionError,
	isPending: collectionIsPending,
} = useQuery({
	queryKey: computed(() => ['collection', collectionId]),
	queryFn: () => api.labrinth.collections.get(collectionId),
	enabled: computed(() => !!collectionId && !isFollowingCollection.value),
})

watch(
	collectionError,
	(error) => {
		if (error && collectionId && !isFollowingCollection.value) {
			const status = error.statusCode ?? error.status ?? 404
			showError({
				fatal: true,
				statusCode: status,
				message: formatMessage(messages.collectionNotFoundError),
			})
		}
	},
	{ immediate: true },
)

// Unified collection ref
const collection = computed(() => followingCollection.value ?? fetchedCollection.value)
const refreshCollection = async () => {
	if (!isFollowingCollection.value) {
		await refreshFetchedCollection()
	}
}

// Query for creator (only for regular collections)
const { data: fetchedCreator, isPending: creatorIsPending } = useQuery({
	queryKey: computed(() => ['user', collection.value?.user]),
	queryFn: () => api.labrinth.users_v2.get(collection.value.user),
	enabled: computed(() => !isFollowingCollection.value && !!collection.value?.user),
})

// Unified creator ref
const creator = computed(() =>
	isFollowingCollection.value ? auth.value.user : fetchedCreator.value,
)

const supportsMarkdown = computed(() => creator.value?.id === '2REoufqX')

// Query for public projects
const { data: creatorPublicProjectsSearch } = useQuery({
	queryKey: computed(() => ['user', creator.value?.username, 'public-projects-search']),
	queryFn: () =>
		api.labrinth.projects_v3.search({
			facets: [[`author:${creator.value.username}`]],
			limit: 1,
		}),
	enabled: computed(
		() =>
			!isFollowingCollection.value &&
			collection.value?.status === 'listed' &&
			!!creator.value?.username,
	),
})

const creatorHasPublicProjects = computed(
	() => (creatorPublicProjectsSearch.value?.total_hits ?? 0) > 0,
)

// Query for followed projects
const {
	data: followedProjects,
	refetch: refetchFollowedProjects,
	isLoading: followedProjectsIsLoading,
} = useQuery({
	queryKey: computed(() => ['user', auth.value.user?.id, 'follows']),
	queryFn: async () => fetchFollowedProjects(auth.value.user.id),
	enabled: computed(() => isFollowingCollection.value && !!auth.value.user?.id),
})

// Query for collection projects
const {
	data: collectionProjects,
	refetch: refetchCollectionProjects,
	isLoading: collectionProjectsIsLoading,
} = useQuery({
	queryKey: computed(() => ['projects', collection.value?.projects]),
	queryFn: () => fetchProjectsByIds(collection.value.projects),
	enabled: computed(() => !isFollowingCollection.value && !!collection.value?.projects?.length),
})

// Unified projects ref
const projects = computed(() =>
	isFollowingCollection.value ? followedProjects.value : collectionProjects.value,
)

// Loading state
const isLoading = computed(() => {
	if (!import.meta.client) return false

	if (isFollowingCollection.value) {
		return followedProjectsIsLoading.value
	}
	return collectionIsPending.value || creatorIsPending.value || collectionProjectsIsLoading.value
})

onServerPrefetch(async () => {
	if (isFollowingCollection.value) {
		const userId = auth.value.user?.id
		if (!userId) return

		await queryClient.ensureQueryData({
			queryKey: ['user', userId, 'follows'],
			queryFn: () => fetchFollowedProjects(userId),
		})
		return
	}

	if (!collectionId) return

	const collectionData = await queryClient.ensureQueryData({
		queryKey: ['collection', collectionId],
		queryFn: () => api.labrinth.collections.get(collectionId),
	})

	if (collectionData?.user) {
		const creatorData = await queryClient.ensureQueryData({
			queryKey: ['user', collectionData.user],
			queryFn: () => api.labrinth.users_v2.get(collectionData.user),
		})

		if (collectionData.status === 'listed' && creatorData?.username) {
			await queryClient.ensureQueryData({
				queryKey: ['user', creatorData.username, 'public-projects-search'],
				queryFn: () =>
					api.labrinth.projects_v3.search({
						facets: [[`author:${creatorData.username}`]],
						limit: 1,
					}),
			})
		}
	}

	if (collectionData?.projects?.length) {
		await queryClient.ensureQueryData({
			queryKey: ['projects', collectionData.projects],
			queryFn: () => fetchProjectsByIds(collectionData.projects),
		})
	}
})

watch(
	[collection, creator, creatorHasPublicProjects],
	([col, cre, hasPublicProjects]) => {
		if (col && cre) {
			const canonicalUrl = col ? `https://modrinth.com/collection/${col.id}` : undefined
			useSeoMeta({
				title: formatMessage(messages.collectionTitle, { name: col.name }),
				description: formatMessage(messages.collectionDescription, {
					name: col.name,
					description: col.description,
					username: cre.username,
				}),
				ogTitle: formatMessage(messages.collectionTitle, { name: col.name }),
				ogDescription: col.description,
				ogImage: col.icon_url ?? 'https://cdn.modrinth.com/placeholder-square.png',
				ogUrl: canonicalUrl,
				robots: col.status === 'listed' && hasPublicProjects ? 'all' : 'noindex',
			})
			useHead({
				link: [
					{
						rel: 'canonical',
						href: canonicalUrl,
					},
				],
			})
		}
	},
	{ immediate: true },
)

const canEdit = computed(
	() =>
		collection.value &&
		auth.value.user &&
		(auth.value.user.id === collection.value.user || isAdmin(auth.value.user)) &&
		collection.value.id !== 'following',
)

const projectTypes = computed(() => catalogProjectTypes(projects.value ?? []))

const displayedProjects = computed(() =>
	filterProjectsByType(projects.value ?? [], parseProjectTypeRouteParam(route.params.projectType))
		.slice()
		.sort((a, b) => b.downloads - a.downloads),
)

function getProjectTypeSentenceMessage(type) {
	return commonProjectTypeSentenceMessages[type] ?? commonProjectTypeSentenceMessages.project
}

function getProjectTypeCategoryMessage(type) {
	return commonProjectTypeCategoryMessages[type] ?? commonProjectTypeCategoryMessages.project
}

const showUpdatedDate = computed(() => {
	if (!collection.value?.updated || !collection.value?.created) {
		return false
	}
	return dayjs(collection.value.updated).diff(dayjs(collection.value.created), 'minute') > 1
})

const editModal = ref(null)
const deleteModal = ref(null)
const icon = ref(null)
const deletedIcon = ref(false)
const previewImage = ref(null)
const saving = ref(false)
const removing = ref(false)

const {
	saved,
	current,
	reset,
	save: saveCollection,
} = useSavable(
	() => ({
		name: collection.value?.name ?? '',
		description: collection.value?.description || null,
		status: collection.value?.status ?? 'private',
	}),
	async (changes) => {
		saving.value = true
		startLoading()
		try {
			if (deletedIcon.value) {
				await api.labrinth.collections.deleteIcon(collection.value.id)
			} else if (icon.value) {
				const ext = icon.value?.type?.split('/').pop()
				if (!ext) throw new Error('Invalid file type')
				await api.labrinth.collections.editIcon(collection.value.id, icon.value, ext)
			}

			if (Object.keys(changes).length > 0) {
				await api.labrinth.collections.edit(collection.value.id, changes)
			}

			await refreshCollection().then(reset)

			icon.value = null
			deletedIcon.value = false
			previewImage.value = null

			editModal.value?.hide()
		} catch (err) {
			handleError(err)
		} finally {
			await initUserCollections()
			stopLoading()
			saving.value = false
		}
	},
)

async function unfollowProject(project) {
	await userFollowProject(project)
	await refetchFollowedProjects()
}

async function removeProject(project) {
	removing.value = true
	startLoading()
	try {
		const currentProjects = collection.value.projects || []
		const updatedProjects = currentProjects.filter((id) => id !== project.id)

		await api.labrinth.collections.edit(collection.value.id, {
			new_projects: updatedProjects,
		})

		await refreshCollection()
		await refetchCollectionProjects()
		await initUserCollections()
	} catch (err) {
		handleError(err)
	} finally {
		removing.value = false
		stopLoading()
	}
}

const save = async () => {
	const hasIconChanges = deletedIcon.value || icon.value
	const hasCollectionChanges = computed(() => {
		const keys = Object.keys(current.value)
		for (const key of keys) {
			if (saved.value[key] !== current.value[key]) {
				return true
			}
		}
		return false
	}).value

	if (!hasCollectionChanges && !hasIconChanges) {
		return
	}

	if (hasCollectionChanges) {
		saveCollection()
	} else {
		saving.value = true
		startLoading()
		try {
			if (deletedIcon.value) {
				await api.labrinth.collections.deleteIcon(collection.value.id)
			} else if (icon.value) {
				const ext = icon.value?.type?.split('/').pop()
				if (!ext) throw new Error('Invalid file type')
				await api.labrinth.collections.editIcon(collection.value.id, icon.value, ext)
			}

			await refreshCollection().then(reset)

			icon.value = null
			deletedIcon.value = false
			previewImage.value = null

			editModal.value?.hide()
		} catch (err) {
			handleError(err)
		} finally {
			await initUserCollections()
			stopLoading()
			saving.value = false
		}
	}
}

async function deleteCollection() {
	startLoading()
	try {
		await api.labrinth.collections.delete(collection.value.id)
		if (auth.value.user.id === collection.value.user) {
			await navigateTo('/dashboard/collections')
		} else {
			await navigateTo(`/user/${collection.value.user}/collections`)
		}
	} catch (err) {
		handleError(err)
	}
	await initUserCollections()
	stopLoading()
}

function removeIcon() {
	deletedIcon.value = true
	icon.value = null
	previewImage.value = null
}

function showPreviewImage(files) {
	const reader = new FileReader()
	icon.value = files[0]
	deletedIcon.value = false
	reader.readAsDataURL(icon.value)
	reader.onload = (event) => {
		previewImage.value = event.target.result
	}
}

function openEditModal(event) {
	reset()
	icon.value = null
	deletedIcon.value = false
	previewImage.value = null
	editModal.value?.show(event)
}
</script>

<style scoped>
.animated-dropdown {
	/* Omorphia's dropdowns are harcoded in width, so we need to override that */
	width: 100% !important;
}

:deep(.description-body) {
	p {
		margin: 0;
	}

	a {
		color: var(--color-brand);
		font-weight: 600;
	}

	a:hover {
		text-decoration: underline;
	}
}
</style>
