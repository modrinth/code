<template>
	<NewModal
		ref="modal"
		:header="
			reportMode
				? formatMessage(messages.reportSharedInstance)
				: queueProgress
					? formatMessage(messages.installToPlayQueue, queueProgress)
					: formatMessage(messages.installToPlay)
		"
		:closable="!submitLoading"
		:on-hide="handleHide"
		:max-width="reportMode ? '816px' : '544px'"
		:width="reportMode ? '816px' : '544px'"
		:no-padding="reportMode"
		:scrollable="reportMode"
	>
		<div v-if="preview" class="flex w-full flex-col gap-6" :class="{ 'p-6 pb-2': reportMode }">
			<Admonition v-if="reportMode" class="shadow-none" type="info">
				<div class="flex flex-col gap-2">
					<p class="m-0">
						<IntlFormatted :message-id="messages.reportDescription">
							<template #rules-link="{ children }">
								<AutoLink class="text-link hover:underline" to="https://modrinth.com/legal/rules">
									<component :is="() => children" />
								</AutoLink>
							</template>
							<template #terms-link="{ children }">
								<AutoLink class="text-link hover:underline" to="https://modrinth.com/legal/terms">
									<component :is="() => children" />
								</AutoLink>
							</template>
						</IntlFormatted>
					</p>
					<ul class="m-0 list-disc pl-5">
						<li>
							<IntlFormatted :message-id="messages.supportAndBugReports">
								<template #support-link="{ children }">
									<AutoLink class="text-link hover:underline" to="https://support.modrinth.com">
										<component :is="() => children" />
									</AutoLink>
								</template>
								<template #github-link="{ children }">
									<AutoLink
										class="text-link hover:underline"
										to="https://github.com/modrinth/code/issues"
									>
										<component :is="() => children" />
									</AutoLink>
								</template>
							</IntlFormatted>
						</li>
						<li>
							<IntlFormatted :message-id="messages.legalClaims">
								<template #copyright-link="{ children }">
									<AutoLink
										class="text-link hover:underline"
										to="https://modrinth.com/legal/copyright"
									>
										<component :is="() => children" />
									</AutoLink>
								</template>
							</IntlFormatted>
						</li>
					</ul>
				</div>
			</Admonition>
			<p v-else-if="isOwner" class="m-0 text-primary">
				{{ formatMessage(messages.ownerInstallNote) }}
			</p>
			<p v-else class="m-0 text-primary">
				<IntlFormatted
					v-if="creator"
					:message-id="messages.inviteWarningWithCreator"
					:values="{ username: creator.username }"
				>
					<template #creator="{ children }">
						<AutoLink :to="creatorProfileLink" class="font-medium text-contrast hover:underline">
							<Avatar
								:src="creator.avatarUrl"
								cache-icon
								:alt="creator.username"
								:tint-by="creator.username"
								size="24px"
								circle
								no-shadow
								class="mr-1 inline-block align-middle"
							/>
							<span><component :is="() => children" /></span>
						</AutoLink>
					</template>
				</IntlFormatted>
				<template v-else>
					{{ formatMessage(messages.inviteWarning) }}
				</template>
			</p>
			<SharedInstanceInstallSummary
				:preview="preview"
				:heading="reportMode ? formatMessage(messages.contentYouAreReporting) : undefined"
				@view-contents="openViewContents"
			/>
			<Transition
				enter-active-class="overflow-hidden transition-all duration-200 ease-out"
				enter-from-class="max-h-0 opacity-0"
				enter-to-class="max-h-[400px] opacity-100"
				leave-active-class="overflow-hidden transition-all duration-200 ease-in"
				leave-from-class="max-h-[400px] opacity-100"
				leave-to-class="max-h-0 opacity-0"
			>
				<div v-if="reportMode" class="flex flex-col gap-6">
					<div class="flex flex-col gap-2.5">
						<span class="font-semibold text-contrast">
							{{ formatMessage(messages.reportReason) }}
						</span>
						<Combobox v-model="reportReason" :options="reportReasonOptions" />
					</div>
					<div class="flex flex-col gap-2.5">
						<span class="font-semibold text-contrast">
							{{ formatMessage(messages.additionalContext) }}
						</span>
						<MarkdownEditor
							v-model="additionalContext"
							:placeholder="formatMessage(messages.additionalContextPlaceholder)"
							:on-image-upload="onImageUpload"
							:min-height="120"
							:max-height="240"
						/>
					</div>
					<div v-if="reportOnly || blockTargetUserId" class="flex flex-col gap-2">
						<Checkbox
							v-if="reportOnly"
							v-model="deleteInstance"
							:label="formatMessage(messages.deleteInstance)"
						/>
						<Checkbox
							v-if="blockTargetUserId"
							v-model="blockUser"
							:label="formatMessage(messages.blockUser)"
						/>
					</div>
				</div>
			</Transition>
			<Admonition
				v-if="!reportMode && showExternalFilesWarning"
				class="shadow-none"
				type="warning"
				:header="formatMessage(messages.unknownFilesWarning)"
			>
				{{ formatMessage(messages.unknownFilesDescription) }}
			</Admonition>

			<div v-if="!reportMode && showExternalFilesWarning" class="relative w-full">
				<div
					ref="externalFileTable"
					class="max-h-[242px] overflow-y-auto rounded-2xl"
					@scroll="checkTableScrollState"
				>
					<Table
						:columns="externalFileColumns"
						:data="externalFileRows"
						row-key="id"
						virtualized
						:virtual-row-height="48"
						class="shadow-none"
					>
						<template #cell-name="{ value }">
							<span class="block truncate" :title="String(value)">{{ value }}</span>
						</template>
					</Table>
				</div>
				<Transition
					enter-active-class="transition-all duration-200 ease-out"
					enter-from-class="opacity-0 max-h-0"
					enter-to-class="opacity-100 max-h-2"
					leave-active-class="transition-all duration-200 ease-in"
					leave-from-class="opacity-100 max-h-2"
					leave-to-class="opacity-0 max-h-0"
				>
					<div
						v-if="showTableTopFade"
						class="pointer-events-none absolute left-0 right-0 top-0 z-10 h-2 bg-gradient-to-b from-bg-raised to-transparent"
					/>
				</Transition>
				<Transition
					enter-active-class="transition-all duration-200 ease-out"
					enter-from-class="opacity-0 max-h-0"
					enter-to-class="opacity-100 max-h-2"
					leave-active-class="transition-all duration-200 ease-in"
					leave-from-class="opacity-100 max-h-2"
					leave-to-class="opacity-0 max-h-0"
				>
					<div
						v-if="showTableBottomFade"
						class="pointer-events-none absolute bottom-0 left-0 right-0 z-10 h-2 bg-gradient-to-t from-bg-raised to-transparent"
					/>
				</Transition>
			</div>

			<template v-if="!reportMode && showExternalFilesWarning">
				<UnknownFileSandboxNotice v-if="offerSandbox" />
				<p v-else class="m-0 text-primary">
					{{ formatMessage(messages.reviewedFiles) }}
				</p>
			</template>
			<div v-if="!reportMode" class="flex w-full items-center justify-between gap-2">
				<Button v-if="!isOwner" type="quiet" color="red" @click="reportMode = true">
					<ReportIcon />{{ formatMessage(commonMessages.reportButton) }}
				</Button>
				<div class="ml-auto flex items-center gap-2">
					<template v-if="queueProgress">
						<Button type="outlined" class="!border" :disabled="advancingQueue" @click="skip">
							<ArrowRightToLineIcon />{{ formatMessage(messages.skipButton) }}
						</Button>
						<template v-if="showExternalFilesWarning">
							<Button
								type="quiet"
								:color="offerSandbox ? undefined : 'orange'"
								:disabled="advancingQueue"
								@click="accept(false)"
							>
								{{ formatMessage(messages.installAnyway) }}
							</Button>
							<Button
								v-if="offerSandbox"
								type="colored"
								color="brand"
								:disabled="advancingQueue"
								@click="accept(true)"
							>
								<ShieldCheckIcon />{{ formatMessage(messages.sandboxAndInstall) }}
							</Button>
						</template>
						<Button
							v-else
							type="colored"
							color="brand"
							:disabled="advancingQueue"
							@click="accept(false)"
						>
							<DownloadIcon />{{
								formatMessage(
									queueProgress.current < queueProgress.total
										? messages.installAndReviewNext
										: messages.installButton,
								)
							}}
						</Button>
					</template>
					<template v-else-if="showExternalFilesWarning">
						<Button
							type="quiet"
							:color="offerSandbox ? undefined : 'orange'"
							:disabled="advancingQueue"
							@click="accept(false)"
						>
							{{ formatMessage(messages.installAnyway) }}
						</Button>
						<Button
							v-if="offerSandbox"
							type="colored"
							color="brand"
							:disabled="advancingQueue"
							@click="accept(true)"
						>
							<ShieldCheckIcon />{{ formatMessage(messages.sandboxAndInstall) }}
						</Button>
						<Button
							v-else
							type="colored"
							color="brand"
							:disabled="advancingQueue"
							@click="handleCancel"
						>
							<BanIcon />{{ formatMessage(messages.dontInstall) }}
						</Button>
					</template>
					<template v-else>
						<Button
							type="outlined"
							class="!border"
							:disabled="advancingQueue"
							@click="handleCancel"
						>
							<XIcon />{{ formatMessage(commonMessages.cancelButton) }}
						</Button>
						<Button type="colored" color="brand" :disabled="advancingQueue" @click="accept(false)">
							<DownloadIcon />{{ formatMessage(messages.installButton) }}
						</Button>
					</template>
				</div>
			</div>
		</div>
		<template v-if="reportMode" #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" class="!border" :disabled="submitLoading" @click="handleCancel">
					<XIcon />{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="brand" :disabled="!canSubmitReport" @click="submitReport">
					<SpinnerIcon v-if="submitLoading" class="animate-spin" />
					<SendIcon v-else />
					{{ formatMessage(commonMessages.reportButton) }}
				</Button>
			</div>
		</template>
	</NewModal>
	<ManagedContentModal
		ref="contentModal"
		:header="formatMessage(messages.sharedInstanceContent)"
		:source-name="preview?.name ?? ''"
		:source-icon-url="preview?.iconUrl ?? undefined"
	/>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ArrowRightToLineIcon,
	BanIcon,
	DownloadIcon,
	ReportIcon,
	SendIcon,
	ShieldCheckIcon,
	SpinnerIcon,
	XIcon,
} from '@modrinth/assets'
import { Button } from '@modrinth/ui'
import {
	Admonition,
	AutoLink,
	Avatar,
	blockedUsersQueryKey,
	Checkbox,
	Combobox,
	type ComboboxOption,
	commonMessages,
	defineMessages,
	formatReportType,
	injectAuth,
	injectModrinthClient,
	injectNotificationManager,
	IntlFormatted,
	ManagedContentModal,
	MarkdownEditor,
	NewModal,
	Table,
	type TableColumn,
	UnknownFileSandboxNotice,
	useScrollIndicator,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, nextTick, ref } from 'vue'

