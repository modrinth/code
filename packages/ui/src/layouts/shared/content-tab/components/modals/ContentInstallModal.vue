<template>
	<NewModal
		ref="modal"
		no-padding
		scrollable
		:actions-divider="tab === 'existing'"
		max-width="560px"
		width="560px"
		:on-hide="handleHide"
	>
		<template #title>
			<span class="text-2xl font-semibold text-contrast">
				{{ formatMessage(messages.header) }}
			</span>
		</template>

		<div
			v-if="projectInfo"
			class="flex items-center gap-2.5 rounded-[20px] bg-surface-2 mx-6 mt-6 p-3"
		>
			<AutoLink :to="projectInfo.link" class="shrink-0">
				<div class="size-14 shrink-0 overflow-hidden rounded-2xl border border-surface-5">
					<Avatar
						v-if="projectInfo.iconUrl"
						:src="projectInfo.iconUrl"
						:alt="projectInfo.title"
						size="100%"
						no-shadow
					/>
				</div>
			</AutoLink>
			<div class="flex flex-col gap-1">
				<AutoLink :to="projectInfo.link" class="font-semibold text-contrast hover:underline">
					{{ projectInfo.title }}
				</AutoLink>
				<div v-if="projectInfo.owner" class="flex items-center gap-2 text-sm text-secondary">
					<AutoLink
						:to="projectInfo.owner.link"
						class="flex items-center gap-1.5 text-inherit no-underline hover:underline"
					>
						<Avatar
							:src="projectInfo.owner.iconUrl"
							:alt="projectInfo.owner.name"
							size="1.25rem"
							:circle="projectInfo.owner.circle"
							no-shadow
						/>
						<span class="font-medium">{{ projectInfo.owner.name }}</span>
					</AutoLink>
				</div>
			</div>
		</div>

		<div class="flex flex-col gap-2.5 p-6">
			<span class="font-semibold text-contrast">
				{{ formatMessage(messages.instanceType) }}
			</span>
			<SegmentedControl v-model="tab" :items="tabs" :format-label="formatTabLabel" />
		</div>

		<div class="h-px bg-divider" />

		<!-- Existing instance tab -->
		<div
			v-if="tab === 'existing'"
			class="flex flex-col gap-3 bg-surface-2 py-4"
			style="height: 400px; overflow-y: auto"
		>
			<div class="flex items-start gap-3 px-6">
				<Input
					v-model="searchFilter"
					:icon="SearchIcon"
					:placeholder="formatMessage(messages.searchPlaceholder)"
					class="flex-1"
				/>
				<IconButton
					v-tooltip="
						formatMessage(hideUninstallable ? messages.showUnavailable : messages.hideUnavailable)
					"
					type="outlined"
					:label="
						formatMessage(hideUninstallable ? messages.showUnavailable : messages.hideUnavailable)
					"
					@click="hideUninstallable = !hideUninstallable"
				>
					<EyeOffIcon v-if="hideUninstallable" />
					<EyeIcon v-else />
				</IconButton>
			</div>

			<div v-if="loading" class="flex items-center justify-center py-12">
				<LoadingIndicator />
			</div>
			<div
				v-else-if="filteredInstances.length === 0"
				class="flex items-center justify-center py-12 text-secondary"
			>
				{{ formatMessage(messages.noInstances) }}
			</div>
			<div v-else class="flex flex-col gap-1">
				<div
					v-for="inst in filteredInstances"
					:key="inst.id"
					class="flex items-center justify-between px-6 py-1.5"
					:class="inst.installed ? 'opacity-60' : 'hover:bg-surface-3'"
				>
					<button
						v-tooltip="!inst.compatible ? formatMessage(messages.incompatibleTooltip) : undefined"
						class="flex min-w-0 cursor-pointer items-center gap-2.5 overflow-hidden border-0 bg-transparent p-0 text-left"
						@click="emit('navigate', inst)"
					>
						<Avatar
							:src="inst.iconUrl ?? undefined"
							size="2rem"
							rounded="md"
							pad-transparent-corners
						/>
						<span class="truncate font-semibold text-contrast hover:underline">{{
							inst.name
						}}</span>
					</button>
					<Button v-if="inst.installed" disabled>
						<CheckIcon />
						{{ formatMessage(messages.installedBadge) }}
					</Button>
					<Button
						v-else
						v-tooltip="!inst.compatible ? formatMessage(messages.incompatibleTooltip) : undefined"
						:type="inst.compatible ? 'base' : 'outlined'"
						:class="
							inst.compatible
								? undefined
								: '!text-orange [&>svg]:!text-orange !shadow-[inset_0_0_0_1px_var(--color-orange)]'
						"
						:disabled="inst.installing"
						@click="emit('install', inst)"
					>
						<TriangleAlertIcon v-if="!inst.compatible" />
						{{
							inst.installing
								? formatMessage(commonMessages.installingLabel)
								: formatMessage(messages.installButton)
						}}
					</Button>
				</div>
			</div>
		</div>

		<!-- New instance tab -->
		<div v-else class="flex flex-col gap-6 p-6">
			<div class="flex items-center gap-2.5">
				<div class="group relative size-[7.75rem] shrink-0">
					<Avatar
						:src="iconPreviewUrl ?? undefined"
						size="100%"
						no-shadow
						pad-transparent-corners
					/>
					<div
						v-if="iconPreviewUrl"
						class="pointer-events-none absolute right-1.5 top-1.5 opacity-0 transition-opacity group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100"
					>
						<Button
							size="sm"
							class="!p-2"
							:aria-label="formatMessage(commonMessages.removeImageButton)"
							@click="removeIcon"
						>
							<XIcon />
						</Button>
					</div>
				</div>
				<div class="flex flex-col gap-1.5">
					<Button type="outlined" @click="selectIcon">
						<UploadIcon />
						{{ formatMessage(messages.selectIcon) }}
					</Button>
					<Button
						v-if="props.randomizeIcon"
						type="outlined"
						:disabled="randomizing"
						class="disabled:!cursor-default"
						@click="randomizeInstanceIcon"
					>
						<SpinnerIcon v-if="randomizing" class="animate-spin" />
						<RefreshCwIcon v-else />
						{{ formatMessage(messages.randomizeIcon) }}
					</Button>
					<Button v-if="props.customizeIcon" type="outlined" @click="props.customizeIcon?.()">
						<PaletteIcon />
						{{ formatMessage(messages.customizeIcon) }}
					</Button>
				</div>
			</div>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">
					{{ formatMessage(messages.nameLabel) }}
				</span>
				<Input v-model="instanceName" :placeholder="formatMessage(messages.namePlaceholder)" />
			</div>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">
					{{ formatMessage(messages.loaderLabel) }}
				</span>
				<SegmentedControl
					v-model="selectedLoader"
					:items="loaders"
					:disabled-items="unsupportedLoaders"
					:disabled-tooltip="formatMessage(messages.unsupportedLoaderTooltip)"
					:format-label="formatLoaderLabel"
				/>
			</div>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">
					{{ formatMessage(commonMessages.gameVersionLabel) }}
				</span>
				<Combobox
					v-model="selectedGameVersion"
					class="max-w-72"
					:options="gameVersionOptions"
					:no-options-message="formatMessage(messages.noVersionsAvailable)"
					searchable
					sync-with-selection
					:placeholder="formatMessage(messages.gameVersionPlaceholder)"
					:search-placeholder="formatMessage(messages.gameVersionSearchPlaceholder)"
				>
					<template v-if="hasReleaseData" #dropdown-footer>
						<button
							class="flex w-full cursor-pointer items-center justify-center gap-1.5 border-0 border-t border-surface-5 bg-transparent py-3 text-center text-sm font-semibold text-secondary transition-colors hover:text-contrast"
							@mousedown.prevent
							@click="showSnapshots = !showSnapshots"
						>
							<EyeOffIcon v-if="showSnapshots" class="size-4" />
							<EyeIcon v-else class="size-4" />
							{{
								showSnapshots
									? formatMessage(commonMessages.hideSnapshotsButton)
									: formatMessage(commonMessages.showAllVersionsButton)
							}}
						</button>
					</template>
				</Combobox>
			</div>
		</div>

		<template #actions>
			<div v-if="tab === 'existing'" class="flex items-center justify-between px-4 py-1">
				<div class="flex items-center gap-1.5">
					<BoxIcon class="size-5" />
					<span>
						{{ formatMessage(messages.compatibleCount, { count: compatibleCount }) }}
					</span>
				</div>
				<Button type="outlined" @click="modal?.hide()">
					<XIcon />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
			</div>

			<div v-else class="flex items-center justify-end gap-2">
				<Button type="outlined" @click="modal?.hide()">
					<XIcon />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="!instanceName"
					@click="handleCreateAndInstall"
				>
					<DownloadIcon />
					{{ formatMessage(messages.installButton) }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import {
	BoxIcon,
	CheckIcon,
	DownloadIcon,
	EyeIcon,
	EyeOffIcon,
	PaletteIcon,
	RefreshCwIcon,
	SearchIcon,
	SpinnerIcon,
	TriangleAlertIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import { computed, ref, watch } from 'vue'

import AutoLink from '#ui/components/base/AutoLink.vue'
import Avatar from '#ui/components/base/Avatar.vue'
import { Button, IconButton } from '#ui/components/base/buttons'
import Combobox, { type ComboboxOption } from '#ui/components/base/Combobox.vue'
import Input from '#ui/components/base/inputs/Input.vue'
import LoadingIndicator from '#ui/components/base/LoadingIndicator.vue'
import SegmentedControl from '#ui/components/base/tabs/SegmentedControl.vue'
import NewModal from '#ui/components/modal/NewModal.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { injectFilePicker } from '#ui/providers'
import { commonMessages } from '#ui/utils/common-messages'
import { formatLoaderLabel } from '#ui/utils/loaders'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'instances.content-install.header',
		defaultMessage: 'Install project',
	},
	instanceType: {
		id: 'instances.content-install.instance-type',
		defaultMessage: 'Instance type',
	},
	existingTab: {
		id: 'instances.content-install.existing-tab',
		defaultMessage: 'Existing instance',
	},
	newTab: {
		id: 'instances.content-install.new-tab',
		defaultMessage: 'New instance',
	},
	searchPlaceholder: {
		id: 'instances.content-install.search-placeholder',
		defaultMessage: 'Search instance',
	},
	showUnavailable: {
		id: 'instances.content-install.show-unavailable',
		defaultMessage: 'Show unavailable',
	},
	hideUnavailable: {
		id: 'instances.content-install.hide-unavailable',
		defaultMessage: 'Hide unavailable',
	},
	installedBadge: {
		id: 'instances.content-install.installed-badge',
		defaultMessage: 'Installed',
	},
	installButton: {
		id: 'instances.content-install.install-button',
		defaultMessage: 'Install',
	},
	incompatibleTooltip: {
		id: 'instances.content-install.incompatible-tooltip',
		defaultMessage:
			'This instance uses a different loader or game version than this project supports.',
	},
	selectIcon: {
		id: 'creation-flow.modal.custom-setup.icon.select',
		defaultMessage: 'Upload',
	},
	randomizeIcon: {
		id: 'creation-flow.modal.custom-setup.icon.randomize',
		defaultMessage: 'Randomize',
	},
	customizeIcon: {
		id: 'creation-flow.modal.custom-setup.icon.customize',
		defaultMessage: 'Customize',
	},
	nameLabel: {
		id: 'instances.content-install.name-label',
		defaultMessage: 'Name',
	},
	namePlaceholder: {
		id: 'instances.content-install.name-placeholder',
		defaultMessage: 'Enter instance name',
	},
	loaderLabel: {
		id: 'instances.content-install.loader-label',
		defaultMessage: 'Loader',
	},
	unsupportedLoaderTooltip: {
		id: 'instances.content-install.unsupported-loader-tooltip',
		defaultMessage: 'This project does not support this loader.',
	},
	gameVersionPlaceholder: {
		id: 'instances.content-install.game-version-placeholder',
		defaultMessage: 'Select game version',
	},
	gameVersionSearchPlaceholder: {
		id: 'instances.content-install.game-version-search-placeholder',
		defaultMessage: 'Search game version...',
	},
	noVersionsAvailable: {
		id: 'instances.content-install.no-versions-available',
		defaultMessage: 'No versions available',
	},
	compatibleCount: {
		id: 'instances.content-install.compatible-count',
		defaultMessage: '{count} compatible {count, plural, one {instance} other {instances}}',
	},
	noInstances: {
		id: 'instances.content-install.no-instances',
		defaultMessage: 'No compatible instances found',
	},
})

