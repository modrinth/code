<template>
	<div
		v-if="filteredNotices.length > 0"
		class="relative mx-auto mb-4 flex w-full min-w-0 flex-col gap-3 px-6"
		:class="{
			'max-w-[1280px]': constrainWidth,
		}"
	>
		<ServerNotice
			v-for="notice in filteredNotices"
			:key="`notice-${notice.id}`"
			:level="notice.level"
			:message="notice.message"
			:dismissable="notice.dismissable"
			:title="notice.title"
			class="w-full"
			@dismiss="() => dismissNotice(notice.id)"
		/>
	</div>
	<div
		v-if="serverData && serverData.node === null && serverData.status !== 'suspended'"
		class="flex min-h-[calc(100vh-4rem)] items-center justify-center text-contrast"
	>
		<ErrorInformationCard
			title="We're getting your server ready"
			description="Your server's hardware is being prepared and will be available shortly!"
			:icon="TransferIcon"
			icon-color="blue"
			:action="generalErrorAction"
		/>
	</div>
	<div
		v-else-if="serverData?.status === 'suspended' && serverData.suspension_reason === 'upgrading'"
		class="flex min-h-[calc(100vh-4rem)] items-center justify-center text-contrast"
	>
		<ErrorInformationCard
			title="Server upgrading"
			description="Your server's hardware is currently being upgraded and will be back online shortly!"
			:icon="TransferIcon"
			icon-color="blue"
			:action="generalErrorAction"
		/>
	</div>
	<div
		v-else-if="serverData?.status === 'suspended'"
		class="flex min-h-[calc(100vh-4rem)] items-center justify-center text-contrast"
	>
		<ErrorInformationCard
			title="Server suspended"
			:description="suspendedDescription"
			:icon="LockIcon"
			icon-color="orange"
			:action="suspendedAction"
		>
			<template v-if="showSupportFeatures" #actions>
				<Button size="xl" class="flex-1" @click="liftSuspensionModal?.show()">
					<LockOpenIcon class="size-4" />
					{{ formatMessage(suspensionMessages.liftSuspension) }}
				</Button>
			</template>
		</ErrorInformationCard>
		<LiftSuspensionModal
			v-if="showSupportFeatures"
			ref="liftSuspensionModal"
			:server-id="serverId"
			:server-name="serverData.name"
		/>
	</div>
	<div
		v-else-if="serverError?.statusCode === 403 || serverError?.statusCode === 404"
		class="flex min-h-[calc(100vh-4rem)] items-center justify-center text-contrast"
	>
		<ErrorInformationCard
			title="An error occured."
			description="Please contact Modrinth Support."
			:icon="TransferIcon"
			icon-color="orange"
			:error-details="generalErrorDetails"
			:action="generalErrorAction"
		/>
	</div>
	<div
		v-else-if="serverError || !nodeAccessible"
		class="flex min-h-[calc(100vh-4rem)] items-center justify-center text-contrast"
	>
		<ErrorInformationCard
			title="Server Node Unavailable"
			:icon="TriangleAlertIcon"
			icon-color="red"
			:action="nodeUnavailableAction"
			:error-details="nodeUnavailableDetails"
		>
			<template #description>
				<div class="text-md space-y-4">
					<p class="leading-[170%] text-secondary">
						Your server's node, where your Modrinth Server is physically hosted, is not accessible
						at the moment. We are working to resolve the issue as quickly as possible.
					</p>
					<p class="leading-[170%] text-secondary">
						Your data is safe and will not be lost, and your server will be back online as soon as
						the issue is resolved.
					</p>
					<p class="leading-[170%] text-secondary">
						If reloading does not work initially, please contact Modrinth Support via the chat
						bubble in the bottom right corner and we'll be happy to help.
					</p>
				</div>
			</template>
		</ErrorInformationCard>
	</div>
	<!-- SERVER START -->
	<div
		v-else-if="serverData"
		data-pyro-server-manager-root
		class="relative mx-auto box-border flex w-full min-w-0 flex-col gap-4 px-6 transition-all duration-300"
		:style="{
			'--server-bg-image': serverImage
				? `url(${serverImage})`
				: `linear-gradient(180deg, rgba(153,153,153,1) 0%, rgba(87,87,87,1) 100%)`,
		}"
		:class="[
			'server-panel-' + revealState,
			fillLayout
				? 'flex-1 pb-6'
				: constrainWidth
					? 'min-h-[100svh] max-w-[1280px] pb-16'
					: 'min-h-[calc(100svh-100px)] pb-6',
		]"
	>
		<template v-if="revealState !== 'pending' || isOnboarding || globalInviteForServer">
			<div
				v-if="!isOnboarding"
				class="w-full flex flex-col gap-4"
				:class="['server-stagger-item', fillLayout ? 'shrink-0' : '', { 'mt-4': isNuxt }]"
				:style="{ '--si': 0 }"
			>
				<PageHeader :title="serverData?.name || 'Server'" row-class="md:items-center">
					<template #leading>
						<PageHeaderBackButton
							:label="formatMessage(commonMessages.backButton)"
							:hidden="!browseTransition.active"
							inert
							aria-hidden="true"
						/>
						<ServerIcon
							:image="serverHeaderImage"
							:config="serverData.is_medal ? null : serverIconConfig"
							:class="isNuxt ? 'size-20 !rounded-2xl' : 'size-16 !rounded-xl'"
						/>
					</template>

					<template v-if="serverData.locked_since" #badges>
						<PageHeaderBadgeItem
							:icon="LockIcon"
							:tooltip="
								formatMessage(lockMessages.lockedBadgeTooltip, {
									date: formatDateTime(serverData.locked_since),
								})
							"
							class="border-brand-red bg-highlight-red !text-red"
						>
							{{ formatMessage(lockMessages.lockedBadge) }}
						</PageHeaderBadgeItem>
					</template>

					<template #metadata>
						<PageHeaderMetadata>
							<PageHeaderMetadataItem
								v-if="serverData.flows?.intro"
								:icon="SettingsIcon"
								class="font-semibold"
							>
								{{ formatMessage(panelMessages.configuringServer) }}
							</PageHeaderMetadataItem>

							<ServerHeaderMetadataItems
								v-else
								:server-id="serverId"
								:loader="headerPlatform.loader"
								:game-version="headerPlatform.gameVersion"
								:uptime="showServerUptime ? formattedUptime : null"
							/>
							<PageHeaderMetadataFadeItem :shown="browseTransition.active">
								{{ browseHeading }}
							</PageHeaderMetadataFadeItem>
						</PageHeaderMetadata>
					</template>

					<template #actions>
						<PageHeaderActions
							:fade-in="browseTransition.arrived"
							:fade-out="browseTransition.leaving"
						>
							<PanelServerActionButton />
							<IconButton
								v-tooltip="formatMessage(panelMessages.serverSettings)"
								size="xl"
								:label="formatMessage(panelMessages.serverSettings)"
								native-type="button"
								@click="openServerSettingsModal()"
							>
								<SettingsIcon />
							</IconButton>
							<TeleportOverflowMenu
								v-if="isNuxt"
								type="quiet"
								size="xl"
								:label="formatMessage(panelMessages.moreServerOptions)"
								:options="serverMenuOptions"
							>
								<MoreVerticalIcon aria-hidden="true" />
							</TeleportOverflowMenu>
						</PageHeaderActions>
					</template>
				</PageHeader>
			</div>

			<ServerOnboardingPanelPage
				v-if="isOnboarding"
				:class="fillLayout ? 'my-auto' : 'mt-16'"
				:site-url="siteUrl ?? 'https://modrinth.com'"
			/>

			<template v-if="!isOnboarding">
				<div
					class="server-stagger-item transition-[margin] ease-in-out motion-reduce:transition-none"
					:class="[
						fillLayout ? 'shrink-0' : '',
						isNuxt && browseTransition.active ? '-mb-2' : '-mb-4',
					]"
					:style="{ transitionDuration: `${ROUTE_TRANSITION_MS}ms` }"
				>
					<Collapsible
						:collapsed="browseTransition.active"
						:duration-ms="ROUTE_TRANSITION_MS"
						overflow-visible
						fade
					>
						<div class="pb-1">
							<NavTabs
								:links="navLinks"
								replace
								page-nav
								data-pyro-navigation
								:style="{ '--si': 1 }"
							/>
						</div>
						<div v-if="serverData.is_medal" class="mb-4">
							<MedalServerCountdown
								:server-id="serverId"
								:stripe-publishable-key="stripePublishableKey"
								:site-url="siteUrl"
								:products="products"
							/>
						</div>

						<div
							v-if="!isConnected && !isReconnecting && !isLoading"
							data-pyro-server-ws-error
							class="mb-4 flex w-full flex-row items-center gap-4 rounded-2xl bg-bg-red p-4 text-contrast"
						>
							<IssuesIcon class="size-5 text-red" />
							{{ formatMessage(panelMessages.connectionError) }}
						</div>

						<div
							v-if="isReconnecting"
							data-pyro-server-ws-reconnecting
							class="mb-4 flex w-full flex-row items-center gap-4 rounded-2xl bg-bg-orange p-4 text-sm text-contrast"
						>
							<LoaderCircleIcon class="h-5 w-5 animate-spin" />
							{{ formatMessage(panelMessages.reconnecting) }}
						</div>

						<Admonition
							v-if="serverData.locked_since"
							type="critical"
							:header="formatMessage(lockMessages.lockedHeader)"
							class="mb-4 shrink-0"
						>
							<IntlFormatted :message-id="lockMessages.lockedBody">
								<template #support-link="{ children }">
									<button
										type="button"
										class="m-0 cursor-pointer border-none bg-transparent p-0 font-semibold text-link hover:underline"
										@click="showIntercom"
									>
										<component :is="() => children" />
									</button>
								</template>
							</IntlFormatted>
						</Admonition>

						<ServerPanelAdmonitions
							class="mb-4 shrink-0"
							:curseforge-file-warning-count="serverContent?.files_need_side_type_review ?? 0"
							@installation-retry="handleInstallationRetry"
						/>
						<div ref="contentHeaderTarget" />
					</Collapsible>
				</div>

				<div
					data-pyro-mount
					class="server-stagger-item w-full flex-1"
					:class="fillLayout ? 'flex flex-col' : 'h-full'"
					:style="{ '--si': 2 }"
				>
					<slot :on-reinstall="onReinstall" :on-reinstall-failed="onReinstallFailed" />
				</div>
			</template>
		</template>
	</div>
	<div
		v-if="showAdvancedDebugInfo"
		class="relative mx-auto mt-6 box-border w-full min-w-0 max-w-[1280px] px-6"
	>
		<h2 class="m-0 text-lg font-extrabold text-contrast">Server data</h2>
		<MarkdownBody as="pre" class="w-full overflow-auto rounded-2xl bg-bg-raised p-4 text-sm">{{
			safeStringify(serverData)
		}}</MarkdownBody>
	</div>
	<Suspense>
		<ServerSettingsModal
			ref="serverSettingsModal"
			:site-url="siteUrl"
			:resolve-viewer="resolveViewerOnce"
			:browse-modpacks="handleBrowseModpacks"
		/>
	</Suspense>
	<ServerPlayMigrationModal
		ref="serverPlayMigrationModal"
		:kind="serverPlayMigration.kind.value"
		:modpack-name="serverPlayMigration.modpackName.value"
		:has-uploaded-mrpack="serverPlayMigration.hasUploadedMrpack.value"
		:world-id="worldId"
		:disabled="!canSetup || serverPlayMigration.active.value"
		:upload-progress="serverPlayMigration.uploadProgress.value"
		@confirm="confirmServerPlayMigration"
	/>
	<ServerInviteLinkModal
		ref="serverInviteLinkModal"
		:server-id="serverId"
		:world-id="worldId"
		:site-url="siteUrl ?? ''"
	/>
	<ConfirmLeaveModal
		ref="confirmLeaveModal"
		:header="formatMessage(leaveMessages.uploadInProgress)"
		:body="formatMessage(leaveMessages.leavePageBody)"
		admonition-type="critical"
	/>
