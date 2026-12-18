<script setup lang="ts">
import { EditIcon, RotateClockwiseIcon, RotateCounterClockwiseIcon, XIcon } from '@modrinth/assets'
import {
	Admonition,
	Button,
	commonMessages,
	defineMessages,
	IconButton,
	injectNotificationManager,
	type MessageDescriptor,
	NewModal,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { instanceKeys } from '@/features/instances/queries'
import { injectSettingsActions } from '@/features/settings/settings-actions'
import GameSettingsModal from '@/features/settings/syncing/game-settings-modal/index.vue'
import { worldKeys } from '@/features/worlds/queries'
import { gameSettingsKeys } from '@/helpers/game-options'
import {
	get_synced_option_join_preview,
	get_synced_options_overview,
	isSyncedOptionAvailable,
	set_synced_option,
	type SyncedOption,
	type SyncedOptionJoinResolution,
} from '@/helpers/instance'
import { gameOptionsSyncSourcesQueryOptions, syncedOptionsKeys } from '@/helpers/synced-options'
import type { GameInstance } from '@/helpers/types'

import { injectInstanceSettings } from './instance-settings-context'
import SettingsSourceHeader from './settings-source-header.vue'
import type { SettingsSource } from './use-settings-source'

const { instance } = injectInstanceSettings()
const { formatMessage, locale } = useVIntl()
const { handleError } = injectNotificationManager()
const queryClient = useQueryClient()
const { openSyncedOptions } = injectSettingsActions()

const messages = defineMessages({
	heading: {
		id: 'instance.settings.tabs.synced-options.heading',
		defaultMessage: 'Syncing settings',
	},
	syncingOffInApp: {
		id: 'instance.settings.tabs.synced-options.syncing-off-in-app',
		defaultMessage: 'Syncing is turned off in your app settings.',
	},
	gameSettings: {
		id: 'instance.settings.tabs.synced-options.sync-game-settings',
		defaultMessage: 'Sync game settings',
	},
	gameSettingsDescription: {
		id: 'instance.settings.tabs.synced-options.sync-game-settings.description',
		defaultMessage: 'Use the synced options.txt for this instance.',
	},
	gameSettingsListName: {
		id: 'instance.settings.tabs.synced-options.list.game-settings',
		defaultMessage: 'game settings',
	},
	gameSettingsDisabled: {
		id: 'instance.settings.tabs.synced-options.game-settings.disabled-in-app',
		defaultMessage: 'Game settings syncing is turned off in app settings.',
	},
	editGameSettings: {
		id: 'app.settings.synced-options.game-settings.button',
		defaultMessage: 'Edit game settings',
	},
	noGameOptionsToEdit: {
		id: 'app.settings.synced-options.game-settings.no-options-to-edit',
		defaultMessage: "You haven't got any options yet to edit",
	},
	multiplayerServers: {
		id: 'instance.settings.tabs.synced-options.sync-multiplayer-servers',
		defaultMessage: 'Sync multiplayer servers',
	},
	multiplayerServersDescription: {
		id: 'instance.settings.tabs.synced-options.sync-multiplayer-servers.description',
		defaultMessage: 'Use your synced server list in this instance.',
	},
	multiplayerServersListName: {
		id: 'instance.settings.tabs.synced-options.list.multiplayer-servers',
		defaultMessage: 'multiplayer servers',
	},
	multiplayerServersDisabled: {
		id: 'instance.settings.tabs.synced-options.multiplayer-servers.disabled-in-app',
		defaultMessage: 'Multiplayer server syncing is turned off in app settings.',
	},
	resourcePacks: {
		id: 'instance.settings.tabs.synced-options.sync-resource-packs',
		defaultMessage: 'Sync resource packs',
	},
	resourcePacksDescription: {
		id: 'instance.settings.tabs.synced-options.sync-resource-packs.description',
		defaultMessage: 'Use your synced resource packs in this instance.',
	},
	resourcePacksListName: {
		id: 'instance.settings.tabs.synced-options.list.resource-packs',
		defaultMessage: 'resource packs',
	},
	resourcePacksDisabled: {
		id: 'instance.settings.synced-options.resource-packs.disabled',
		defaultMessage: 'Resource pack syncing is turned off in app settings.',
	},
	dataPacks: {
		id: 'instance.settings.tabs.synced-options.sync-data-packs',
		defaultMessage: 'Sync data packs',
	},
	dataPacksDescription: {
		id: 'instance.settings.tabs.synced-options.sync-data-packs.description',
		defaultMessage: 'Use your synced data packs in this instance.',
	},
	dataPacksListName: {
		id: 'instance.settings.tabs.synced-options.list.data-packs',
		defaultMessage: 'data packs',
	},
	dataPacksDisabled: {
		id: 'instance.settings.synced-options.data-packs.disabled',
		defaultMessage: 'Data pack syncing is turned off in app settings.',
	},
	commandHistory: {
		id: 'instance.settings.tabs.synced-options.sync-command-history',
		defaultMessage: 'Sync command history',
	},
	commandHistoryDescription: {
		id: 'instance.settings.tabs.synced-options.sync-command-history.description',
		defaultMessage: 'Use your synced command history in this instance.',
	},
	commandHistoryListName: {
		id: 'instance.settings.tabs.synced-options.list.command-history',
		defaultMessage: 'command history',
	},
	commandHistoryDisabled: {
		id: 'instance.settings.tabs.synced-options.command-history.disabled-in-app',
		defaultMessage: 'Command history syncing is turned off in app settings.',
	},
	creativeHotbars: {
		id: 'instance.settings.tabs.synced-options.sync-creative-hotbars',
		defaultMessage: 'Sync saved creative hotbars',
	},
	creativeHotbarsDescription: {
		id: 'instance.settings.tabs.synced-options.sync-creative-hotbars.description',
		defaultMessage: 'Use your synced creative hotbars in this instance.',
	},
	creativeHotbarsListName: {
		id: 'instance.settings.tabs.synced-options.list.creative-hotbars',
		defaultMessage: 'saved creative hotbars',
	},
	creativeHotbarsDisabled: {
		id: 'instance.settings.tabs.synced-options.creative-hotbars.disabled-in-app',
		defaultMessage: 'Saved creative hotbar syncing is turned off in app settings.',
	},
	resyncTitle: {
		id: 'instance.settings.tabs.synced-options.resync.title',
		defaultMessage: 'Resync this instance?',
	},
	resyncWarningHeader: {
		id: 'instance.settings.tabs.synced-options.resync.warning-header',
		defaultMessage: "This instance's synced data will be replaced",
	},
	resyncWarningBody: {
		id: 'instance.settings.tabs.synced-options.resync.warning-body',
		defaultMessage:
			'It will go back to using your synced {list}, and any changes made in this instance since it stopped syncing will be overwritten.',
	},
	resyncButton: {
		id: 'instance.settings.tabs.synced-options.resync.button',
		defaultMessage: 'Resync',
	},
	hotbarConflictTitle: {
		id: 'instance.settings.tabs.synced-options.hotbars-conflict.title',
		defaultMessage: 'Choose creative hotbars',
	},
	hotbarConflictDescription: {
		id: 'instance.settings.tabs.synced-options.hotbars-conflict.description',
		defaultMessage:
			'{instance} and your synced version have different creative hotbars. Choose which one to use across your instances.',
	},
	hotbarBackupDescription: {
		id: 'instance.settings.tabs.synced-options.hotbars-conflict.backup-description',
		defaultMessage: 'The version being replaced will be backed up before anything changes.',
	},
	useSyncedHotbars: {
		id: 'instance.settings.tabs.synced-options.hotbars-conflict.use-synced',
		defaultMessage: 'Use synced',
	},
	useInstanceHotbars: {
		id: 'instance.settings.tabs.synced-options.hotbars-conflict.use-instance',
		defaultMessage: 'Overwrite others',
	},
})

type InstanceSyncedOption = Exclude<SyncedOption, 'screenshots'>

const rows: Array<{
	option: InstanceSyncedOption
	title: MessageDescriptor
	description: MessageDescriptor
	listName: MessageDescriptor
	globalDisabled: MessageDescriptor
}> = [
	{
		option: 'game_options',
		title: messages.gameSettings,
		description: messages.gameSettingsDescription,
		listName: messages.gameSettingsListName,
		globalDisabled: messages.gameSettingsDisabled,
	},
	{
		option: 'multiplayer_servers',
		title: messages.multiplayerServers,
		description: messages.multiplayerServersDescription,
		listName: messages.multiplayerServersListName,
		globalDisabled: messages.multiplayerServersDisabled,
	},
	{
		option: 'resource_packs',
		title: messages.resourcePacks,
		description: messages.resourcePacksDescription,
		listName: messages.resourcePacksListName,
		globalDisabled: messages.resourcePacksDisabled,
	},
	{
		option: 'data_packs',
		title: messages.dataPacks,
		description: messages.dataPacksDescription,
		listName: messages.dataPacksListName,
		globalDisabled: messages.dataPacksDisabled,
	},
	{
		option: 'command_history',
		title: messages.commandHistory,
		description: messages.commandHistoryDescription,
		listName: messages.commandHistoryListName,
		globalDisabled: messages.commandHistoryDisabled,
	},
	{
		option: 'creative_hotbars',
		title: messages.creativeHotbars,
		description: messages.creativeHotbarsDescription,
		listName: messages.creativeHotbarsListName,
		globalDisabled: messages.creativeHotbarsDisabled,
	},
]

const availableRows = rows.filter((row) => isSyncedOptionAvailable(row.option))

const overviewQuery = useQuery(
	computed(() => ({
		networkMode: 'always' as const,
		queryKey: syncedOptionsKeys.instance(instance.value.id),
		queryFn: () => get_synced_options_overview(instance.value.id),
	})),
)
const gameOptionSourcesQuery = useQuery(gameOptionsSyncSourcesQueryOptions())

const capabilities = computed(
	() =>
		new Map(
			overviewQuery.data.value?.capabilities.map((capability) => [capability.option, capability]) ??
				[],
		),
)
const gameSettingsModal = ref<InstanceType<typeof GameSettingsModal> | null>(null)
const resyncModal = ref<InstanceType<typeof NewModal> | null>(null)
const hotbarResolutionModal = ref<InstanceType<typeof NewModal> | null>(null)
const previewingOption = ref<InstanceSyncedOption | null>(null)
const previewSynced = ref<Partial<Record<InstanceSyncedOption, boolean>>>({})
const pinnedCustom = ref(false)
const pendingResync = ref<InstanceSyncedOption[] | null>(null)
const resyncing = ref(false)

const hasGameOptionsToEdit = computed(() =>
	(gameOptionSourcesQuery.data.value ?? []).some(
		(source) => source.eligible && source.source_id === instance.value.id,
	),
)
const gameSettingsTooltip = computed(() =>
	!gameOptionSourcesQuery.isPending.value && !hasGameOptionsToEdit.value
		? formatMessage(messages.noGameOptionsToEdit)
		: formatMessage(messages.editGameSettings),
)

const busy = computed(
	() => previewingOption.value !== null || mutation.isPending.value || resyncing.value,
)

function disabledReason(option: InstanceSyncedOption): string | undefined {
	if (overviewQuery.data.value?.global_options[option] === false) {
		const row = rows.find((candidate) => candidate.option === option)
		return row ? formatMessage(row.globalDisabled) : undefined
	}
	return capabilities.value.get(option)?.disabled_reason ?? undefined
}

function synced(option: InstanceSyncedOption): boolean {
	const preview = previewSynced.value[option]
	if (preview !== undefined) return preview

	return (
		overviewQuery.data.value?.global_options[option] === true &&
		instance.value.synced_options[option]
	)
}

function setPreviewSynced(option: InstanceSyncedOption, value?: boolean) {
	if (value === undefined) {
		const { [option]: _, ...next } = previewSynced.value
		previewSynced.value = next
	} else {
		previewSynced.value = { ...previewSynced.value, [option]: value }
	}
}

const unsyncedOptions = computed(() =>
	overviewQuery.data.value
		? availableRows
				.map((row) => row.option)
				.filter((option) => !disabledReason(option) && !instance.value.synced_options[option])
		: [],
)

const syncingOffInApp = computed(
	() =>
		!!overviewQuery.data.value && availableRows.every((row) => !!disabledReason(row.option)),
)

const source = computed<SettingsSource>({
	get: () => (pinnedCustom.value || unsyncedOptions.value.length > 0 ? 'custom' : 'app'),
	set: (next) => {
		if (next === 'custom') {
			pinnedCustom.value = true
		} else {
			void requestResync()
		}
	},
})

const resyncList = computed(() =>
	new Intl.ListFormat(locale.value, { style: 'long', type: 'conjunction' }).format(
		(pendingResync.value ?? []).flatMap((option) => {
			const row = rows.find((candidate) => candidate.option === option)
			return row ? [formatMessage(row.listName)] : []
		}),
	),
)

function openGameSettings(): void {
	if (!hasGameOptionsToEdit.value || gameOptionSourcesQuery.isPending.value) return
	gameSettingsModal.value?.show()
}

async function handleGameSettingsSaved(): Promise<void> {
	await Promise.all([
		queryClient.invalidateQueries({ queryKey: instanceKeys.all }),
		queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.instanceAll }),
		queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.initialized }),
		queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.gameSources }),
	])
}

