<template>
	<article
		ref="card"
		class="card-surface version-card flex min-w-0 flex-col gap-3 overflow-clip bg-surface-2 p-2.5 pb-0.5 shadow-none @container/review-version"
		:class="withheld ? 'border-orange' : 'border-transparent'"
	>
		<div class="flex min-w-0 flex-1 flex-wrap items-start gap-2 gap-x-4">
			<div class="mt-0.5 flex min-w-0 flex-1 flex-wrap items-center gap-2">
				<VersionChannelIndicator
					:channel="version.version_type"
					:title="versionChannels[version.version_type]"
					size="sm"
				/>
				<TagTagItem
					v-for="loader in platforms"
					:key="loader"
					:tag="loader"
					:suffix="mrpackLoaderSuffix"
				/>
				<TagItem v-for="game in gameVersions" :key="game">{{ game }}</TagItem>
				<EnvironmentTags v-if="version.environment" :environment="version.environment" />
				<TagItem
					v-if="withheld"
					class="!border-orange-highlight !bg-orange-highlight font-semibold capitalize !text-orange"
					>Withheld</TagItem
				>
				<TagItem v-if="version.status !== 'listed'">{{
					versionLabels[version.status] ?? 'Unknown'
				}}</TagItem>
			</div>
			<div class="ml-auto flex flex-wrap items-center justify-end gap-1.5 text-sm text-secondary">
				<span>{{
					version.dependencies.length === 1
						? `${version.dependencies.length} dep`
						: `${version.dependencies.length} deps`
				}}</span>
				<BulletDivider aria-hidden="true" />
				<span
					class="inline-flex items-center gap-1"
					:title="`${'Downloads'}: ${formatNumber(version.downloads)}`"
				>
					<DownloadIcon class="size-4" aria-hidden="true" />{{
						formatCompactNumber(version.downloads)
					}}
				</span>
				<BulletDivider aria-hidden="true" />
				<time :datetime="version.date_published" :title="formatDateTime(version.date_published)">{{
					relativeTime(version.date_published)
				}}</time>
				<div class="flex gap-0">
					<EditVersionMenu v-if="editable" color="default" size="sm" @edit="emit('edit', $event)" />
					<Button
						v-if="version.files.length"
						v-tooltip="'Open files in Slicer'"
						aria-label="Open files in Slicer"
						:loading="loadingSlicerButton === 'version'"
						type="quiet"
						circular
						size="sm"
						icon-only
						@click="openVersionInSlicer"
					>
						<SpinnerIcon
							v-if="loadingSlicerButton === 'version'"
							class="animate-spin motion-reduce:animate-none"
							aria-hidden="true"
						/>
						<CoffeeIcon v-else aria-hidden="true" />
					</Button>
					<ButtonLink
						v-tooltip="'View version'"
						:to="versionHref"
						aria-label="View version"
						target="_blank"
						type="quiet"
						circular
						size="sm"
						icon-only
					>
						<ExternalIcon />
					</ButtonLink>
				</div>
			</div>
		</div>
		<div class="flex flex-col gap-1.5">
			<div
				v-for="file in version.files"
				:key="file.url"
				class="min-w-0 rounded-lg bg-surface-1 px-3 py-2"
			>
				<div class="flex w-full min-w-0 flex-wrap items-center justify-between gap-2.5">
					<div class="min-w-0 break-all font-medium">
						{{ file.filename }}
						<span class="ml-1 text-sm font-normal text-secondary">
							({{ formatBytes(file.size) }})
						</span>
					</div>
					<div class="flex flex-wrap items-center gap-0.5 text-sm text-secondary">
						<span v-if="!file.primary" class="mr-1">{{
							file.file_type && file.file_type !== 'unknown' ? fileTypes[file.file_type] : 'Unknown'
						}}</span>
						<Button
							v-if="archiveForFile(file)"
							type="quiet"
							size="sm"
							@click="openInTechReview(file)"
						>
							Open in tech review
						</Button>
						<TeleportOverflowMenu
							type="quiet"
							size="sm"
							label="More options"
							:options="fileActions(file)"
						>
							<template #open-slicer="{ option }">
								<SpinnerIcon
									v-if="loadingSlicerButton === file.url"
									class="animate-spin motion-reduce:animate-none"
									aria-hidden="true"
								/>
								<CoffeeIcon v-else aria-hidden="true" />
								{{ option.label }}
							</template>
							<MoreVerticalIcon />
						</TeleportOverflowMenu>
					</div>
				</div>
			</div>
			<Accordion
				ref="detailsAccordion"
				button-class="w-fit cursor-pointer border-0 bg-transparent py-2 text-left text-sm font-medium hover:[&>div]:brightness-125 [&>div>svg]:ml-0 [&>div>svg]:size-4 [&>div>svg]:text-secondary"
				:open-by-default="expanded"
				overflow-visible
				@on-open="!expanded && emit('toggle')"
				@on-close="expanded && emit('toggle')"
			>
				<template #title>
					<span class="text-primary"> Details </span>
				</template>
				<div
					:id="`review-version-${version.id}`"
					class="mb-3 grid min-w-0 grid-cols-1 items-start gap-5 text-sm @[40rem]/review-version:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] @[48rem]/review-version:gap-8"
				>
					<section class="min-w-0">
						<dl
							class="m-0 mt-1 grid min-w-0 grid-cols-[minmax(0,max-content)_minmax(0,1fr)] items-baseline gap-x-9 gap-y-2.5"
						>
							<dt class="font-medium text-secondary">Version Number</dt>
							<dd class="m-0 min-w-0 break-all">
								{{ version.version_number }}
							</dd>
							<dt class="font-medium text-secondary">Version Subtitle</dt>
							<dd class="m-0 min-w-0 break-words">{{ version.name }}</dd>
							<dt class="font-medium text-secondary">Version ID</dt>
							<dd class="m-0 min-w-0"><CopyCode :text="version.id" /></dd>
							<dt class="self-center font-medium text-secondary">Published by</dt>
							<dd class="m-0 min-w-0 self-center break-words">
								<NuxtLink
									:to="`/user/${version.author_id}`"
									target="_blank"
									class="flex min-w-0 items-center gap-1 hover:underline"
								>
									<Avatar
										:src="author?.avatar_url"
										alt=""
										size="1.25rem"
										class="-my-1 shrink-0"
										circle
										no-shadow
									/>
									<span v-tooltip="author?.username ?? version.author_id" class="min-w-0 truncate">
										{{ author?.username ?? version.author_id }}
									</span>
								</NuxtLink>
							</dd>
						</dl>
					</section>
					<section class="min-w-0">
						<div ref="dependenciesSection" class="min-w-0">
							<h3 class="sticky top-0 z-10 m-0 bg-surface-2 py-2 text-sm font-medium text-primary">
								<button
									v-if="version.dependencies.length > 0"
									type="button"
									class="flex w-full cursor-pointer items-center gap-1 border-0 bg-transparent p-0 text-left text-sm font-medium text-primary hover:brightness-125"
									:aria-expanded="dependenciesOpen"
									:aria-controls="`review-version-dependencies-${version.id}`"
									@click="dependenciesOpen = !dependenciesOpen"
								>
									Dependencies ({{ formatNumber(version.dependencies.length) }})
									<DropdownIcon
										class="size-4 shrink-0 transition-transform duration-150 motion-reduce:transition-none"
										:class="{ 'rotate-180': dependenciesOpen }"
										aria-hidden="true"
									/>
								</button>
								<span v-else> Dependencies ({{ formatNumber(version.dependencies.length) }}) </span>
							</h3>
							<div
								:id="`review-version-dependencies-${version.id}`"
								class="grid transition-[grid-template-rows] duration-150 ease-out motion-reduce:transition-none"
								:class="
									!version.dependencies.length || dependenciesOpen
										? 'grid-rows-[1fr]'
										: 'grid-rows-[0fr]'
								"
								:inert="version.dependencies.length > 0 && !dependenciesOpen"
							>
								<div class="-mx-1 min-h-0 overflow-hidden px-1">
									<Input
										v-if="version.dependencies.length > 8"
										v-model="dependencySearch"
										:icon="SearchIcon"
										placeholder="Search dependencies…"
										aria-label="Search dependencies…"
										wrapper-class="mb-2 mt-1 w-full"
										clearable
									/>
									<div class="mb-2.5 max-h-[360px] overflow-y-auto">
										<p v-if="!version.dependencies.length" class="m-0 text-secondary">
											No dependencies
										</p>
										<p
											v-else-if="!expanded || dependenciesQuery.isPending.value"
											role="status"
											class="m-0"
										>
											Loading...
										</p>
										<div v-else-if="dependenciesQuery.isError.value" role="alert">
											<p class="m-0">Could not load project data</p>
											<Button @click="dependenciesQuery.refetch()">Retry</Button>
										</div>
										<div v-else class="flex flex-col gap-1.5">
											<p v-if="!filteredDependencies.length" class="m-0 text-secondary">
												No matching dependencies
											</p>
											<div
												v-for="(context, index) in filteredDependencies"
												:key="index"
												class="min-w-0 rounded-lg bg-surface-1 px-3 py-2"
											>
												<div class="flex min-w-0 flex-wrap items-center gap-3">
													<Tooltip class="flex shrink-0">
														<template #popper>
															<ProjectStatusBadge
																:status="context.project?.status ?? 'unknown'"
																:style="{
																	color: `var(--color-${getProjectStatusColor(context.project?.status ?? 'Unknown')})`,
																}"
															/>
														</template>
														<component
															:is="getProjectStatusIcon(context.project?.status ?? 'Unknown')"
															class="size-4 shrink-0"
															:style="{
																color: `var(--color-${getProjectStatusColor(context.project?.status ?? 'Unknown')})`,
															}"
															aria-hidden="true"
														/>
													</Tooltip>
													<AutoLink
														:to="dependencyHref(context)"
														class="flex min-w-0 flex-1 items-center gap-3 text-contrast hover:underline"
													>
														<Avatar
															:src="
																context.project?.icon_url ??
																context.dependency.attribution?.flame_project?.icon_url
															"
															alt=""
															size="1.5rem"
															no-shadow
														/>
														<span class="break-words">{{
															context.project?.title ??
															context.dependency.file_name ??
															context.dependency.project_id ??
															context.dependency.version_id
														}}</span>
													</AutoLink>
													<span
														v-if="context.version"
														class="break-all font-mono text-sm text-secondary"
														>{{ context.version.version_number }}</span
													>
													<TagItem class="text-xs">{{
														versionLabels[context.dependency.dependency_type]
													}}</TagItem>
												</div>
											</div>
										</div>
									</div>
								</div>
							</div>
						</div>
						<Accordion
							v-if="detailQuery.data.value?.changelog"
							ref="changelogAccordion"
							:open-by-default="
								settings.get(moderationSettings.General.ExpandVersionChangelogByDefault)
							"
							button-class="sticky top-0 z-10 w-full cursor-pointer border-0 bg-surface-2 py-2 text-left text-sm font-medium hover:[&>div]:brightness-125 [&>div>svg]:ml-0 [&>div>svg]:size-4"
						>
							<template #title>
								<span class="text-primary">Changelog</span>
							</template>
							<div class="mb-1 max-h-[360px] overflow-y-auto">
								<ProjectPageDescription :description="detailQuery.data.value.changelog" />
							</div>
						</Accordion>
						<div v-else class="mb-1">
							<h3 class="m-0 py-2 text-sm font-medium text-primary">Changelog</h3>
							<p v-if="detailQuery.isPending.value" role="status" class="m-0">Loading...</p>
							<div v-else-if="detailQuery.isError.value" role="alert">
								<p class="m-0">Could not load project data</p>
								<Button @click="detailQuery.refetch()">Retry</Button>
							</div>
							<p v-else class="m-0 text-secondary">No changelog</p>
						</div>
					</section>
				</div>
			</Accordion>
		</div>
	</article>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ClipboardCopyIcon,
	CoffeeIcon,
	DownloadIcon,
	DropdownIcon,
	ExternalIcon,
	MoreVerticalIcon,
	ScanEyeIcon,
	SearchIcon,
	SpinnerIcon,
} from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import {
	Accordion,
	AutoLink,
	Avatar,
	BulletDivider,
	Button,
	ButtonLink,
	type ButtonMenuOption,
	CopyCode,
	type DependencyContext,
	getProjectStatusColor,
	getProjectStatusIcon,
	injectModrinthClient,
	injectTags,
	Input,
	ProjectPageDescription,
	ProjectStatusBadge,
	TagItem,
	TagTagItem,
	TeleportOverflowMenu,
	Tooltip,
	VersionChannelIndicator,
} from '@modrinth/ui'
import EnvironmentTags from '@modrinth/ui/src/components/project/EnvironmentTags.vue'
import { formatVersionsForDisplay } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import EditVersionMenu from '~/components/ui/create-project-version/EditVersionMenu.vue'
import { useModerationSettings } from '~/composables/moderation'
import { projectQueryOptions } from '~/composables/queries/project'
import { versionQueryOptions } from '~/composables/queries/version'
import { injectProjectReviewPageContext } from '~/providers/project-review'
import { injectReviewSlicer } from '~/providers/project-review/review-slicer'
import type { EditVersionStage } from '~/providers/version/manage-version-modal'