</template>

<script setup lang="ts">
import { show as showIntercom } from '@intercom/messenger-js-sdk'
import type { Archon, Labrinth } from '@modrinth/api-client'
import { ModrinthApiError, NuxtModrinthClient } from '@modrinth/api-client'
import {
	BoxesIcon,
	CopyIcon,
	DatabaseBackupIcon,
	FolderOpenIcon,
	IssuesIcon,
	LayoutTemplateIcon,
	LoaderCircleIcon,
	LockIcon,
	LockOpenIcon,
	MoreVerticalIcon,
	PlayIcon,
	ServerIcon as ServerAssetIcon,
	SettingsIcon,
	TransferIcon,
	TriangleAlertIcon,
	UsersIcon,
} from '@modrinth/assets'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import DOMPurify from 'dompurify'
import { computed, nextTick, onBeforeUnmount, onMounted, onUnmounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button, IconButton, TeleportOverflowMenu } from '#ui/components/base/buttons'
import Collapsible from '#ui/components/base/Collapsible.vue'
import ErrorInformationCard from '#ui/components/base/ErrorInformationCard.vue'
import IntlFormatted from '#ui/components/base/IntlFormatted.vue'
import MarkdownBody from '#ui/components/base/MarkdownBody.vue'
import NavTabs from '#ui/components/base/NavTabs.vue'
import PageHeaderBackButton from '#ui/components/base/page-header/back-button.vue'
import PageHeader from '#ui/components/base/page-header/index.vue'
import PageHeaderMetadataFadeItem from '#ui/components/base/page-header/metadata/fade-item.vue'
import PageHeaderMetadata from '#ui/components/base/page-header/metadata/index.vue'
import PageHeaderMetadataItem from '#ui/components/base/page-header/metadata/page-header-metadata-item.vue'
import PageHeaderActions from '#ui/components/base/page-header/page-header-actions.vue'
import PageHeaderBadgeItem from '#ui/components/base/page-header/page-header-badge-item.vue'
import ServerNotice from '#ui/components/base/ServerNotice.vue'
import ConfirmLeaveModal from '#ui/components/modal/ConfirmLeaveModal.vue'
import ServerPanelAdmonitions from '#ui/components/servers/admonitions/ServerPanelAdmonitions.vue'
import ServerIcon from '#ui/components/servers/icons/ServerIcon.vue'
import LiftSuspensionModal from '#ui/components/servers/LiftSuspensionModal.vue'
import MedalServerCountdown from '#ui/components/servers/marketing/MedalServerCountdown.vue'
import { injectServerOnboardingFlow } from '#ui/components/servers/onboarding/context'
import ServerPlayMigrationModal from '#ui/components/servers/play-migration/ServerPlayMigrationModal.vue'
import {
	PanelServerActionButton,
	ServerHeaderMetadataItems,
} from '#ui/components/servers/server-header'
import ServerSettingsModal from '#ui/components/servers/ServerSettingsModal.vue'
import ServerInviteLinkModal from '#ui/components/sharing/server-invite-link/ServerInviteLinkModal.vue'
import {
	hasServerPermission,
	useDebugLogger,
	useFormatDateTime,
	useGeneratedIconSrc,
	useLoadingBarToken,
	useModrinthServersConsole,
	useReadyState,
	useServerIcon,
	useServerProject,
} from '#ui/composables'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { ROUTE_TRANSITION_MS } from '#ui/composables/route-transitions'
import { useServerBackupsQueue } from '#ui/composables/server-backups-queue'
import type {
	ServerInstallationKey,
	ServerInstallationState,
} from '#ui/composables/server-installation-tracker'
import { useServerManageCoreRuntime } from '#ui/composables/server-manage-core-runtime'
import { useServerPanelSync } from '#ui/composables/server-panel-sync'
import { useHideSupportFeatures } from '#ui/composables/server-preferences'
import { serverDetailV1QueryOptions, serverKeys } from '#ui/composables/server-queries'
import { formatServerUptime } from '#ui/composables/server-uptime'
import { serverInstallHeadingMessage } from '#ui/layouts/shared/browse-tab/composables/use-server-install'
import type { LogLine } from '#ui/layouts/shared/console'
import { useContentHeaderHost } from '#ui/layouts/shared/content-tab/providers/content-header'
import type { ServerSettingsTabId } from '#ui/layouts/shared/server-settings'
import {
	type BrowseServerContentArgs,
	injectModrinthClient,
	injectNotificationManager,
	provideServerSettingsModal,
} from '#ui/providers'
import type { ServerStats } from '#ui/providers/server-context'
import { commonMessages } from '#ui/utils/common-messages'
import { formatLoaderLabel, resolveServerPlatform } from '#ui/utils/loaders'