type SyncedOptionMutationVariables = {
	option: InstanceSyncedOption
	enabled: boolean
	resolution?: SyncedOptionJoinResolution
}

const mutationKey = syncedOptionsKeys.instanceSet(instance.value.id)
const mutation = useMutation({
	networkMode: 'always' as const,
	mutationKey,
	mutationFn: ({ option, enabled, resolution }: SyncedOptionMutationVariables) =>
		set_synced_option(instance.value.id, option, enabled, resolution),
	onMutate: async ({ option, enabled }) => {
		const instanceId = instance.value.id
		const detailKey = instanceKeys.detail(instanceId)
		const listKey = instanceKeys.list()
		await Promise.all([
			queryClient.cancelQueries({ queryKey: detailKey }),
			queryClient.cancelQueries({ queryKey: listKey }),
		])

		const previousEnabled = instance.value.synced_options[option]
		const applyOption = (current: GameInstance): GameInstance => ({
			...current,
			synced_options: {
				...current.synced_options,
				[option]: enabled,
			},
		})

		queryClient.setQueryData<GameInstance>(detailKey, (current) =>
			applyOption(current ?? instance.value),
		)
		queryClient.setQueryData<GameInstance[]>(listKey, (instances) =>
			instances?.map((candidate) =>
				candidate.id === instanceId ? applyOption(candidate) : candidate,
			),
		)
		setPreviewSynced(option)

		return { instanceId, previousEnabled }
	},
	onSuccess: () => {
		hotbarResolutionModal.value?.hide()
	},
	onError: (error, { option }, context) => {
		if (context) {
			const rollbackOption = (current: GameInstance): GameInstance => ({
				...current,
				synced_options: {
					...current.synced_options,
					[option]: context.previousEnabled,
				},
			})
			queryClient.setQueryData<GameInstance>(instanceKeys.detail(context.instanceId), (current) =>
				current ? rollbackOption(current) : current,
			)
			queryClient.setQueryData<GameInstance[]>(instanceKeys.list(), (instances) =>
				instances?.map((candidate) =>
					candidate.id === context.instanceId ? rollbackOption(candidate) : candidate,
				),
			)
		}
		setPreviewSynced(option)
		handleError(error)
	},
	onSettled: async (_data, _error, variables) => {
		if (variables.option === 'game_options') {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: syncedOptionsKeys.gameSources }),
				queryClient.invalidateQueries({ queryKey: gameSettingsKeys.synced }),
			])
		}
		if (variables.option === 'multiplayer_servers') {
			await queryClient.invalidateQueries({
				queryKey: worldKeys.instance(instance.value.id),
			})
		}
		if (queryClient.isMutating({ mutationKey }) === 1) {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: instanceKeys.detail(instance.value.id) }),
				queryClient.invalidateQueries({ queryKey: instanceKeys.list() }),
				queryClient.invalidateQueries({
					queryKey: syncedOptionsKeys.instance(instance.value.id),
				}),
			])
		}
	},
})