import { config } from '@/config'
import type { InstallSandboxChoice } from '@/features/sandbox/enable-instance-sandbox'
import { useOfferSandbox } from '@/features/sandbox/use-offer-sandbox'
import { toError } from '@/helpers/errors'
import type { SharedInstanceInstallPreview } from '@/helpers/install'
import { create_report } from '@/helpers/reports'
import { block_user } from '@/helpers/users'

import SharedInstanceInstallSummary from './shared-instance-install-summary.vue'
import { useSharedInstancePreviewContent } from './use-shared-instance-preview-content'

type ExternalFileColumn = 'name'
type ExternalFileRow = {
	id: string
	name: string
}
type SharedInstanceCreator = {
	id: string | null
	username: string
	avatarUrl: string | null
}
export type SharedInstanceInstallQueueEntry = {
	preview: SharedInstanceInstallPreview
	install: (choice: InstallSandboxChoice) => void | Promise<void>
	creator?: SharedInstanceCreator
	isOwner?: boolean
}
type SharedInstanceInstallQueue = {
	loaders: (() => Promise<SharedInstanceInstallQueueEntry | null>)[]
	index: number
}

const modal = ref<InstanceType<typeof NewModal>>()
const contentModal = ref<InstanceType<typeof ManagedContentModal>>()
const externalFileTable = ref<HTMLElement | null>(null)
const preview = ref<SharedInstanceInstallPreview | null>(null)
const creator = ref<SharedInstanceCreator | null>(null)
const install = ref<(choice: InstallSandboxChoice) => void | Promise<void>>(() => {})
const reportMode = ref(false)
const reportOnly = ref(false)
const isOwner = ref(false)
const queue = ref<SharedInstanceInstallQueue | null>(null)
const advancingQueue = ref(false)
const queueProgress = computed(() =>
	queue.value && queue.value.loaders.length > 1
		? { current: queue.value.index + 1, total: queue.value.loaders.length }
		: null,
)
type ReportReason = 'malicious' | 'inappropriate' | 'spam'
const reportReason = ref<ReportReason>('malicious')
const additionalContext = ref('')
const deleteInstance = ref(true)
const blockUser = ref(true)
const blockTargetUserId = ref<string | null>(null)
const submitLoading = ref(false)
const uploadedImageIDs = ref<string[]>([])
const emit = defineEmits<{
	reported: [deleteInstance: boolean]
}>()
const { formatMessage } = useVIntl()
const offerSandbox = useOfferSandbox()
const auth = injectAuth()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const { addNotification, handleError } = injectNotificationManager()
const { load } = useSharedInstancePreviewContent()
const {
	showTopFade: showTableTopFade,
	showBottomFade: showTableBottomFade,
	checkScrollState: checkTableScrollState,
	forceCheck: forceCheckTableScroll,
} = useScrollIndicator(externalFileTable)
const showExternalFilesWarning = computed(
	() => !isOwner.value && Boolean(preview.value?.externalFiles.length),
)
const externalFileRows = computed<ExternalFileRow[]>(() =>
	(preview.value?.externalFiles ?? [])
		.map((file, index) => ({
			id: `${index}-${file.fileType}-${file.fileName}`,
			name: file.fileName,
		}))
		.sort((left, right) => left.name.localeCompare(right.name)),
)
const reportReasonOptions = computed<ComboboxOption<ReportReason>[]>(() => [
	{ value: 'malicious', label: formatReportType(formatMessage, 'malicious') },
	{ value: 'inappropriate', label: formatReportType(formatMessage, 'inappropriate') },
	{ value: 'spam', label: formatReportType(formatMessage, 'spam') },
])
const canSubmitReport = computed(
	() => Boolean(preview.value && additionalContext.value.trim()) && !submitLoading.value,
)
const creatorProfileLink = computed(() => {
	const username = creator.value?.username
	return username
		? () => openUrl(`${config.siteUrl}/user/${encodeURIComponent(username)}`)
		: undefined
})