import ServerOnboardingPanelPage from './[id]/onboarding.vue'
import { useServerPlayMigrationFlow } from './composables/use-server-play-migration-flow'

interface Tab {
	label: string
	href: string
	icon?: object
	subpages?: string[]
}

const props = withDefaults(
	defineProps<{
		serverId: string
		reloadPage: () => void
		resolveViewer: () => Promise<{ userId: string | null; userRole: string | null }>
		showCopyIdAction?: boolean
		showAdvancedDebugInfo?: boolean
		showUptime?: boolean
		additionalTabs?: Tab[]
		stripePublishableKey?: string
		siteUrl?: string
		products?: Labrinth.Billing.Internal.Product[]
		authUser?: { id: string; username: string; email: string; created: string }
		navigateToBilling?: () => void
		navigateToAdminBilling?: (ownerId: string) => void
		navigateToServers?: () => void
		browseModpacks?: (args: {
			serverId: string
			worldId: string | null
			from: 'reset-server' | 'onboarding'
		}) => void | Promise<void>
		browseContent?: (args: BrowseServerContentArgs) => void | Promise<void>
		constrainWidth?: boolean
		layoutMode?: 'page' | 'fill'
	}>(),
	{
		showCopyIdAction: false,
		showAdvancedDebugInfo: false,
		showUptime: true,
		additionalTabs: () => [],
		stripePublishableKey: undefined,
		siteUrl: undefined,
		products: () => [],
		authUser: undefined,
		navigateToBilling: undefined,
		navigateToAdminBilling: undefined,
		navigateToServers: undefined,
		browseModpacks: undefined,
		browseContent: undefined,
		constrainWidth: false,
		layoutMode: 'page',
	},
)

const { formatMessage } = useVIntl()