async function hotbarsNeedResolution(): Promise<boolean | undefined> {
	previewingOption.value = 'creative_hotbars'
	try {
		const preview = await get_synced_option_join_preview(instance.value.id, 'creative_hotbars')
		return preview.action === 'requires_resolution'
	} catch (error) {
		handleError(error)
		return undefined
	} finally {
		previewingOption.value = null
	}
}

async function setSynced(option: InstanceSyncedOption, nextSynced: boolean) {
	if (
		!isSyncedOptionAvailable(option) ||
		!overviewQuery.data.value ||
		disabledReason(option) ||
		busy.value
	) {
		return
	}
	if (!nextSynced || option !== 'creative_hotbars') {
		mutation.mutate({ option, enabled: nextSynced })
		return
	}

	setPreviewSynced(option, true)
	const needsResolution = await hotbarsNeedResolution()
	if (needsResolution === undefined) {
		setPreviewSynced(option)
	} else if (needsResolution) {
		hotbarResolutionModal.value?.show()
	} else {
		mutation.mutate({ option, enabled: true })
	}
}

async function requestResync() {
	if (busy.value) return
	const options = unsyncedOptions.value
	if (options.length === 0) {
		pinnedCustom.value = false
		return
	}

	if (options.includes('creative_hotbars')) {
		const needsResolution = await hotbarsNeedResolution()
		if (needsResolution === undefined) return
		if (needsResolution) {
			pendingResync.value = options
			hotbarResolutionModal.value?.show()
			return
		}
	}

	pendingResync.value = options
	resyncModal.value?.show()
}