import {
	createDateFormatter,
	createRelativeTimeFormatter,
	formatBytes,
	formatCompactNumber,
	formatNumber,
} from '../format'
import { injectProjectReviewContext } from '../layout/context'
import { useReviewInteraction } from '../shortcuts'

const versionLabels = {
	listed: 'Listed',
	archived: 'Archived',
	draft: 'Draft',
	unlisted: 'Unlisted',
	scheduled: 'Scheduled',
	unknown: 'Unknown',
	required: 'Required',
	optional: 'Optional',
	incompatible: 'Incompatible',
	embedded: 'Embedded',
}
const versionChannels = { release: 'Release', beta: 'Beta', alpha: 'Alpha' }
const fileTypes = {
	primary: 'Primary',
	unknown: 'Other',
	'required-resource-pack': 'Required resource pack',
	'optional-resource-pack': 'Optional resource pack',
	'sources-jar': 'Sources jar',
	'dev-jar': 'Dev jar',
	'javadoc-jar': 'Javadocs jar',
	signature: 'Signature file',
}
const props = defineProps<{
	version: Labrinth.Versions.v3.Version
	expanded: boolean
	editable: boolean
}>()
const emit = defineEmits<{
	toggle: []
	edit: [stage: EditVersionStage]
	'scan-ai': [url: string]
}>()