const leaveMessages = defineMessages({
	uploadInProgress: {
		id: 'servers.manage.confirm-leave.upload-in-progress',
		defaultMessage: 'Upload in progress',
	},
	leavePageBody: {
		id: 'servers.manage.confirm-leave.body',
		defaultMessage: 'A file upload is in progress. Leaving this page will cancel the upload.',
	},
})

// disabled, keeping the animation logic cos it's really nice and we might want to re-enable in future
const DISABLE_LOADING_ANIM = true

const { addNotification } = injectNotificationManager()
const client = injectModrinthClient()
const constrainWidth = computed(() => props.constrainWidth)
const fillLayout = computed(() => props.layoutMode === 'fill')
const isNuxt = computed(() => client instanceof NuxtModrinthClient)
const { target: contentHeaderTarget, browseTransition } = useContentHeaderHost(
	(route) => route.query.sid === props.serverId,
)
const browseHeading = computed(() =>
	formatMessage(
		serverInstallHeadingMessage(browseTransition.value.route?.query.from === 'reset-server'),
	),
)
const queryClient = useQueryClient()
const route = useRoute()
const router = useRouter()
const onboardingFlow = injectServerOnboardingFlow(null)
const debug = useDebugLogger('ServerManage')

const isReconnecting = ref(false)
const isLoading = ref(true)
const isMounted = ref(true)

const serverSettingsModal = ref<InstanceType<typeof ServerSettingsModal> | null>(null)
const liftSuspensionModal = ref<InstanceType<typeof LiftSuspensionModal> | null>(null)
const viewerRole = ref<string | null>(null)
const isSiteAdmin = computed(() => viewerRole.value === 'admin')
const hideSupportFeatures = useHideSupportFeatures()
const showSupportFeatures = computed(() => isSiteAdmin.value && !hideSupportFeatures.value)
let viewerPromise: ReturnType<typeof props.resolveViewer> | null = null

function resolveViewerOnce() {
	viewerPromise ??= props.resolveViewer().catch((error) => {
		viewerPromise = null
		throw error
	})
	return viewerPromise
}
const confirmLeaveModal = ref<InstanceType<typeof ConfirmLeaveModal>>()
const formatDateTime = useFormatDateTime({ dateStyle: 'long', timeStyle: 'short' })

const panelMessages = defineMessages({
	configuringServer: {
		id: 'servers.manage.header.configuring',
		defaultMessage: 'Configuring server...',
	},
	serverSettings: {
		id: 'servers.manage.header.server-settings',
		defaultMessage: 'Server settings',
	},
	moreServerOptions: {
		id: 'servers.manage.header.more-options',
		defaultMessage: 'More server options',
	},
	connectionError: {
		id: 'servers.manage.connection.error',
		defaultMessage: 'Something went wrong...',
	},
	reconnecting: {
		id: 'servers.manage.connection.reconnecting',
		defaultMessage: "Hang on, we're reconnecting to your server.",
	},
})

const suspensionMessages = defineMessages({
	liftSuspension: {
		id: 'servers.manage.suspended.lift-suspension',
		defaultMessage: 'Lift suspension',
	},
	goToAdminBilling: {
		id: 'servers.manage.suspended.go-to-admin-billing',
		defaultMessage: 'Go to admin billing',
	},
})

const lockMessages = defineMessages({
	lockedBadge: {
		id: 'servers.manage.locked.badge',
		defaultMessage: 'Locked',
	},
	lockedBadgeTooltip: {
		id: 'servers.manage.locked.badge-tooltip',
		defaultMessage: 'Locked since {date}',
	},
	lockedHeader: {
		id: 'servers.manage.locked.header',
		defaultMessage: 'Server locked by support',
	},
	lockedBody: {
		id: 'servers.manage.locked.body',
		defaultMessage:
			'Support has temporarily locked this server, so you cannot make any changes. <support-link>Contact support</support-link> if you believe this is a mistake.',
	},
})

const {
	data: serverData,
	error: serverQueryError,
	isLoading: serverLoading,
} = useQuery({
	queryKey: serverKeys.detail(props.serverId),
	queryFn: () => client.archon.servers_v0.get(props.serverId)!,
})

useLoadingBarToken(useReadyState({ isLoading: serverLoading, data: serverData }))

function updateServerData(patch: Partial<Archon.Servers.v0.Server>) {
	if (!serverData.value) return
	queryClient.setQueryData(serverKeys.detail(props.serverId), {
		...serverData.value,
		...patch,
	})
}

const serverError = computed(() => {
	const err = serverQueryError.value
	if (err instanceof ModrinthApiError) return err
	return err ? ModrinthApiError.fromUnknown(err) : null
})

const { data: serverFull } = useQuery({
	...serverDetailV1QueryOptions(client, props.serverId),
	staleTime: 0,
})

const worldId = computed(() => {
	if (!serverFull.value) return null
	const activeWorld = serverFull.value.worlds.find((w) => w.is_active)
	return activeWorld?.id ?? serverFull.value.worlds[0]?.id ?? null
})

const { data: serverContent } = useQuery({
	queryKey: serverKeys.content(props.serverId),
	queryFn: () =>
		client.archon.content_v1.getAddons(props.serverId, worldId.value!, { from_modpack: false }),
	enabled: computed(() => worldId.value !== null),
})

const headerPlatform = computed(() => resolveServerPlatform(serverData.value, serverContent.value))

const backupsQueue = useServerBackupsQueue(
	computed(() => props.serverId),
	worldId,
)
const { handleWsBackupProgress, busyReasons: backupsBusy } = backupsQueue

const { disconnect: disconnectPanelSync } = useServerPanelSync({
	serverId: computed(() => props.serverId),
	worldId,
})

const { config: serverIconConfig, image: serverIconImage } = useServerIcon(() => props.serverId, {
	icon: () => serverData.value?.icon,
})
const serverIconGeneratedSrc = useGeneratedIconSrc(serverIconConfig)
const serverImage = computed(() => serverIconGeneratedSrc.value ?? serverIconImage.value)
const { data: serverProject } = useServerProject(computed(() => serverData.value?.upstream ?? null))

const onStateEvent = (data: Archon.Websocket.v0.WSStateEvent) => {
	debug('[root.vue] handleState received:', {
		power_variant: data.power_variant,
		serverStatus: serverData.value?.status,
	})
	hasReceivedWsData.value = true
}