function accept(sandbox: boolean) {
	if (advancingQueue.value) return
	const executeInstall = install.value
	void Promise.resolve()
		.then(() => executeInstall({ sandbox }))
		.catch((error) => console.error('Failed to install shared instance:', error))
	if (queue.value) {
		void advanceQueue()
	} else {
		hide()
	}
}
async function openViewContents() {
	if (!preview.value) return
	contentModal.value?.showLoading()
	try {
		contentModal.value?.show(await load(preview.value))
	} catch (error) {
		console.error('Failed to load shared instance contents:', error)
		contentModal.value?.show([])
	}
}
async function submitReport() {
	const reportPreview = preview.value
	const body = additionalContext.value.trim()
	if (!reportPreview || !body || submitLoading.value) return

	submitLoading.value = true
	try {
		const uploadedImages = uploadedImageIDs.value.slice(-10)
		const blockTarget = blockUser.value ? blockTargetUserId.value : null
		const [reportResult, blockResult] = await Promise.allSettled([
			create_report({
				report_type: reportReason.value,
				item_type: 'shared-instance',
				item_id: `${reportPreview.sharedInstanceId}/${reportPreview.version}`,
				body,
				uploaded_images: uploadedImages,
			}),
			blockTarget ? block_user(blockTarget) : Promise.resolve(),
		])

		if (blockTarget) {
			if (blockResult.status === 'fulfilled') {
				blockUser.value = false
				const authUserId = auth.user.value?.id
				if (authUserId) {
					queryClient.setQueryData<Labrinth.BlockedUsers.v3.BlockedUserId[]>(
						blockedUsersQueryKey(authUserId),
						(blockedUsers = []) =>
							blockedUsers.includes(blockTarget) ? blockedUsers : [...blockedUsers, blockTarget],
					)
				}
				addNotification({
					type: 'success',
					title: formatMessage(messages.userBlocked),
				})
			} else {
				handleError(toError(blockResult.reason))
			}
		}

		if (reportResult.status === 'rejected') throw reportResult.reason

		const shouldDeleteInstance = reportOnly.value && deleteInstance.value
		hide()
		addNotification({
			type: 'success',
			title: formatMessage(messages.reportSubmitted),
		})
		emit('reported', shouldDeleteInstance)
	} catch (error) {
		handleError(toError(error))
	} finally {
		submitLoading.value = false
	}
}
async function onImageUpload(file: File) {
	const imageExtensionByType: Partial<Record<string, Labrinth.Images.v3.ImageExtension>> = {
		'image/gif': 'gif',
		'image/jpeg': 'jpeg',
		'image/png': 'png',
		'image/webp': 'webp',
	}
	const extension = imageExtensionByType[file.type]
	if (!extension) {
		throw new Error(formatMessage(messages.invalidImageType))
	}
	if (file.size > 1024 * 1024) {
		throw new Error(formatMessage(messages.imageTooLarge))
	}

	const image = await client.labrinth.images_v3.uploadImage(file, extension, {
		context: 'report',
	}).promise
	uploadedImageIDs.value.push(image.id)
	return image.url
}
function handleCancel() {
	if (reportMode.value && !reportOnly.value) {
		reportMode.value = false
		void nextTick(() => forceCheckTableScroll())
		return
	}
	hide()
}
function handleHide() {
	queue.value = null
	resetReportState()
	creator.value = null
}
function resetReportState() {
	reportMode.value = false
	reportOnly.value = false
	reportReason.value = 'malicious'
	additionalContext.value = ''
	deleteInstance.value = true
	blockUser.value = true
	blockTargetUserId.value = null
	submitLoading.value = false
	uploadedImageIDs.value = []
}
function applyEntry(entry: SharedInstanceInstallQueueEntry) {
	resetReportState()
	isOwner.value = entry.isOwner ?? false
	creator.value = entry.creator ?? null
	blockTargetUserId.value = entry.creator?.id ?? null
	install.value = entry.install
}
async function advanceQueue(event?: MouseEvent) {
	const activeQueue = queue.value
	if (!activeQueue) return

	advancingQueue.value = true
	try {
		for (let index = activeQueue.index + 1; index < activeQueue.loaders.length; index++) {
			const entry = await activeQueue.loaders[index]()
			if (queue.value !== activeQueue) return
			if (!entry) continue

			activeQueue.index = index
			applyEntry(entry)
			showPreview(entry.preview, event)
			return
		}
		hide()
	} finally {
		advancingQueue.value = false
	}
}
function skip() {
	if (advancingQueue.value) return
	void advanceQueue()
}
async function showQueue(
	loaders: (() => Promise<SharedInstanceInstallQueueEntry | null>)[],
	event?: MouseEvent,
) {
	if (advancingQueue.value || loaders.length === 0) return
	queue.value = { loaders, index: -1 }
	await advanceQueue(event)
}
function show(
	previewValue: SharedInstanceInstallPreview,
	installValue: (choice: InstallSandboxChoice) => void | Promise<void>,
	creatorValue?: SharedInstanceCreator,
	event?: MouseEvent,
	options?: { isOwner?: boolean },
) {
	queue.value = null
	applyEntry({
		preview: previewValue,
		install: installValue,
		creator: creatorValue,
		isOwner: options?.isOwner,
	})
	showPreview(previewValue, event)
}
function showReport(
	previewValue: SharedInstanceInstallPreview,
	blockTargetUserIdValue?: string | null,
	event?: MouseEvent,
) {
	resetReportState()
	queue.value = null
	isOwner.value = false
	creator.value = null
	blockTargetUserId.value = blockTargetUserIdValue ?? null
	reportMode.value = true
	reportOnly.value = true
	install.value = () => {}
	showPreview(previewValue, event)
}
function showPreview(previewValue: SharedInstanceInstallPreview, event?: MouseEvent) {
	preview.value = previewValue
	modal.value?.show(event)
	void nextTick(() => forceCheckTableScroll())
}
function hide() {
	modal.value?.hide()
}