const formatDateTime = createDateFormatter({
	dateStyle: 'long',
	timeStyle: 'short',
})
const relativeTime = createRelativeTimeFormatter({ style: 'narrow' })
const client = injectModrinthClient()
const tags = injectTags(null)
const { project, members, reports, selectedArchiveId } = injectProjectReviewPageContext()
const { openTab } = injectProjectReviewContext()
const slicer = injectReviewSlicer()
const { loadingFiles: slicerLoading } = slicer
const slicerRequest = ref<{ id: number; button: string }>()
const loadingSlicerButton = computed(() => {
	const request = slicerRequest.value
	return slicerLoading.value && request?.id === slicer.openRequests.value
		? request.button
		: undefined
})
const settings = useModerationSettings()
const dependenciesOpen = ref(
	settings.value.get(moderationSettings.General.ExpandVersionDependenciesByDefault),
)
const dependencySearch = ref('')
const card = ref<HTMLElement>()
const dependenciesSection = ref<HTMLElement>()
const detailsAccordion = ref<InstanceType<typeof Accordion>>()
const changelogAccordion = ref<InstanceType<typeof Accordion>>()
function toggleAccordion(accordion: InstanceType<typeof Accordion> | undefined) {
	if (!accordion) return
	if (accordion.isOpen) accordion.close()
	else accordion.open()
}
useReviewInteraction({
	element: () => card.value,
	editable: () => props.editable,
	edit: () => emit('edit', 'metadata'),
	collapse: () => toggleAccordion(detailsAccordion.value),
})
useReviewInteraction({
	element: () =>
		props.expanded && props.version.dependencies.length > 0 ? dependenciesSection.value : null,
	collapse: () => {
		dependenciesOpen.value = !dependenciesOpen.value
	},
})
useReviewInteraction({
	element: () => (props.expanded ? changelogAccordion.value?.$el : null),
	editable: () => props.editable,
	edit: () => emit('edit', 'add-details'),
	collapse: () => toggleAccordion(changelogAccordion.value),
})
const withheld = computed(() => !!props.version.files_missing_attribution?.length)
const usesMrpackLoaders = computed(() => props.version.loaders.includes('mrpack'))
const mrpackLoaderSuffix = computed(() =>
	usesMrpackLoaders.value && settings.value.get(moderationSettings.General.ShowModpackLoaderSuffix)
		? '(MPK)'
		: undefined,
)
const platforms = computed(() =>
	usesMrpackLoaders.value ? (props.version.mrpack_loaders ?? []) : props.version.loaders,
)
const gameVersions = computed(() =>
	tags?.gameVersions.value?.length
		? formatVersionsForDisplay(props.version.game_versions, tags.gameVersions.value)
		: props.version.game_versions,
)
const projectHref = computed(
	() =>
		`/${project.value?.project_types[0] ?? 'project'}/${project.value?.slug ?? props.version.project_id}`,
)
const versionHref = computed(() => `${projectHref.value}/version/${props.version.id}`)
const detailQuery = useQuery(
	computed(() => ({
		...versionQueryOptions.v3(props.version.id, client),
		enabled: props.expanded,
	})),
)
const dependenciesQuery = useQuery(
	computed(() => ({
		...projectQueryOptions.dependencies(props.version.project_id, client),
		enabled: props.expanded && props.version.dependencies.length > 0,
	})),
)
const memberAuthor = computed(
	() => members.value.find((member) => member.user.id === props.version.author_id)?.user,
)
const authorQuery = useQuery({
	queryKey: computed(() => ['user', props.version.author_id]),
	queryFn: () => client.labrinth.users_v3.get(props.version.author_id),
	enabled: computed(() => props.expanded && !memberAuthor.value),
})
const author = computed(() => memberAuthor.value ?? authorQuery.data.value)
const dependencyTypeOrder = {
	required: 0,
	optional: 1,
	incompatible: 2,
	embedded: 3,
}
function dependencyName(context: DependencyContext) {
	return (
		context.project?.title ??
		context.dependency.file_name ??
		context.dependency.project_id ??
		context.dependency.version_id ??
		''
	)
}
const dependencyLookup = computed(() => {
	const data = dependenciesQuery.data.value
	return {
		versions: new Map(data?.versions.map((version) => [version.id, version])),
		projects: new Map(data?.projects.map((project) => [project.id, project])),
	}
})
const dependencies = computed<DependencyContext[]>(() => {
	if (!props.expanded) return []
	const { versions, projects } = dependencyLookup.value
	return props.version.dependencies
		.map((dependency) => {
			const version = dependency.version_id ? versions.get(dependency.version_id) : undefined
			const projectId = dependency.project_id ?? version?.project_id
			return {
				dependency,
				version,
				project: projectId ? projects.get(projectId) : undefined,
			}
		})
		.sort((a, b) => {
			const typeDifference =
				dependencyTypeOrder[a.dependency.dependency_type] -
				dependencyTypeOrder[b.dependency.dependency_type]
			return typeDifference || dependencyName(a).localeCompare(dependencyName(b))
		})
})
const filteredDependencies = computed(() => {
	const search = dependencySearch.value.trim().toLocaleLowerCase()
	if (props.version.dependencies.length <= 8 || !search) return dependencies.value
	return dependencies.value.filter((context) =>
		[
			dependencyName(context),
			context.project?.slug,
			context.dependency.file_name,
			context.dependency.project_id,
			context.dependency.version_id,
			context.version?.version_number,
		].some((value) => value?.toLocaleLowerCase().includes(search)),
	)
})
type VersionFile = Labrinth.Versions.v3.Version['files'][number]