const {
	beginInstallation,
	cancelUpload,
	cancelOptimisticInstallation,
	cleanupCoreRuntime,
	connectSocket,
	cpuData,
	dismissInstallation,
	fsOps,
	fsQueuedOps,
	installation,
	isConnected,
	ramData,
	serverPowerState,
	stats,
	uptimeSeconds,
	uploadState,
} = useServerManageCoreRuntime({
	serverId: computed(() => props.serverId),
	worldId,
	server: serverData,
	serverFull,
	content: serverContent,
	isSiteAdmin,
	extraBusyReasons: backupsBusy,
	setDisconnectedOnAuthIncorrect: false,
	syncUptimeFromState: true,
	incrementUptimeLocally: true,
	eventGuard: () => isMounted.value,
	onStateEvent,
})

const serverPlayMigrationModal = ref<InstanceType<typeof ServerPlayMigrationModal>>()
const serverInviteLinkModal = ref<InstanceType<typeof ServerInviteLinkModal>>()
const canSetup = computed(() =>
	hasServerPermission(serverData.value?.current_user_permissions ?? 0, 'SETUP'),
)
const { migration: serverPlayMigration, confirmMigration: confirmServerPlayMigration } =
	useServerPlayMigrationFlow({
		serverId: props.serverId,
		worldId,
		serverFull,
		content: serverContent,
		backupsQueue,
		canSetup,
		serverLoaded: computed(() => !!serverData.value),
		migrationModal: serverPlayMigrationModal,
		inviteLinkModal: serverInviteLinkModal,
	})

const globalInviteForServer = computed(
	() =>
		onboardingFlow?.inviteActive.value && onboardingFlow.request.value?.serverId === props.serverId,
)
const isOnboarding = computed(
	() => !globalInviteForServer.value && !!serverData.value?.flows?.intro && !installation.value,
)

const serverHeaderImage = computed(() =>
	serverData.value?.is_medal ? 'https://cdn.modrinth.com/medal_icon.webp' : serverIconImage.value,
)

const showServerUptime = computed(
	() => props.showUptime && serverPowerState.value === 'running' && uptimeSeconds.value > 0,
)

const formattedUptime = computed(() => formatServerUptime(uptimeSeconds.value))

const serverMenuOptions = computed(() => [
	{
		id: 'all-servers',
		label: 'All servers',
		icon: ServerAssetIcon,
		action: () => void router.push('/hosting/manage'),
	},
	{
		id: 'copy-id',
		label: 'Copy ID',
		icon: CopyIcon,
		action: copyServerId,
		shown: props.showCopyIdAction,
	},
])

function copyServerId() {
	void navigator.clipboard.writeText(props.serverId)
}

const isUploading = computed(() => uploadState.value.isUploading)
const permissionDeniedMessage = computed(() => formatMessage(commonMessages.noPermissionAction))

function handleBeforeUnload(e: BeforeUnloadEvent) {
	if (isUploading.value) {
		e.preventDefault()
		return ''
	}
}

if (typeof window !== 'undefined') {
	watch(isUploading, (uploading) => {
		if (uploading) {
			window.addEventListener('beforeunload', handleBeforeUnload)
		} else {
			window.removeEventListener('beforeunload', handleBeforeUnload)
		}
	})

	onBeforeUnmount(() => {
		window.removeEventListener('beforeunload', handleBeforeUnload)
	})

	onBeforeRouteLeave(async () => {
		if (isUploading.value) {
			const shouldLeave = (await confirmLeaveModal.value?.prompt()) ?? false
			if (shouldLeave) cancelUpload.value?.()
			return shouldLeave
		}
		return true
	})
}

type CachedWsState = {
	stats: ServerStats
	cpuData: number[]
	ramData: number[]
	powerState: Archon.Websocket.v0.PowerState
	consoleLines: LogLine[]
}

const modrinthServersConsole = useModrinthServersConsole()
const wsStateCacheKey = serverKeys.wsState(props.serverId)
const cachedWsState = queryClient.getQueryData<CachedWsState>(wsStateCacheKey)
if (cachedWsState) {
	stats.value = cachedWsState.stats
	cpuData.value = cachedWsState.cpuData
	ramData.value = cachedWsState.ramData
	serverPowerState.value = cachedWsState.powerState
}

const log = useDebugLogger('server-panel-reveal')

const hasReceivedWsData = ref(!!cachedWsState)
log('init', {
	hasCachedWsState: !!cachedWsState,
	hasReceivedWsData: hasReceivedWsData.value,
	isConnected: isConnected.value,
	serverData: !!serverData.value,
})

const saveWsStateToCache = () => {
	if (!hasReceivedWsData.value) return
	queryClient.setQueryData(wsStateCacheKey, {
		stats: stats.value,
		cpuData: cpuData.value,
		ramData: ramData.value,
		powerState: serverPowerState.value,
		consoleLines: modrinthServersConsole.output.value,
	} satisfies CachedWsState)
}

watch(
	() => browseTransition.value.leaving,
	(leaving) => {
		if (leaving) saveWsStateToCache()
	},
)

watch([stats, serverPowerState], () => {
	if (!isConnected.value) return
	hasReceivedWsData.value = true
})

const canReveal = computed(() => serverData.value && hasReceivedWsData.value)
log('canReveal initial', {
	canReveal: canReveal.value,
	serverData: !!serverData.value,
	hasReceivedWsData: hasReceivedWsData.value,
})

const revealState = ref<'pending' | 'revealing' | 'visible'>(
	DISABLE_LOADING_ANIM || canReveal.value ? 'visible' : 'pending',
)
log('revealState initial', revealState.value)

const REVEAL_TOTAL_MS = 2 * 80 + 400

watch(canReveal, (ready) => {
	log('canReveal changed', { ready, revealState: revealState.value })
	if (ready && revealState.value === 'pending') {
		if (DISABLE_LOADING_ANIM) {
			revealState.value = 'visible'
		} else {
			revealState.value = 'revealing'
			setTimeout(() => {
				revealState.value = 'visible'
				log('revealState -> visible')
			}, REVEAL_TOTAL_MS)
		}
	}
})

watch(isConnected, (connected) => {
	log('isConnected changed', connected)
})