export interface ContentInstallInstance {
	id: string
	name: string
	iconUrl?: string | null
	installed: boolean
	compatible: boolean
	installing?: boolean
}

export interface ContentInstallProjectOwner {
	name: string
	iconUrl?: string
	circle?: boolean
	link: string | (() => void)
}

export interface ContentInstallProjectInfo {
	title: string
	iconUrl?: string | null
	link: string
	owner?: ContentInstallProjectOwner | null
}

const props = defineProps<{
	instances: ContentInstallInstance[]
	loaders: string[]
	compatibleLoaders: string[]
	gameVersions: string[]
	releaseGameVersions?: Set<string>
	loading?: boolean
	defaultTab?: 'existing' | 'new'
	preferredLoader?: string | null
	preferredGameVersion?: string | null
	projectInfo?: ContentInstallProjectInfo | null
	randomizeIcon?: () => Promise<{ path: string; previewUrl: string } | null>
	customizeIcon?: () => void
}>()

const emit = defineEmits<{
	install: [instance: ContentInstallInstance]
	'create-and-install': [
		data: {
			name: string
			iconPath: string | null
			iconPreviewUrl: string | null
			loader: string
			gameVersion: string
		},
	]
	navigate: [instance: ContentInstallInstance]
	cancel: []
}>()