const messages = defineMessages({
	installToPlay: { id: 'app.modal.install-to-play.header', defaultMessage: 'Install to play' },
	installToPlayQueue: {
		id: 'app.modal.install-to-play.queue-header',
		defaultMessage: 'Install to play ({current} of {total})',
	},
	skipButton: { id: 'app.modal.install-to-play.skip-button', defaultMessage: 'Skip' },
	installAndReviewNext: {
		id: 'app.modal.install-to-play.install-and-review-next',
		defaultMessage: 'Install & review next',
	},
	ownerInstallNote: {
		id: 'app.modal.install-to-play.owner-install-note',
		defaultMessage:
			"This downloads the latest version you pushed. Changes on other installations that you haven't pushed won't be included.",
	},
	reportSharedInstance: {
		id: 'app.modal.install-to-play.report-shared-instance-header',
		defaultMessage: 'Report shared instance',
	},
	reportSubmitted: {
		id: 'app.modal.install-to-play.report-submitted',
		defaultMessage: 'Report submitted',
	},
	sharedInstanceContent: {
		id: 'app.modal.install-to-play.shared-instance-content',
		defaultMessage: 'Shared instance content',
	},
	inviteWarning: {
		id: 'app.modal.install-to-play.invite-warning',
		defaultMessage:
			'This invite was created by another Modrinth user, not Modrinth. Only accept invites from people you trust.',
	},
	inviteWarningWithCreator: {
		id: 'app.modal.install-to-play.invite-warning-with-creator',
		defaultMessage:
			'This invite was created by <creator>{username}</creator>, not Modrinth. Only accept invites from people you trust.',
	},
	reportDescription: {
		id: 'app.modal.install-to-play.report-description',
		defaultMessage:
			'Use this form to report instances that may violate our <rules-link>Rules</rules-link> or <terms-link>Terms of Use</terms-link>.',
	},
	supportAndBugReports: {
		id: 'app.modal.install-to-play.report-support-and-bugs',
		defaultMessage:
			'For support requests, contact our <support-link>support team</support-link>. For bug reports, open a <github-link>GitHub issue</github-link>.',
	},
	legalClaims: {
		id: 'app.modal.install-to-play.report-legal-claims',
		defaultMessage:
			'For DMCA notices or other legal claims, see our <copyright-link>Copyright Policy</copyright-link>.',
	},
	contentYouAreReporting: {
		id: 'app.modal.install-to-play.content-you-are-reporting',
		defaultMessage: 'Instance you’re reporting',
	},
	reportReason: {
		id: 'app.modal.install-to-play.report-reason',
		defaultMessage: 'Which rule does this instance violate?',
	},
	additionalContext: {
		id: 'app.modal.install-to-play.additional-context',
		defaultMessage: 'Additional context',
	},
	additionalContextPlaceholder: {
		id: 'app.modal.install-to-play.additional-context-placeholder',
		defaultMessage: 'Include links and images if possible and relevant',
	},
	invalidImageType: {
		id: 'app.modal.install-to-play.report-image-invalid-type',
		defaultMessage: 'File is not an accepted image type',
	},
	imageTooLarge: {
		id: 'app.modal.install-to-play.report-image-too-large',
		defaultMessage: 'File exceeds the 1 MiB size limit',
	},
	deleteInstance: {
		id: 'app.modal.install-to-play.delete-instance',
		defaultMessage: 'Delete instance',
	},
	blockUser: {
		id: 'app.modal.install-to-play.block-user',
		defaultMessage: 'Block user',
	},
	userBlocked: {
		id: 'app.modal.install-to-play.user-blocked',
		defaultMessage: 'User blocked',
	},
	unknownFilesWarning: {
		id: 'app.modal.install-to-play.unknown-files-warning',
		defaultMessage: 'Unknown files warning',
	},
	unknownFilesDescription: {
		id: 'app.modal.install-to-play.shared-instance-unknown-files-description',
		defaultMessage:
			'This shared instance contains files that aren’t published on Modrinth. We strongly recommend only installing files from sources you trust.',
	},
	unrecognizedFiles: {
		id: 'app.modal.install-to-play.unrecognized-files',
		defaultMessage: 'Unrecognized files',
	},
	reviewedFiles: {
		id: 'app.modal.install-to-play.reviewed-files',
		defaultMessage: "Files that aren't published to Modrinth aren't reviewed.",
	},
	installAnyway: {
		id: 'app.modal.install-to-play.install-anyway',
		defaultMessage: 'Install anyway',
	},
	dontInstall: {
		id: 'app.modal.install-to-play.external-files-dont-install',
		defaultMessage: "Don't install",
	},
	sandboxAndInstall: {
		id: 'app.modal.install-to-play.sandbox-and-install',
		defaultMessage: 'Sandbox and install',
	},
	installButton: { id: 'app.modal.install-to-play.install-button', defaultMessage: 'Install' },
})

const externalFileColumns = computed<TableColumn<ExternalFileColumn>[]>(() => [
	{
		key: 'name',
		label: formatMessage(messages.unrecognizedFiles),
		cellClass: '!h-12',
	},
])

defineExpose({ show, showQueue, showReport, hide })
</script>