watch(serverData, (data) => {
	log('serverData changed', !!data)
})

watch(
	() => serverData.value?.status,
	(status, previousStatus) => {
		if (!status || !previousStatus) return
		if ((status === 'suspended') === (previousStatus === 'suspended')) return
		isLoading.value = true
		props.reloadPage()
	},
)

const navLinks = computed<Tab[]>(() => [
	{
		label: 'Overview',
		href: `/hosting/manage/${props.serverId}`,
		icon: LayoutTemplateIcon,
		subpages: [],
	},
	{
		label: 'Play',
		href: `/hosting/manage/${props.serverId}/play`,
		icon: PlayIcon,
		subpages: [],
	},
	{
		label: 'Content',
		href: `/hosting/manage/${props.serverId}/content`,
		icon: BoxesIcon,
		subpages: ['mods', 'datapacks'],
	},
	{
		label: 'Files',
		href: `/hosting/manage/${props.serverId}/files`,
		icon: FolderOpenIcon,
		subpages: [],
	},
	{
		label: 'Backups',
		href: `/hosting/manage/${props.serverId}/backups`,
		icon: DatabaseBackupIcon,
		subpages: [],
	},
	{
		label: 'Access',
		href: `/hosting/manage/${props.serverId}/access`,
		icon: UsersIcon,
		subpages: [],
	},
	...props.additionalTabs,
])

const filteredNotices = computed(
	() => serverData.value?.notices?.filter((n) => n.level !== 'survey') ?? [],
)
const surveyNotice = computed(() => serverData.value?.notices?.find((n) => n.level === 'survey'))

async function dismissNotice(noticeId: number) {
	await client.archon.servers_v0.dismissNotice(props.serverId, noticeId).catch((err) => {
		addNotification({
			title: 'Error dismissing notice',
			text: err,
			type: 'error',
		})
	})
	await queryClient.invalidateQueries({ queryKey: serverKeys.detail(props.serverId) })
}

async function dismissSurvey() {
	const noticeId = surveyNotice.value?.id
	if (noticeId === undefined) return
	await dismissNotice(noticeId)
}

type TallyPopupOptions = {
	key?: string
	layout?: 'default' | 'modal'
	width?: number
	alignLeft?: boolean
	hideTitle?: boolean
	overlay?: boolean
	emoji?: {
		text: string
		animation:
			| 'none'
			| 'wave'
			| 'tada'
			| 'heart-beat'
			| 'spin'
			| 'flash'
			| 'bounce'
			| 'rubber-band'
			| 'head-shake'
	}
	autoClose?: number
	showOnce?: boolean
	doNotShowAfterSubmit?: boolean
	customFormUrl?: string
	hiddenFields?: { [key: string]: unknown }
	onOpen?: () => void
	onClose?: () => void
	onPageView?: (page: number) => void
	onSubmit?: (payload: unknown) => void
}

const popupOptions = computed(
	() =>
		({
			layout: 'default',
			width: 400,
			autoClose: 2000,
			hideTitle: true,
			hiddenFields: {
				username: props.authUser?.username,
				user_id: props.authUser?.id,
				user_email: props.authUser?.email,
				server_id: serverData.value?.server_id,
				loader: serverData.value?.loader,
				game_version: serverData.value?.mc_version,
				modpack_id: serverProject.value?.id,
				modpack_name: serverProject.value?.title,
			},
			onOpen: () => debug(`Opened survey notice: ${surveyNotice.value?.id}`),
			onClose: async () => await dismissSurvey(),
			onSubmit: (payload: unknown) => {
				debug('Form submitted:', payload)
			},
		}) satisfies TallyPopupOptions,
)

function getTally(): { openPopup?: (id: string, opts: TallyPopupOptions) => void } | undefined {
	return (
		window as Window & { Tally?: { openPopup?: (id: string, opts: TallyPopupOptions) => void } }
	).Tally
}

function showSurvey() {
	if (!surveyNotice.value) return

	try {
		const tally = getTally()
		if (tally?.openPopup) {
			tally.openPopup(surveyNotice.value.message, popupOptions.value)
		}
	} catch (e) {
		console.error('Error opening Tally popup:', e)
	}
}

function loadTallyScript() {
	if (document.querySelector('script[src*="tally.so"]')) return
	const script = document.createElement('script')
	script.src = 'https://tally.so/widgets/embed.js'
	script.defer = true
	document.head.appendChild(script)
}

async function handleInstallationRetry() {
	if (!worldId.value) return
	if (!canSetup.value) {
		addNotification({
			type: 'error',
			text: permissionDeniedMessage.value,
		})
		return
	}
	const failedInstallationId =
		installation.value?.status === 'failed' ? installation.value.id : null
	if (failedInstallationId) dismissInstallation(failedInstallationId)
	beginInstallation({ type: 'unknown' })
	updateServerData({ status: 'installing' })
	try {
		await client.archon.content_v1.repair(props.serverId, worldId.value)
	} catch (err) {
		cancelOptimisticInstallation()
		updateServerData({ status: 'available' })
		addNotification({
			type: 'error',
			text: err instanceof Error ? err.message : 'Failed to retry installation',
		})
	}
}

const handleBackupProgress = (data: Archon.Websocket.v0.WSBackupProgressEvent) => {
	handleWsBackupProgress(data)
}

const handleFilesystemOps = (data: Archon.Websocket.v0.WSFilesystemOpsEvent) => {
	const allOps = data.all

	if (JSON.stringify(fsOps.value) !== JSON.stringify(allOps)) {
		fsOps.value = allOps
	}

	fsQueuedOps.value = fsQueuedOps.value.filter(
		(queuedOp) => !allOps.some((x) => x.src === queuedOp.src),
	)

	const cancelled = allOps.filter((x) => x.state === 'cancelled')
	Promise.all(
		cancelled.map((x) =>
			client.kyros.files_v0.modifyOperation(x.id, 'dismiss').catch((error) => {
				console.error('Failed to dismiss cancelled operation:', error)
			}),
		),
	)
}

type InstallationServerSnapshot = Pick<
	Archon.Servers.v0.Server,
	'loader' | 'loader_version' | 'mc_version'
>

let installationServerSnapshot: InstallationServerSnapshot | null = null