const modal = ref<InstanceType<typeof NewModal>>()

type Tab = 'existing' | 'new'
const tabs = computed<Tab[]>(() =>
	props.compatibleLoaders.length > 0 ? ['existing', 'new'] : ['existing'],
)
const tab = ref<Tab>('existing')

const tabLabels: Record<Tab, () => string> = {
	existing: () => formatMessage(messages.existingTab),
	new: () => formatMessage(messages.newTab),
}
const formatTabLabel = (item: Tab) => tabLabels[item]()

const searchFilter = ref('')
const hideUninstallable = ref(true)

const filteredInstances = computed(() => {
	let list = props.instances
	if (hideUninstallable.value) list = list.filter((i) => i.compatible && !i.installed)
	if (searchFilter.value) {
		const query = searchFilter.value.toLowerCase()
		list = list.filter((i) => i.name.toLowerCase().includes(query))
	}
	const score = (i: ContentInstallInstance) => (!i.compatible ? 2 : i.installed ? 1 : 0)
	return list.slice().sort((a, b) => {
		const diff = score(a) - score(b)
		if (diff !== 0) return diff
		return a.name.localeCompare(b.name)
	})
})

const compatibleCount = computed(() => props.instances.filter((i) => i.compatible).length)

const unsupportedLoaders = computed(() =>
	props.loaders.filter((loader) => !props.compatibleLoaders.includes(loader)),
)