function archiveForFile(file: VersionFile) {
	return reports.value.find(
		(report) => report.version_id === props.version.id && report.file_name === file.filename,
	)
}

function openInTechReview(file: VersionFile) {
	const archive = archiveForFile(file)
	if (!archive) return
	selectedArchiveId.value = archive.id
	openTab('tech-review')
}

function openInSlicer(urls: string[], button: string) {
	slicer.open(urls)
	slicerRequest.value = { id: slicer.openRequests.value, button }
}

function openVersionInSlicer() {
	openInSlicer(
		props.version.files
			.toSorted((a, b) => Number(b.primary) - Number(a.primary))
			.map(({ url }) => url),
		'version',
	)
}

function fileActions(file: VersionFile): ButtonMenuOption[] {
	const options: ButtonMenuOption[] = [
		{
			id: 'view-c2pa-info',
			label: 'View C2PA info',
			icon: ScanEyeIcon,
			action: () => emit('scan-ai', file.url),
		},
		{
			id: 'open-slicer',
			label: 'Open in Slicer',
			icon: CoffeeIcon,
			disabled: loadingSlicerButton.value === file.url,
			action: () => openInSlicer([file.url], file.url),
			trailingAction: {
				label: 'Open in Slicer in a new tab',
				icon: ExternalIcon,
				action: (event) => {
					const element = event.currentTarget as HTMLElement
					element.ownerDocument.defaultView?.open(
						`https://slicer.run/?url=${encodeURIComponent(file.url)}`,
						'_blank',
						'noopener,noreferrer',
					)
				},
			},
		},
		{
			id: 'copy-file-id',
			label: 'Copy file ID',
			icon: ClipboardCopyIcon,
			disabled: !file.id,
			action: () => {
				if (file.id) navigator.clipboard.writeText(file.id)
			},
		},
	]
	for (const algorithm of ['sha1', 'sha512'] as const) {
		const hash = file.hashes[algorithm]
		if (!hash) continue
		options.push({
			id: `copy-${algorithm}`,
			label: `Copy ${algorithm === 'sha1' ? 'SHA-1' : 'SHA-512'}`,
			icon: ClipboardCopyIcon,
			action: () => navigator.clipboard.writeText(hash),
		})
	}
	options.push({
		id: 'download',
		type: 'link',
		label: 'Download',
		icon: DownloadIcon,
		href: file.url,
		download: file.filename,
	})
	return options
}

function dependencyHref(context: DependencyContext) {
	if (context.project) {
		const path = `/${context.project.project_type}/${context.project.slug ?? context.project.id}`
		return context.version ? `${path}/version/${context.version.id}` : path
	}
	const resolution = context.dependency.attribution?.resolution
	return resolution && 'link_to_work' in resolution ? resolution.link_to_work : undefined
}
</script>