function applyInstallationTarget(current: ServerInstallationState) {
	if (!serverData.value) return

	if (!installationServerSnapshot) {
		installationServerSnapshot = {
			loader: serverData.value.loader,
			loader_version: serverData.value.loader_version,
			mc_version: serverData.value.mc_version,
		}
	}

	const patch: Partial<Archon.Servers.v0.Server> = { status: 'installing' }
	if (current.key.type === 'platform') {
		patch.loader = formatLoaderLabel(current.key.platform) as Archon.Servers.v0.Loader
		patch.loader_version = current.key.platform === 'vanilla' ? null : current.key.platform_version
		patch.mc_version = current.key.game_version
	}

	if (
		serverData.value.status === patch.status &&
		(current.key.type !== 'platform' ||
			(serverData.value.loader === patch.loader &&
				serverData.value.loader_version === patch.loader_version &&
				serverData.value.mc_version === patch.mc_version))
	) {
		return
	}

	void queryClient.cancelQueries({
		queryKey: serverKeys.detail(props.serverId),
		exact: true,
	})
	updateServerData(patch)
}

function restoreInstallationServerSnapshot() {
	const snapshot = installationServerSnapshot
	updateServerData({
		...(snapshot ?? {}),
		status: 'available',
	})
	installationServerSnapshot = null
}

const onReinstall = async (
	potentialArgs: { loader?: string; lVersion?: string; mVersion?: string } | undefined,
) => {
	debug('[root.vue] onReinstall called with:', potentialArgs)

	if (serverData.value?.flows?.intro) {
		await client.archon.servers_v1.endIntro(props.serverId)
		queryClient.invalidateQueries({ queryKey: serverKeys.detail(props.serverId) })
	}

	if (!serverData.value) return

	if (
		!installation.value ||
		installation.value.status === 'complete' ||
		installation.value.status === 'failed'
	) {
		if (potentialArgs?.loader && potentialArgs.mVersion) {
			beginInstallation({
				type: 'platform',
				platform: potentialArgs.loader as Extract<
					Archon.Websocket.v0.InstallProgressKey,
					{ type: 'platform' }
				>['platform'],
				platform_version: potentialArgs.lVersion ?? '',
				game_version: potentialArgs.mVersion,
			})
		} else {
			beginInstallation({ type: 'unknown' })
		}
	}

	modrinthServersConsole.clear()
}

const onReinstallFailed = () => {
	debug('[root.vue] onReinstallFailed: reverting status to available')
	cancelOptimisticInstallation()
	restoreInstallationServerSnapshot()
}

function applyInstallationCompletion(key: ServerInstallationKey) {
	const platformKey = key?.type === 'platform' ? key : null
	const patch: Partial<Archon.Servers.v0.Server> = { status: 'available' }
	if (platformKey) {
		patch.loader = formatLoaderLabel(platformKey.platform) as Archon.Servers.v0.Loader
		patch.loader_version = platformKey.platform === 'vanilla' ? null : platformKey.platform_version
		patch.mc_version = platformKey.game_version
	} else if (serverContent.value?.modloader && serverContent.value.game_version) {
		patch.loader = formatLoaderLabel(serverContent.value.modloader) as Archon.Servers.v0.Loader
		patch.mc_version = serverContent.value.game_version
	}

	debug('[root.vue] applyInstallationCompletion: patch:', patch)
	updateServerData(patch)

	const addonsQueries = queryClient.getQueriesData<Archon.Content.v1.Addons>({
		queryKey: serverKeys.content(props.serverId),
	})
	for (const [key, data] of addonsQueries) {
		if (!data || !platformKey) continue
		queryClient.setQueryData(key, {
			...data,
			modloader: platformKey.platform === 'neoforge' ? 'neo_forge' : platformKey.platform,
			modloader_version: platformKey.platform === 'vanilla' ? null : platformKey.platform_version,
			game_version: platformKey.game_version,
		})
	}
}

async function invalidateAfterInstall() {
	debug('[root.vue] invalidateAfterInstall: scheduling 2s delayed invalidation')
	setTimeout(async () => {
		try {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: serverKeys.detail(props.serverId) }),
				queryClient.invalidateQueries({
					queryKey: serverKeys.startup(props.serverId),
				}),
			])
		} catch (err: unknown) {
			console.error('Error refreshing data after installation:', err)
		}
	}, 2000)
}

let handledFailedInstallationId: string | null = null
watch(
	installation,
	(current, previous) => {
		if (!current) {
			if (
				isMounted.value &&
				previous?.source === 'optimistic' &&
				previous.status === 'pending' &&
				serverData.value?.status === 'installing'
			) {
				restoreInstallationServerSnapshot()
			}
			return
		}
		if (current.status === 'pending' || current.status === 'installing') {
			handledFailedInstallationId = null
			applyInstallationTarget(current)
			return
		}

		if (current.status === 'failed') {
			if (handledFailedInstallationId === current.id) return
			handledFailedInstallationId = current.id
			if (current.source === 'server') return
			onReinstallFailed()
			void invalidateAfterInstall()
			return
		}

		dismissInstallation(current.id)
		installationServerSnapshot = null
		applyInstallationCompletion(current.key)
		void invalidateAfterInstall()
	},
	{ flush: 'sync' },
)

const nodeAccessible = ref(true)

const nodeUnavailableDetails = computed(() => [
	{
		label: 'Server ID',
		value: props.serverId,
		type: 'inline' as const,
	},
	{
		label: 'Node',
		value:
			(serverError.value?.responseData as { hostname?: string } | undefined)?.hostname ??
			serverData.value?.datacenter ??
			'Unknown',
		type: 'inline' as const,
	},
	{
		label: 'Error message',
		value: nodeAccessible.value
			? (serverError.value?.message ?? 'Unknown')
			: 'Unable to establish the node WebSocket connection.',
		type: 'block' as const,
	},
])

const suspendedDescription = computed(() => {
	if (serverData.value?.suspension_reason === 'cancelled') {
		return 'Your subscription has been cancelled.\nContact Modrinth Support if you believe this is an error.'
	}
	if (serverData.value?.suspension_reason) {
		return `Your server has been suspended: ${serverData.value.suspension_reason}\nContact Modrinth Support if you believe this is an error.`
	}
	return 'Your server has been suspended.\nContact Modrinth Support if you believe this is an error.'
})