async function resync(resolution?: SyncedOptionJoinResolution) {
	const options = pendingResync.value
	if (!options) return

	resyncing.value = true
	try {
		for (const option of options) {
			await mutation.mutateAsync({
				option,
				enabled: true,
				resolution: option === 'creative_hotbars' ? resolution : undefined,
			})
		}
		pinnedCustom.value = false
	} catch {
		return
	} finally {
		resyncing.value = false
		pendingResync.value = null
		resyncModal.value?.hide()
		hotbarResolutionModal.value?.hide()
	}
}

function cancelHotbarResolution() {
	hotbarResolutionModal.value?.hide()
}

function onHotbarResolutionHide() {
	if (resyncing.value) return
	setPreviewSynced('creative_hotbars')
	pendingResync.value = null
}

function onResyncHide() {
	if (resyncing.value) return
	pendingResync.value = null
}

function resolveHotbars(resolution: SyncedOptionJoinResolution) {
	if (pendingResync.value) {
		void resync(resolution)
		return
	}
	mutation.mutate({
		option: 'creative_hotbars',
		enabled: true,
		resolution,
	})
}
</script>

<template>
	<div class="flex flex-col gap-6">
		<GameSettingsModal
			ref="gameSettingsModal"
			:instance-id="instance.id"
			@saved="handleGameSettingsSaved"
		/>

		<NewModal
			ref="resyncModal"
			:header="formatMessage(messages.resyncTitle)"
			fade="warning"
			max-width="500px"
			@hide="onResyncHide"
		>
			<Admonition
				class="shadow-none"
				type="warning"
				:header="formatMessage(messages.resyncWarningHeader)"
			>
				{{ formatMessage(messages.resyncWarningBody, { list: resyncList }) }}
			</Admonition>
			<template #actions>
				<div class="flex flex-wrap justify-end gap-2">
					<Button type="outlined" :disabled="resyncing" @click="resyncModal?.hide()">
						<XIcon aria-hidden="true" />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button type="colored" color="orange" :disabled="resyncing" @click="resync()">
						<RotateClockwiseIcon aria-hidden="true" />
						{{ formatMessage(messages.resyncButton) }}
					</Button>
				</div>
			</template>
		</NewModal>

		<NewModal
			ref="hotbarResolutionModal"
			:header="formatMessage(messages.hotbarConflictTitle)"
			fade="warning"
			max-width="560px"
			@hide="onHotbarResolutionHide"
		>
			<div class="flex flex-col gap-3 text-primary">
				<p class="m-0">
					{{
						formatMessage(messages.hotbarConflictDescription, {
							instance: instance.name,
						})
					}}
				</p>
				<p class="m-0 text-secondary">
					{{ formatMessage(messages.hotbarBackupDescription) }}
				</p>
			</div>
			<template #actions>
				<div class="flex flex-wrap justify-end gap-2">
					<Button type="outlined" :disabled="busy" @click="cancelHotbarResolution">
						<XIcon aria-hidden="true" />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button
						type="colored"
						color="orange"
						:disabled="busy"
						@click="resolveHotbars('use_instance')"
					>
						<EditIcon aria-hidden="true" />
						{{ formatMessage(messages.useInstanceHotbars) }}
					</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="busy"
						@click="resolveHotbars('use_synced')"
					>
						<RotateCounterClockwiseIcon aria-hidden="true" />
						{{ formatMessage(messages.useSyncedHotbars) }}
					</Button>
				</div>
			</template>
		</NewModal>

		<SettingsSourceHeader
			v-model="source"
			:title="formatMessage(messages.heading)"
			:description="syncingOffInApp ? formatMessage(messages.syncingOffInApp) : undefined"
			:customize-disabled="syncingOffInApp || !overviewQuery.data.value"
			:open-app-settings="openSyncedOptions"
		/>

		<div
			class="flex flex-col gap-4 transition-opacity"
			:class="{ 'opacity-60': source === 'app' }"
			:inert="source === 'app'"
		>
			<div
				v-for="row in availableRows"
				:key="row.option"
				class="flex items-center justify-between gap-6"
			>
				<div class="flex min-w-0 flex-col gap-1">
					<h2 class="m-0 text-lg font-semibold text-contrast">
						{{ formatMessage(row.title) }}
					</h2>
					<p class="m-0 text-secondary">
						{{ formatMessage(row.description) }}
					</p>
				</div>
				<div class="flex shrink-0 items-center gap-2">
					<span
						v-if="row.option === 'game_options' && !synced('game_options')"
						v-tooltip="gameSettingsTooltip"
						class="flex"
					>
						<IconButton
							type="outlined"
							circular
							:disabled="busy || gameOptionSourcesQuery.isPending.value || !hasGameOptionsToEdit"
							:label="formatMessage(messages.editGameSettings)"
							@click="openGameSettings"
						>
							<EditIcon />
						</IconButton>
					</span>
					<span v-tooltip="disabledReason(row.option)" class="flex">
						<Toggle
							:id="`sync-${row.option}`"
							:aria-label="formatMessage(row.title)"
							:model-value="synced(row.option)"
							:disabled="busy || !overviewQuery.data.value || !!disabledReason(row.option)"
							@update:model-value="(value) => setSynced(row.option, value)"
						/>
					</span>
				</div>
			</div>
		</div>
	</div>
</template>
