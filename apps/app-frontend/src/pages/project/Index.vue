<template>
	<div v-if="data">
		<Teleport to="#sidebar-teleport-target">
			<GameAwardsNomineeCard
				v-if="gameAwardsNominee"
				v-bind="gameAwardsNominee"
				:dismissed="gameAwardsDismissed"
				class="!mb-0 border-x-0 border-t-0 !rounded-none pr-6"
				@dismiss="dismissGameAwardsVotingDetails"
			/>
			<ProjectSidebarCompatibility
				v-if="!isServerProject"
				:project="data"
				:tags="{ loaders: allLoaders, gameVersions: allGameVersions }"
				:project-v3="projectV3"
				:variant="sidebarVariant"
				:class="sidebarSectionClass"
			/>
			<ProjectSidebarServerInfo
				v-if="isServerProject"
				:project-v3="projectV3"
				:tags="{ loaders: allLoaders, gameVersions: allGameVersions }"
				:required-content="serverRequiredContent"
				:recommended-version="serverRecommendedVersion"
				:supported-versions="serverSupportedVersions"
				:loaders="serverModpackLoaders"
				:ping="serverPing"
				:status-online="serverStatusOnline"
				:class="sidebarSectionClass"
			/>
			<ProjectSidebarLinks
				link-target="_blank"
				:project="data"
				:project-v3="projectV3"
				:variant="sidebarVariant"
				:hide-donation-divider="sidebarRedesign"
				:class="sidebarSectionClass"
			/>
			<ProjectSidebarTags :project="data" :variant="sidebarVariant" :class="sidebarSectionClass" />
			<ProjectCreators
				:organization="organization"
				:members="members"
				:org-link="(slug) => `https://modrinth.com/organization/${slug}`"
				:user-link="(username) => `/user/${encodeURIComponent(username)}`"
				link-target="_blank"
				:user-link-target="null"
				:variant="sidebarVariant"
				:class="sidebarSectionClass"
			/>
			<ProjectSidebarDetails
				:project="data"
				:has-versions="versions.length > 0"
				:link-target="`_blank`"
				:hide-license="isServerProject"
				:show-followers="isServerProject"
				:variant="sidebarVariant"
				:class="sidebarSectionClass"
			/>
		</Teleport>
		<div class="flex flex-col gap-4 p-6">
			<StickyBrowseHeader v-if="projectInstallTarget">
				<BrowseInstallHeader :target="projectInstallTarget">
					<template v-if="!serverInstallContent.target.value && instance" #badges>
						<InstanceHeaderBadges :instance="instance" />
					</template>
					<template v-if="!serverInstallContent.target.value && instance" #metadata>
						<InstanceMetadataItems
							:instance="instance"
							:show-instance-play-time="appSettings.showPlayTime"
						/>
					</template>
				</BrowseInstallHeader>
			</StickyBrowseHeader>
			<InstanceIndicator v-if="instance && !projectInstallTarget" :instance="instance" />
			<template v-if="data">
				<Teleport
					v-if="appSettings.featureFlags.project_background"
					to="#background-teleport-target"
				>
					<ProjectBackgroundGradient :project="data" />
				</Teleport>
				<ProjectPageHeader
					v-else
					:project="data"
					:project-v3="projectV3"
					:status-badge="data.status !== 'approved' ? projectV3?.status : undefined"
					@contextmenu.prevent.stop="handleRightClick"
					@category="(category) => router.push(`${projectSearchUrl}?f=categories:${category}`)"
				>
					<template #actions>
						<template v-if="isServerProject">
							<Button
								v-if="serverPlaying"
								type="colored"
								color="red"
								size="xl"
								native-type="button"
								@click="handleStopServer"
							>
								<StopCircleIcon />
								{{ formatMessage(commonMessages.stopButton) }}
							</Button>
							<Button
								v-else
								type="colored"
								color="brand"
								size="xl"
								native-type="button"
								:disabled="serverInstallLoading"
								@click="handleClickPlay"
							>
								<PlayIcon />
								{{
									serverInstallLoading
										? formatMessage(commonMessages.installingLabel)
										: formatMessage(commonMessages.playButton)
								}}
							</Button>
							<IconButton
								v-tooltip="formatMessage(commonMessages.addServerToInstanceButton)"
								size="xl"
								:label="formatMessage(commonMessages.addServerToInstanceButton)"
								native-type="button"
								@click="handleAddServerToInstance"
							>
								<PlusIcon />
							</IconButton>
							<TeleportOverflowMenu
								type="quiet"
								size="xl"
								:label="formatMessage(messages.moreOptions)"
								:options="serverProjectHeaderMoreActions"
							>
								<MoreVerticalIcon />
							</TeleportOverflowMenu>
						</template>
						<template v-else>
							<Transition
								mode="out-in"
								enter-active-class="transition-opacity duration-200 ease-in-out motion-reduce:transition-none"
								enter-from-class="opacity-0"
								leave-active-class="transition-opacity duration-200 ease-in-out motion-reduce:transition-none"
								leave-to-class="opacity-0"
							>
								<Button
									v-if="showSwitchVersion && !onVersionsPage"
									key="switch-version"
									size="xl"
									native-type="button"
									@click="openSwitchVersionModal"
								>
									<SwapIcon />
									{{ formatMessage(messages.switchVersion) }}
								</Button>
								<Button
									v-else-if="!showSwitchVersion"
									key="install"
									v-tooltip="
										installButtonInstalled ? formatMessage(messages.alreadyInstalled) : undefined
									"
									type="colored"
									color="brand"
									size="xl"
									native-type="button"
									:disabled="installButtonDisabled"
									@click="install(null)"
								>
									<component :is="installButtonIcon" :class="installButtonIconClass" />
									{{
										installButtonInstalled
											? formatMessage(commonMessages.installedLabel)
											: installButtonValidating
												? formatMessage(commonMessages.validatingLabel)
												: installButtonLoading
													? formatMessage(commonMessages.installingLabel)
													: serverProjectSelected
														? formatMessage(commonMessages.selectedLabel)
														: formatMessage(commonMessages.installButton)
									}}
								</Button>
							</Transition>
							<TeleportOverflowMenu
								type="quiet"
								size="xl"
								:label="formatMessage(messages.moreOptions)"
								:options="projectHeaderMoreActions"
							>
								<MoreVerticalIcon />
							</TeleportOverflowMenu>
						</template>
					</template>
				</ProjectPageHeader>
				<NavTabs
					:links="[
						{
							label: formatMessage(messages.descriptionTab),
							href: projectDescriptionHref,
						},
						{
							label: formatMessage(messages.versionsTab),
							href: versionsHref,
							subpages: ['version'],
							shown: projectV3?.minecraft_server == null,
						},
						{
							label: formatMessage(messages.galleryTab),
							href: projectGalleryHref,
							shown: data.gallery.length > 0,
						},
					]"
				/>
				<RouterView
					:route="displayedProjectRoute"
					:project="data"
					:versions="versions"
					:refresh-versions="refreshVersions"
					:members="members"
					:instance="instance"
					:install="install"
					:installed="installed"
					:installing="installing"
					:installed-version="installedVersion"
					:server-install-context="serverProjectInstallContext"
					:server-installed="serverProjectInstalled"
					:server-selected-version-id="serverSelectedVersionId"
					:loader-tags="allLoaders ?? []"
					:game-version-tags="allGameVersions ?? []"
				/>
			</template>
			<template v-else>{{ formatMessage(messages.loadError) }}</template>
		</div>
		<SelectedProjectsFloatingBar v-if="projectInstallTarget" :selection="serverInstall.selection" />
		<ContentUpdaterModal
			v-if="data && instance && showSwitchVersion"
			ref="switchVersionModal"
			:versions="versions"
			:current-game-version="instance.game_version"
			:current-loader="instance.loader"
			:current-version-id="installedVersion ?? ''"
			:is-app="true"
			:project-type="data.project_type"
			:project-icon-url="data.icon_url ?? undefined"
			:project-name="data.title"
			:action-loading="installing"
			@update="(version) => install(version.id)"
		/>
		<ContextMenu ref="options" :label="formatMessage(messages.projectActionsLabel)">
			<template #open_link="{ option }">
				<GlobeIcon /> {{ option.label }} <ExternalIcon />
			</template>
		</ContextMenu>
		<CreationFlowModal
			v-if="serverInstallContent.isServerContext.value && serverInstall.from.value !== 'onboarding'"
			ref="serverSetupModalRef"
			:type="serverInstall.from.value === 'reset-server' ? 'reset-server' : 'server-onboarding'"
			:available-loaders="['vanilla', 'fabric', 'neoforge', 'forge', 'quilt', 'paper', 'purpur']"
			:show-snapshot-toggle="true"
			:on-back="serverInstall.onFlowBack"
			:get-project-versions="serverInstallContent.getServerProjectVersions"
			:get-loader-manifest="getLoaderManifest"
			@hide="serverInstall.onFlowHide"
			@browse-modpacks="() => {}"
			@create="serverInstall.onFlowCreate"
		/>
	</div>