const generalErrorDetails = computed(() => [
	{
		label: 'Server ID',
		value: props.serverId,
		type: 'inline' as const,
	},
	{
		label: 'Timestamp',
		value: String(new Date().toISOString()),
		type: 'inline' as const,
	},
	{
		label: 'Error Name',
		value: serverError.value?.name,
		type: 'inline' as const,
	},
	{
		label: 'Error Message',
		value: serverError.value?.message,
		type: 'block' as const,
	},
	...(serverError.value?.originalError
		? [
				{
					label: 'Original Error',
					value: String(serverError.value.originalError),
					type: 'hidden' as const,
				},
			]
		: []),
	...(serverError.value?.stack
		? [
				{
					label: 'Stack Trace',
					value: serverError.value.stack,
					type: 'hidden' as const,
				},
			]
		: []),
])

const suspendedAction = computed(() => {
	const ownerId = serverData.value?.owner_id
	if (showSupportFeatures.value && ownerId) {
		return {
			label: formatMessage(suspensionMessages.goToAdminBilling),
			onClick: () => props.navigateToAdminBilling?.(ownerId),
			color: 'brand' as const,
		}
	}
	return {
		label: 'Go to billing settings',
		onClick: () => props.navigateToBilling?.(),
		color: 'brand' as const,
	}
})

const generalErrorAction = computed(() => ({
	label: 'Go back to all servers',
	onClick: () => props.navigateToServers?.(),
	color: 'brand' as const,
}))

const nodeUnavailableAction = computed(() => ({
	label: 'Reload',
	onClick: () => props.reloadPage(),
	color: 'brand' as const,
	disabled: false,
}))

function openServerSettingsModal(tabId?: ServerSettingsTabId) {
	if (!props.serverId) return
	serverSettingsModal.value?.show({ serverId: props.serverId, tabId })
}

function handleBrowseModpacks(args: {
	serverId: string
	worldId: string | null
	from: 'reset-server' | 'onboarding'
}) {
	props.browseModpacks?.(args)
}

function handleBrowseContent(args: BrowseServerContentArgs) {
	props.browseContent?.(args)
}

provideServerSettingsModal({
	openServerSettings: (options) => openServerSettingsModal(options?.tabId),
	browseServerContent: (args) => handleBrowseContent(args),
})

function safeStringify(obj: unknown, indent = ' '): string {
	const seen = new WeakSet()
	return JSON.stringify(
		obj,
		(_key, value) => {
			if (typeof value === 'object' && value !== null) {
				if (seen.has(value)) {
					return '[Circular]'
				}
				seen.add(value)
			}
			return value
		},
		indent,
	)
}

function initializeServer() {
	if (serverData.value?.status === 'suspended') {
		isLoading.value = false
		return
	}

	if (serverData.value?.node === null) {
		isLoading.value = false
		return
	}

	if (serverError.value) {
		isLoading.value = false
	} else {
		void connectSocket(props.serverId, {
			extraSubscriptions: (targetServerId) => [
				client.archon.sockets.on(targetServerId, 'backup-progress', handleBackupProgress),
				client.archon.sockets.on(targetServerId, 'filesystem-ops', handleFilesystemOps),
			],
		})
			.then((connected) => {
				nodeAccessible.value = connected
				if (connected && cachedWsState?.consoleLines?.length) {
					modrinthServersConsole.clear()
					modrinthServersConsole.addLines(cachedWsState.consoleLines)
				}
			})
			.finally(() => {
				isLoading.value = false
			})
	}

	if (serverData.value?.flows?.intro && serverProject.value) {
		client.archon.servers_v1.endIntro(props.serverId).then(() => {
			queryClient.invalidateQueries({ queryKey: serverKeys.detail(props.serverId) })
		})
	}
}

const cleanup = () => {
	isMounted.value = false

	saveWsStateToCache()

	cleanupCoreRuntime(props.serverId)
	disconnectPanelSync()

	isReconnecting.value = false
	isLoading.value = true

	DOMPurify.removeHook('afterSanitizeAttributes')
}

onMounted(() => {
	isMounted.value = true

	void resolveViewerOnce()
		.then(({ userRole }) => {
			viewerRole.value = userRole
		})
		.catch((error) => console.error('Failed to resolve viewer:', error))

	if (serverData.value) {
		initializeServer()
	} else {
		const stopWatch = watch(serverData, (data) => {
			if (data) {
				stopWatch()
				initializeServer()
			}
		})
	}

	DOMPurify.addHook(
		'afterSanitizeAttributes',
		(node: {
			tagName: string
			getAttribute: (arg0: string) => string | null
			setAttribute: (arg0: string, arg1: string) => void
		}) => {
			if (node.tagName === 'A' && node.getAttribute('target')) {
				node.setAttribute('rel', 'noopener noreferrer')
			}
		},
	)

	loadTallyScript()
	if (surveyNotice.value) {
		showSurvey()
	}

	if (route.query.openSettings) {
		const tabId = route.query.openSettings as ServerSettingsTabId
		router.replace({ query: { ...route.query, openSettings: undefined } })
		queryClient.invalidateQueries({ queryKey: serverKeys.detail(props.serverId) })
		queryClient.invalidateQueries({ queryKey: serverKeys.content(props.serverId) })
		queryClient.invalidateQueries({ queryKey: serverKeys.startup(props.serverId) })
		nextTick(() => openServerSettingsModal(tabId))
	}
})

onUnmounted(() => {
	cleanup()
})
</script>

<style>
@keyframes server-action-buttons-anim {
	0% {
		opacity: 0;
		transform: translateX(1rem);
	}

	100% {
		opacity: 1;
		transform: none;
	}
}

.server-action-buttons-anim {
	animation: server-action-buttons-anim 0.2s ease-out;
}

.server-panel-pending .server-stagger-item {
	opacity: 0;
}

.server-panel-revealing .server-stagger-item {
	animation: serverReveal 0.4s ease-out both;
	animation-delay: calc(var(--si) * 80ms);
}

@keyframes serverReveal {
	from {
		opacity: 0;
		transform: translateY(12px);
	}
	to {
		opacity: 1;
		transform: translateY(0);
	}
}
</style>