const instanceName = ref('')
const selectedLoader = ref<string | null>(null)
const selectedGameVersion = ref<string | null>(null)
const iconPath = ref<string | null>(null)
const iconPreviewUrl = ref<string | null>(null)
const randomizing = ref(false)
const showSnapshots = ref(false)

const hasReleaseData = computed(
	() => props.releaseGameVersions && props.releaseGameVersions.size > 0,
)

const gameVersionOptions = computed<ComboboxOption<string>[]>(() => {
	const versions =
		showSnapshots.value || !hasReleaseData.value
			? props.gameVersions
			: props.gameVersions.filter((v) => props.releaseGameVersions!.has(v))
	return versions.map((v) => ({ value: v, label: v }))
})

const filePicker = injectFilePicker(null)

async function selectIcon() {
	if (!filePicker) return
	const picked = await filePicker.pickImage()
	if (picked) {
		iconPath.value = picked.path ?? null
		iconPreviewUrl.value = picked.previewUrl
	}
}

function removeIcon() {
	iconPath.value = null
	iconPreviewUrl.value = null
}

async function randomizeInstanceIcon() {
	if (!props.randomizeIcon || randomizing.value) return

	randomizing.value = true
	try {
		const generated = await props.randomizeIcon()
		if (!generated) return
		iconPath.value = generated.path
		iconPreviewUrl.value = generated.previewUrl
	} finally {
		randomizing.value = false
	}
}

function resetState() {
	tab.value = props.defaultTab ?? 'existing'
	searchFilter.value = ''
	hideUninstallable.value = false
	instanceName.value = `New instance (${props.instances.length + 1})`
	iconPath.value = null
	iconPreviewUrl.value = null
	void randomizeInstanceIcon()
	selectedLoader.value = props.preferredLoader ?? props.compatibleLoaders[0] ?? null

	const preferred = props.preferredGameVersion
	const isSnapshot = preferred && hasReleaseData.value && !props.releaseGameVersions!.has(preferred)
	showSnapshots.value = !!isSnapshot

	const defaultVersion = hasReleaseData.value
		? (props.gameVersions.find((v) => props.releaseGameVersions!.has(v)) ??
			props.gameVersions[0] ??
			null)
		: (props.gameVersions[0] ?? null)
	selectedGameVersion.value = preferred ?? defaultVersion
}

watch(
	() => props.loading,
	(loading, wasLoading) => {
		if (wasLoading && !loading) {
			tab.value = props.defaultTab ?? 'existing'
		}
	},
)

function handleHide() {
	emit('cancel')
}

function show() {
	resetState()
	modal.value?.show()
}

function hide() {
	modal.value?.hide()
}

function setIcon(path: string, previewUrl: string) {
	iconPath.value = path
	iconPreviewUrl.value = previewUrl
}

function handleCreateAndInstall() {
	if (!instanceName.value || !selectedLoader.value || !selectedGameVersion.value) return
	emit('create-and-install', {
		name: instanceName.value,
		iconPath: iconPath.value,
		iconPreviewUrl: iconPreviewUrl.value,
		loader: selectedLoader.value,
		gameVersion: selectedGameVersion.value,
	})
	hide()
}

defineExpose({ show, hide, setIcon })
</script>