</template>

<script setup>
import {
	BookmarkIcon,
	CheckIcon,
	ClipboardCopyIcon,
	DownloadIcon,
	ExternalIcon,
	GlobeIcon,
	HeartIcon,
	MoreVerticalIcon,
	PlayIcon,
	PlusIcon,
	ReportIcon,
	SpinnerIcon,
	StopCircleIcon,
} from '@modrinth/assets'
import {
	BrowseInstallHeader,
	Button,
	commonMessages,
	ContentUpdaterModal,
	ContextMenu,
	CreationFlowModal,
	defineMessages,
	GameAwardsNomineeCard,
	getGameAwardsNominee,
	IconButton,
	injectNotificationManager,
	NavTabs,
	ProjectBackgroundGradient,
	ProjectPageHeader,
	ProjectSidebarCompatibility,
	ProjectSidebarDetails,
	ProjectSidebarLinks,
	ProjectSidebarServerInfo,
	ProjectSidebarTags,
	requestInstall,
	SelectedProjectsFloatingBar,
	TeleportOverflowMenu,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import dayjs from 'dayjs'
import relativeTime from 'dayjs/plugin/relativeTime'
import { computed, ref, shallowRef, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { SwapIcon } from '@/assets/icons/index.js'
import InstanceIndicator from '@/components/ui/InstanceIndicator.vue'
import { useAppEvent } from '@/composables/use-app-event'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { useServerInstallContent } from '@/features/browse/server-install-content'
import StickyBrowseHeader from '@/features/browse/StickyBrowseHeader.vue'
import InstanceHeaderBadges from '@/features/instances/InstanceHeaderBadges.vue'
import InstanceMetadataItems from '@/features/instances/InstanceMetadataItems.vue'
import ProjectCreators from '@/features/project-creators/index.vue'
import { getServerAddress } from '@/features/servers/address'
import { fetchCachedServerStatus, getFreshCachedServerStatus } from '@/features/servers/queries'
import {
	get_organization,
	get_project,
	get_project_v3,
	get_team,
	get_version,
	get_version_many,
} from '@/helpers/cache.js'
import {
	get as getInstance,
	get_projects as getInstanceProjects,
	getInstanceIconUrl,
	kill,
	list as listInstances,
} from '@/helpers/instance'
import { get_loader_versions as getLoaderManifest } from '@/helpers/metadata'
import { get_by_instance_id } from '@/helpers/process'
import { get_categories, get_game_versions, get_loaders } from '@/helpers/tags'
import { injectContentInstall } from '@/providers/content-install'
import { injectServerInstall } from '@/providers/server-install'
import { provideBreadcrumbParent, useBreadcrumb } from '@/shared/breadcrumbs'

dayjs.extend(relativeTime)

const { handleError } = injectNotificationManager()
const { install: installVersion } = injectContentInstall()
const route = useRoute()
const router = useRouter()

const displayedProjectRoute = shallowRef(router.currentRoute.value)
watch(
	() => router.currentRoute.value,
	(nextRoute) => {
		if (nextRoute.path.startsWith('/project/')) {
			displayedProjectRoute.value = nextRoute
		}
	},
	{ immediate: true },
)
const projectBreadcrumbTo = computed(() => {
	const currentRoute = displayedProjectRoute.value
	if (currentRoute.name === 'Version') {
		return {
			name: 'Versions',
			params: { id: currentRoute.params.id },
			query: currentRoute.query,
		}
	}

	return currentRoute.fullPath
})
const queryClient = useQueryClient()
const appSettings = useAppSettings()
const sidebarRedesign = computed(() => appSettings.getFeatureFlag('project_sidebar_redesign'))
const sidebarVariant = computed(() => (sidebarRedesign.value ? 'browse' : 'legacy'))
const sidebarSectionClass = computed(() =>
	sidebarRedesign.value ? 'project-sidebar-section' : 'project-sidebar-section-legacy',
)
const { formatMessage } = useVIntl()

const messages = defineMessages({
	moreOptions: { id: 'app.project.more-options', defaultMessage: 'More options' },
	projectActionsLabel: { id: 'app.project.actions.label', defaultMessage: 'Project actions' },
	descriptionTab: { id: 'app.project.tab.description', defaultMessage: 'Description' },
	versionsTab: { id: 'app.project.tab.versions', defaultMessage: 'Versions' },
	galleryTab: { id: 'app.project.tab.gallery', defaultMessage: 'Gallery' },
	loadError: {
		id: 'app.project.load-error',
		defaultMessage: 'Project data could not be loaded.',
	},
	comingSoon: { id: 'app.project.coming-soon', defaultMessage: 'Coming soon' },
	backToBrowse: {
		id: 'app.project.install-context.back-to-browse',
		defaultMessage: 'Back to discover',
	},
	backToInstance: {
		id: 'app.project.install-context.back-to-instance',
		defaultMessage: 'Back to instance',
	},
	alreadyInstalled: {
		id: 'app.project.install-button.already-installed',
		defaultMessage: 'This project is already installed',
	},
	switchVersion: {
		id: 'app.project.install-button.switch-version',
		defaultMessage: 'Switch version',
	},
})

const { installingServerProjects, playServerProject, showAddServerToInstanceModal } =
	injectServerInstall()
const installing = ref(false)
const data = shallowRef(null)

const GAME_AWARDS_VOTING_DETAILS_DISMISSED_KEY = 'game-awards-voting-details-dismissed'
const gameAwardsDismissed = ref(
	localStorage.getItem(GAME_AWARDS_VOTING_DETAILS_DISMISSED_KEY) === 'true',
)
const gameAwardsNominee = computed(() => getGameAwardsNominee(data.value))

function dismissGameAwardsVotingDetails() {
	gameAwardsDismissed.value = true
	localStorage.setItem(GAME_AWARDS_VOTING_DETAILS_DISMISSED_KEY, 'true')
}

function getProjectBreadcrumbSummary(projectId) {
	const identifier = Array.isArray(projectId) ? projectId[0] : projectId
	if (typeof identifier !== 'string' || !identifier) return undefined

	return queryClient.getQueryData(['projects', 'summary', identifier])
}

function getProjectBreadcrumbLabel(projectId) {
	const summary = getProjectBreadcrumbSummary(projectId)
	return summary?.name ?? summary?.title ?? formatMessage(commonMessages.loadingLabel)
}

const projectBreadcrumbLabel = ref(getProjectBreadcrumbLabel(route.params.id))
const projectBreadcrumb = useBreadcrumb({
	slot: 'project',
	id: () => `project:${String(displayedProjectRoute.value.params.id ?? '')}`,
	label: projectBreadcrumbLabel,
	visual: () => {
		const identifier = String(displayedProjectRoute.value.params.id ?? '')
		const loadedProject =
			data.value?.id === identifier || data.value?.slug === identifier ? data.value : undefined
		const project = loadedProject ?? getProjectBreadcrumbSummary(identifier)
		return {
			type: 'image',
			src: project?.icon_url,
			alt: projectBreadcrumbLabel.value,
			tintBy: identifier,
		}
	},
	to: projectBreadcrumbTo,
})
provideBreadcrumbParent(projectBreadcrumb)

const versions = shallowRef([])
const members = shallowRef([])
const categories = shallowRef([])
const organization = shallowRef(null)
const instance = ref(null)
const instanceProjects = ref(null)

const installed = ref(false)
const installedVersion = ref(null)
const isServerProject = ref(false)
const projectV3 = shallowRef(null)
const serverRequiredContent = shallowRef(null)
const serverRecommendedVersion = shallowRef(null)
const serverSupportedVersions = shallowRef([])
const serverModpackLoaders = shallowRef([])
const serverPing = ref(undefined)
const serverStatusOnline = ref(false)
const serverInstancePath = ref(null)
const serverPlaying = ref(false)
const serverSetupModalRef = ref(null)
const serverInstallContent = useServerInstallContent({
	setupModal: serverSetupModalRef,
	inheritBreadcrumbServer: true,
})
const { serverInstall } = serverInstallContent

await serverInstallContent.ready()

const instanceFilters = computed(() => {
	if (!instance.value) {
		return {}
	}

	const loaders = []
	if (data.value.project_type === 'mod') {
		if (instance.value.loader !== 'vanilla') {
			loaders.push(instance.value.loader)
		}
		if (instance.value.loader === 'vanilla' || data.value.loaders.includes('datapack')) {
			loaders.push('datapack')
		}
	}

	return { l: loaders, g: instance.value.game_version }
})

function buildProjectHref(path, extraQuery = {}) {
	const params = new URLSearchParams()
	for (const [key, val] of Object.entries({ ...route.query, ...extraQuery })) {
		if (Array.isArray(val)) {
			for (const v of val) params.append(key, v)
		} else if (val) {
			params.append(key, String(val))
		}
	}
	const qs = params.toString()
	return qs ? `${path}?${qs}` : path
}

function buildBrowseHref(path) {
	const params = new URLSearchParams()
	for (const [key, val] of Object.entries(route.query)) {
		if (key === 'b' || key === 'g' || key === 'l') continue
		if (Array.isArray(val)) {
			for (const v of val) params.append(key, v)
		} else if (val) {
			params.append(key, String(val))
		}
	}
	const qs = params.toString()
	return qs ? `${path}?${qs}` : path
}

const projectDescriptionHref = computed(() => buildProjectHref(`/project/${route.params.id}`))
const versionsHref = computed(() =>
	buildProjectHref(`/project/${route.params.id}/versions`, instanceFilters.value),
)
const projectGalleryHref = computed(() => buildProjectHref(`/project/${route.params.id}/gallery`))

const projectBrowseBackUrl = computed(() => {
	const browsePath = route.query.b
	if (typeof browsePath === 'string' && browsePath.startsWith('/browse/')) return browsePath
	if (serverInstallContent.isServerContext.value) return serverInstall.back.value.to
	const instanceId = route.query.i
	if (typeof instanceId === 'string' && instanceId) {
		return `/instance/${encodeURIComponent(instanceId)}`
	}
	const type = data.value?.project_type ? `${data.value.project_type}` : 'mod'
	return buildBrowseHref(`/browse/${type}`)
})
const projectBackLabel = computed(() => {
	if (typeof route.query.b === 'string') return formatMessage(messages.backToBrowse)
	if (serverInstallContent.isServerContext.value) return serverInstall.back.value.label
	return typeof route.query.i === 'string'
		? formatMessage(messages.backToInstance)
		: formatMessage(messages.backToBrowse)
})

const projectInstallTarget = computed(() => {
	const back = { to: projectBrowseBackUrl.value, label: projectBackLabel.value }
	const serverTarget = serverInstallContent.target.value
	if (serverTarget) return { ...serverTarget, back }

	if (instance.value) {
		return {
			name: instance.value.name,
			loader: instance.value.loader,
			gameVersion: instance.value.game_version,
			iconSrc: getInstanceIconUrl(instance.value.icon_path),
			tintBy: instance.value.id,
			heading: formatMessage(commonMessages.installingContentLabel),
			back,
		}
	}

	return null
})

const serverProjectInstallContext = computed(
	() =>
		!!serverInstallContent.serverData.value &&
		['modpack', 'mod', 'plugin', 'datapack', 'resourcepack', 'shader'].includes(
			data.value?.project_type,
		),
)
const serverProjectSelected = computed(
	() =>
		!serverInstall.isSetup.value &&
		!!data.value &&
		serverInstall.projectIds.value.has(data.value.id),
)
const serverProjectInstalled = computed(
	() =>
		!serverInstall.isSetup.value &&
		!!data.value &&
		(serverInstallContent.installedProjectIds.value.has(data.value.id) ||
			serverInstallContent.serverData.value?.upstream?.project_id === data.value.id),
)
const serverSelectedVersionId = computed(() =>
	serverProjectInstallContext.value && serverProjectSelected.value
		? (serverInstall.plans.value.get(data.value.id)?.versionId ?? null)
		: null,
)
const installButtonLoading = computed(
	() =>
		installing.value ||
		serverInstall.flushing.value ||
		(!!data.value && serverInstall.installingProjectIds.value.has(data.value.id)),
)
const installButtonValidating = computed(
	() =>
		serverProjectInstallContext.value &&
		installing.value &&
		data.value?.project_type !== 'modpack' &&
		!serverInstall.flushing.value,
)
const installButtonInstalled = computed(() =>
	serverProjectInstallContext.value ? serverProjectInstalled.value : installed.value,
)
const installButtonDisabled = computed(
	() => installButtonInstalled.value || installButtonLoading.value,
)
const serverInstallLoading = computed(
	() => !!data.value && installingServerProjects.value.includes(data.value.id),
)
const installButtonIcon = computed(() => {
	if (installButtonLoading.value && !installButtonInstalled.value) return SpinnerIcon
	if (!installButtonInstalled.value && !serverProjectSelected.value) return DownloadIcon
	return CheckIcon
})
const installButtonIconClass = computed(() =>
	installButtonLoading.value && !installButtonInstalled.value ? 'animate-spin' : undefined,
)
const serverProjectHeaderMoreActions = computed(() => [
	{
		id: 'open-in-browser',
		label: formatMessage(commonMessages.openInModrinthButton),
		icon: ExternalIcon,
		action: openProjectInBrowser,
	},
	{
		type: 'divider',
	},
	{
		id: 'report',
		label: formatMessage(commonMessages.reportButton),
		icon: ReportIcon,
		tone: 'red',
		action: reportProject,
	},
])
const projectHeaderMoreActions = computed(() => [
	{
		id: 'follow',
		label: formatMessage(commonMessages.followButton),
		icon: HeartIcon,
		disabled: true,
		tooltip: formatMessage(messages.comingSoon),
		action: () => {},
	},
	{
		id: 'save',
		label: formatMessage(commonMessages.saveButton),
		icon: BookmarkIcon,
		disabled: true,
		tooltip: formatMessage(messages.comingSoon),
		action: () => {},
	},
	{
		id: 'open-in-browser',
		label: formatMessage(commonMessages.openInModrinthButton),
		icon: ExternalIcon,
		action: openProjectInBrowser,
	},
	{
		type: 'divider',
	},
	{
		id: 'report',
		label: formatMessage(commonMessages.reportButton),
		icon: ReportIcon,
		tone: 'red',
		action: reportProject,
	},
])
const projectSearchUrl = computed(
	() => `/browse/${isServerProject.value ? 'server' : data.value?.project_type}`,
)

const showSwitchVersion = computed(() => !!instance.value && installed.value)
const onVersionsPage = computed(() =>
	['Versions', 'Version'].includes(displayedProjectRoute.value.name),
)

const switchVersionModal = ref(null)

function openSwitchVersionModal() {
	switchVersionModal.value?.show(installedVersion.value ?? undefined, { switchMode: true })
}

const [allLoaders, allGameVersions] = await Promise.all([
	get_loaders().catch(handleError).then(ref),
	get_game_versions().catch(handleError).then(ref),
])

async function handleClickPlay() {
	if (!isServerProject.value) return
	await playServerProject(data.value.id).catch(handleError)
	await updateServerPlayState()
}

async function updateServerPlayState() {
	if (!isServerProject.value || !data.value) return
	const packs = await listInstances()
	const inst = packs.find((p) => p.link?.project_id === data.value.id)
	if (inst) {
		serverInstancePath.value = inst.id
		const processes = await get_by_instance_id(inst.id).catch(() => [])
		serverPlaying.value = Array.isArray(processes) && processes.length > 0
	} else {
		serverInstancePath.value = null
		serverPlaying.value = false
	}
}

async function handleStopServer() {
	if (!serverInstancePath.value) return
	await kill(serverInstancePath.value).catch(() => {})
	serverPlaying.value = false
}

function handleAddServerToInstance() {
	const address = getServerAddress(projectV3.value?.minecraft_java_server)
	if (!address || !data.value) return
	showAddServerToInstanceModal(data.value.title, address)
}

function openProjectInBrowser() {
	if (!data.value) return
	const type = isServerProject.value ? 'project' : data.value.project_type
	void openUrl(`https://modrinth.com/${type}/${data.value.slug}`)
}

function reportProject() {
	if (!data.value) return
	void openUrl(`https://modrinth.com/report?item=project&itemID=${data.value.id}`)
}

async function fetchProjectData() {
	const requestedId = String(route.params.id ?? '')
	projectBreadcrumbLabel.value = getProjectBreadcrumbLabel(requestedId)
	const [project, projectV3Result] = await Promise.all([
		get_project(requestedId, 'must_revalidate').catch(handleError),
		get_project_v3(requestedId, 'must_revalidate').catch(handleError),
	])
	if (String(route.params.id ?? '') !== requestedId) {
		return
	}

	projectV3.value = projectV3Result

	if (!project) {
		handleError('Error loading project')
		return
	}

	data.value = project
	projectBreadcrumbLabel.value = project.title
	;[versions.value, members.value, categories.value, instance.value, instanceProjects.value] =
		await Promise.all([
			get_version_many(project.versions, 'must_revalidate').catch(handleError),
			get_team(project.team).catch(handleError),
			get_categories().catch(handleError),
			route.query.i ? getInstance(route.query.i).catch(handleError) : Promise.resolve(),
			route.query.i ? getInstanceProjects(route.query.i).catch(handleError) : Promise.resolve(),
		])
	if (String(route.params.id ?? '') !== requestedId) {
		return
	}

	for (const member of members.value ?? []) {
		for (const identifier of [member.user.id, member.user.username]) {
			if (identifier) {
				queryClient.setQueryData(['users', 'summary', identifier], member.user)
			}
		}
	}

	versions.value = versions.value.sort((a, b) => dayjs(b.date_published) - dayjs(a.date_published))

	const installedFile = instanceProjects.value
		? Object.values(instanceProjects.value).find(
				(x) => x.metadata && x.metadata.project_id === data.value.id,
			)
		: undefined
	installed.value = !!installedFile
	installedVersion.value = installedFile?.metadata.version_id ?? null

	if (project.organization) {
		organization.value = await get_organization(project.organization).catch(handleError)
	} else {
		organization.value = null
	}
	if (String(route.params.id ?? '') !== requestedId) {
		return
	}

	isServerProject.value = projectV3.value?.minecraft_server != null
	serverStatusOnline.value = !!projectV3.value?.minecraft_java_server?.ping?.data

	fetchDeferredServerData(project)
}

function fetchDeferredServerData(project) {
	const serverAddress = projectV3.value?.minecraft_java_server?.address
	if (serverAddress) {
		const cachedStatus = getFreshCachedServerStatus(queryClient, serverAddress)
		if (cachedStatus) {
			serverPing.value = cachedStatus.ping
			serverStatusOnline.value = true
		} else {
			serverPing.value = undefined
		}

		fetchCachedServerStatus(queryClient, serverAddress)
			.then((status) => {
				if (projectV3.value?.minecraft_java_server?.address !== serverAddress) return
				serverPing.value = status.ping
				serverStatusOnline.value = true
			})
			.catch((error) => {
				console.error(`Failed to ping server ${serverAddress}:`, error)
			})
	}

	const content = projectV3.value?.minecraft_java_server?.content
	if (content?.kind === 'modpack' && content.version_id) {
		get_version(content.version_id, 'bypass')
			.catch(handleError)
			.then(async (modpackVersion) => {
				if (!modpackVersion) return
				serverRecommendedVersion.value = modpackVersion.game_versions?.[0] ?? null
				serverModpackLoaders.value = modpackVersion.mrpack_loaders ?? []
				if (modpackVersion.project_id) {
					const modpackProject = await get_project_v3(
						modpackVersion.project_id,
						'must_revalidate',
					).catch(handleError)
					if (modpackProject) {
						const primaryFile =
							modpackVersion.files?.find((f) => f.primary) ?? modpackVersion.files?.[0]

						serverRequiredContent.value = {
							name: modpackProject.name,
							versionNumber: modpackVersion.version_number ?? '',
							icon: modpackProject.icon_url,
							onclickName:
								modpackProject.id !== project.id
									? () => router.push(`/project/${modpackProject.id}`)
									: undefined,
							onclickVersion:
								modpackProject.id !== project.id
									? () => router.push(`/project/${modpackProject.id}/version/${modpackVersion.id}`)
									: undefined,
							onclickDownload: primaryFile?.url ? () => openUrl(primaryFile.url) : undefined,
							showCustomModpackTooltip: modpackProject.id === project.id,
						}
					}
				}
			})
	} else if (content?.kind === 'vanilla') {
		serverRecommendedVersion.value = content.recommended_game_version ?? null
		const supported = content.supported_game_versions ?? []
		serverSupportedVersions.value = supported.filter((v) => !!v)
	}

	updateServerPlayState()
}

await fetchProjectData()

useAppEvent('process', (e) => {
	if (
		e.event === 'finished' &&
		serverInstancePath.value &&
		e.instance_id === serverInstancePath.value
	) {
		serverPlaying.value = false
	}
})

watch(
	() => route.params.id,
	async () => {
		if (route.params.id && route.path.startsWith('/project')) {
			await fetchProjectData()
		}
	},
)

async function refreshVersions() {
	const requestedId = data.value?.id
	if (!requestedId) return
	const project = await get_project(requestedId, 'bypass').catch(handleError)
	if (!project || data.value?.id !== requestedId) return
	const freshVersions = await get_version_many(project.versions, 'bypass').catch(handleError)
	if (!freshVersions || data.value?.id !== requestedId) return
	data.value = project
	versions.value = freshVersions.sort((a, b) => dayjs(b.date_published) - dayjs(a.date_published))
}

async function install(version) {
	if (serverProjectInstallContext.value && data.value) {
		if (serverProjectSelected.value) {
			serverInstall.remove(data.value.id)
			return
		}
		if (installButtonDisabled.value) return

		installing.value = true
		try {
			const contentType = data.value.project_type
			await requestInstall({
				project: {
					...data.value,
					project_id: data.value.id,
					icon_url: data.value.icon_url,
				},
				contentType,
				mode: contentType === 'modpack' || serverInstall.isSetup.value ? 'immediate' : 'queue',
				selectedFilters: [],
				providedFilters: [],
				overriddenProvidedFilterTypes: [],
				targetPreferences: serverInstall.targetPreferences(contentType),
				updateChannel: version ? undefined : await serverInstall.getUpdateChannel(),
				getProjectVersions: async () =>
					version ? versions.value.filter((candidate) => candidate.id === version) : versions.value,
				queue: serverInstall.queue,
				install: serverInstall.openInstallFlow,
			})
		} catch (err) {
			handleError(err)
		} finally {
			installing.value = false
		}
		return
	}

	installing.value = true
	await installVersion(
		data.value.id,
		version,
		instance.value ? instance.value.id : null,
		'ProjectPage',
		(version, installedProjectIds) => {
			installing.value = false

			const installedIds = installedProjectIds ?? [data.value.id]
			if (instance.value && version && installedIds.includes(data.value.id)) {
				installed.value = true
				installedVersion.value = version
			}
		},
		(profile) => {
			router.push(`/instance/${profile}`)
		},
	).catch(handleError)
}

const options = ref(null)
const handleRightClick = (event) => {
	const project = data.value
	options.value.open(event, [
		{
			id: 'install',
			label: formatMessage(commonMessages.installButton),
			icon: DownloadIcon,
			action: () => install(null),
		},
		{ type: 'divider' },
		{
			id: 'open_link',
			label: formatMessage(commonMessages.openInModrinthButton),
			icon: GlobeIcon,
			action: () => openProjectLink(project),
		},
		{
			id: 'copy_link',
			label: formatMessage(commonMessages.copyLinkButton),
			icon: ClipboardCopyIcon,
			action: () => copyProjectLink(project),
		},
	])
}
const getProjectLink = (project) => `https://modrinth.com/${project.project_type}/${project.slug}`
const openProjectLink = (project) => openUrl(getProjectLink(project))
const copyProjectLink = (project) => navigator.clipboard.writeText(getProjectLink(project))
</script>

<style scoped>
.root-container {
	display: flex;
	flex-direction: row;
	min-height: 100%;
}

.project-sidebar {
	position: fixed;
	width: calc(300px + 1.5rem);
	min-height: calc(100vh - 3.25rem);
	height: fit-content;
	max-height: calc(100vh - 3.25rem);
	padding: 1rem 0.5rem 1rem 1rem;
	overflow-y: auto;
	-ms-overflow-style: none;
	scrollbar-width: none;

	&::-webkit-scrollbar {
		width: 0;
		background: transparent;
	}
}

.sidebar-card {
	display: flex;
	flex-direction: column;
	gap: 1rem;
}

.content-container {
	display: flex;
	flex-direction: column;
	width: 100%;
	padding: 1rem;
	margin-left: calc(300px + 1rem);
}

.button-group {
	display: flex;
	flex-wrap: wrap;
	flex-direction: row;
	gap: 0.5rem;
}

.stats {
	display: flex;
	flex-direction: column;
	flex-wrap: wrap;
	gap: var(--gap-md);

	.stat {
		display: flex;
		flex-direction: row;
		align-items: center;
		width: fit-content;
		gap: var(--gap-xs);
		--stat-strong-size: 1.25rem;

		strong {
			font-size: var(--stat-strong-size);
		}

		p {
			margin: 0;
		}

		svg {
			min-height: var(--stat-strong-size);
			min-width: var(--stat-strong-size);
		}
	}

	.date {
		margin-top: auto;
	}
}

.tabs {
	display: flex;
	flex-direction: row;
	gap: 1rem;
	margin-bottom: var(--gap-md);
	justify-content: space-between;

	.tab {
		display: flex;
		flex-direction: row;
		align-items: center;
		border-radius: var(--border-radius);
		cursor: pointer;
		transition: background-color 0.2s ease-in-out;

		&:hover {
			background-color: var(--color-raised-bg);
		}

		&.router-view-active {
			background-color: var(--color-raised-bg);
		}
	}
}

.links {
	a {
		display: inline-flex;
		align-items: center;
		border-radius: 1rem;
		color: var(--color-text);

		svg,
		img {
			height: 1rem;
			width: 1rem;
		}

		span {
			margin-left: 0.25rem;
			text-decoration: underline;
			line-height: 2rem;
		}

		&:focus-visible,
		&:hover {
			svg,
			img,
			span {
				color: var(--color-base);
			}
		}

		&:active {
			svg,
			img,
			span {
				color: var(--color-text-dark);
			}
		}

		&:not(:last-child)::after {
			content: '•';
			margin: 0 0.25rem;
		}
	}
}

.install-loading {
	scale: 0.2;
	height: 1rem;
	width: 1rem;
	margin-right: -1rem;

	& :deep(svg) {
		color: var(--color-contrast);
	}
}

.project-sidebar-section {
	@apply mx-4 py-4;
}

.project-sidebar-section + .project-sidebar-section {
	@apply border-0 border-t border-surface-5;
}

.project-sidebar-section-legacy {
	@apply p-4 flex flex-col gap-2 border-0 border-b border-[--brand-gradient-border];
}
</style>
