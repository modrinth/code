<template>
	<ClientOnly>
		<DefineReviewConversation>
			<section class="flex min-h-0 min-w-0 flex-1 flex-col [&_.cm-editor]:text-xs">
				<div class="flex shrink-0 flex-wrap items-center gap-2 pb-2.5 @container">
					<Tabs v-model:value="activeReviewTab" wrap :tabs="rightPanelTabs" />
					<div class="ml-auto flex items-center gap-1">
						<Tooltip v-if="!pending && project" text="Reset issues">
							<Button
								type="quiet"
								size="sm"
								icon-only
								:disabled="resetting"
								aria-label="Reset issues"
								@click="resetIssuesModal?.show()"
							>
								<RotateCounterClockwiseIcon aria-hidden="true" />
							</Button>
						</Tooltip>
						<IssuePicker ref="issuePicker" @selected="activeReviewTab = 'issues'" />
					</div>
				</div>
				<IssueList v-show="activeReviewTab === 'issues'" />
				<FlagList v-show="activeReviewTab === 'flags'" />
				<IssueList v-show="activeReviewTab === 're-review'" re-review />
				<MessageThread v-show="activeReviewTab === 'thread'" ref="messageThread" />
			</section>
			<ReviewOutcomeButtons />
		</DefineReviewConversation>
		<NewModal
			ref="resetIssuesModal"
			header="Reset all issues"
			max-width="800px"
			danger
			:initial-focus="() => resetCancelButton?.element ?? null"
		>
			<div class="flex max-w-[35rem] flex-col gap-4">
				<p class="m-0">
					This will discard your issue changes and move all previous issues back to Re-rev. issues.
				</p>
				<p class="m-0">
					Revert all customizations restores default issue messages while keeping custom issue
					messages and all issue toggles and selections.
				</p>
			</div>
			<template #actions>
				<div class="flex flex-wrap justify-end gap-2">
					<Button ref="resetCancelButton" @click="resetIssuesModal?.hide()">
						<XIcon />
						Cancel
					</Button>
					<Button
						type="colored"
						color="orange"
						:disabled="pending || resetting"
						@click="revertCustomizations"
					>
						Revert all customizations
					</Button>
					<Button
						type="colored"
						color="red"
						:disabled="pending || resetting"
						@click="resetAllIssues"
					>
						<TrashIcon />
						Reset issues
					</Button>
				</div>
			</template>
		</NewModal>
		<MaliciousSummaryModal ref="maliciousSummaryModal" :unsafe-files="maliciousSummaryFiles" />
		<ProjectReviewLayout
			:class="{ invisible: openingProject }"
			:inert="openingProject"
			:aria-hidden="openingProject || undefined"
			:tabs="visibleTabs"
			:reset-key="selection"
			:ready="layoutReady"
		>
			<template #left><ProjectInfo /></template>
			<template #right>
				<div
					v-if="!techReviewMode"
					:key="projectId"
					class="flex h-full min-h-0 min-w-0 flex-col gap-2.5 [&_.cm-editor]:text-xs"
				>
					<ProjectWideChecks :inert="pending" />
					<ReviewConversation />
				</div>
			</template>
			<template #footer><QueueBar /></template>
			<template #description><Description :key="projectId" /></template>
			<template #gallery><Gallery :key="projectId" /></template>
			<template #disclosures><Disclosures :key="projectId" /></template>
			<template #permissions><Permissions :key="projectId" /></template>
			<template #versions><Versions :key="projectId" /></template>
			<template #tech-review>
				<TechReview
					:key="projectId"
					@add-code="addCodeToMessage"
					@ready="techReviewReadyProject = $event"
				>
					<template v-if="techReviewMode" #conversation><ReviewConversation /></template>
				</TechReview>
			</template>
			<template #slicer><Slicer :key="projectId" /></template>
		</ProjectReviewLayout>
		<template #fallback>
			<p class="m-0 p-4 text-secondary" role="status">Loading...</p>
		</template>
	</ClientOnly>
</template>

<script setup lang="ts">
import { RotateCounterClockwiseIcon, TrashIcon, XIcon } from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import { Button, formatCodeBlock, injectLoadingState, NewModal, Tabs, Tooltip } from '@modrinth/ui'
import { createReusableTemplate } from '@vueuse/core'
import { computed, onScopeDispose, ref, watch } from 'vue'

import MaliciousSummaryModal from '~/components/ui/moderation/MaliciousSummaryModal.vue'
import {
	notifyCopied,
	useModerationKeybinds,
	useModerationSettings,
} from '~/composables/moderation'
import { isStaff } from '~/helpers/users.js'
import { injectProjectReviewPageContext } from '~/providers/project-review'
import { previousReviewLinkUrls } from '~/providers/project-review/project-links'
import { createReviewFlags, provideReviewFlags } from '~/providers/project-review/review-flags'
import {
	createReviewMessages,
	provideReviewMessages,
} from '~/providers/project-review/review-messages'
import { createReviewPanels, provideReviewPanels } from '~/providers/project-review/review-panels'
import {
	createReviewPreviousIssues,
	provideReviewPreviousIssues,
} from '~/providers/project-review/review-previous-issues'
import {
	createReviewSession,
	provideReviewSession,
} from '~/providers/project-review/review-session'
import { createReviewSlicer, provideReviewSlicer } from '~/providers/project-review/review-slicer'
import {
	createReviewSubmission,
	provideReviewSubmission,
} from '~/providers/project-review/review-submission'

import Description from './description/index.vue'
import Disclosures from './disclosures/index.vue'
import FlagList from './flag-list/index.vue'
import Gallery from './gallery/index.vue'
import IssueList from './issue-list/index.vue'
import IssuePicker from './issue-list/issue-picker.vue'
import { useReReviewIssues } from './issue-list/re-review-issues'
import ProjectReviewLayout from './layout/index.client.vue'
import { type ProjectReviewTab, projectReviewTabs } from './layout/types'
import MessageThread from './message-thread/index.vue'
import Permissions from './permissions/index.vue'
import ProjectInfo from './project-info/index.vue'
import ProjectWideChecks from './project-wide-checks.vue'
import QueueBar from './queue-bar.vue'
import ReviewOutcomeButtons from './review-outcome-buttons/index.vue'
import { createReviewContext, provideReviewContext } from './review-panel/context'
import { createReviewShortcuts, provideReviewShortcuts, reviewShortcutBlocked } from './shortcuts'
import Slicer from './slicer/index.vue'
import TechReview from './tech-review/index.vue'
import Versions from './versions/index.vue'

const [DefineReviewConversation, ReviewConversation] = createReusableTemplate()

const shortcuts = provideReviewShortcuts(createReviewShortcuts())
function useShortcut(...args: Parameters<typeof shortcuts.register>) {
	onScopeDispose(shortcuts.register(...args))
}

const {
	projectId,
	project,
	projectV2,
	versions,
	versionsV2,
	disclosures,
	members,
	organization,
	organizationMembers,
	wasReviewed,
	threadQuery,
	permissions,
	selection,
	isLoading,
	initialLoading,
	error,
	navigation,
} = injectProjectReviewPageContext()
const layoutReady = computed(() => !!project.value && !isLoading.value && !navigation.busy.value)
provideReviewSlicer(createReviewSlicer(projectId, versions))
const visibleTabs = computed<readonly ProjectReviewTab[]>((previousTabs) => {
	if (!project.value) {
		return previousTabs ?? projectReviewTabs.filter((tab) => tab !== 'permissions')
	}
	return projectReviewTabs.filter(
		(tab) => tab !== 'permissions' || project.value?.project_types.includes('modpack'),
	)
})
const reviewProjectId = computed(() => project.value?.id)
const reviewFlags = provideReviewFlags(createReviewFlags(reviewProjectId))
const session = provideReviewSession(createReviewSession())
const settings = useModerationSettings()
const panels = provideReviewPanels(
	createReviewPanels(
		project,
		session,
		computed(() => ({
			projectV2: projectV2.value,
			versionsV3: versions.value,
			versionsV2: versionsV2.value,
			disclosures: disclosures.disclosuresQuery.data.value?.disclosures ?? [],
			members: members.value,
			organization: organization.value,
			organizationMembers: organizationMembers.value,
			wasReviewed: wasReviewed.value,
			hasPreviousStructuredIssues:
				wasReviewed.value &&
				project.value?.thread_id === threadQuery.data.value?.id &&
				(threadQuery.data.value?.issues?.length ?? 0) > 0,
			sendIssuesAsThreadMessage: settings.value.get(
				moderationSettings.General.SendIssuesAsThreadMessage,
			),
			showAllIssueControls: settings.value.get(moderationSettings.General.ShowAllIssueControls),
			permissions: permissions.value,
			previousIssueIds: (project.value?.thread_id === threadQuery.data.value?.id
				? (threadQuery.data.value?.issues ?? [])
				: []
			).flatMap(({ why }) =>
				why && typeof why === 'object' && 'issue_id' in why && typeof why.issue_id === 'string'
					? [why.issue_id]
					: [],
			),
			previousLinks: previousReviewLinkUrls(
				wasReviewed.value && project.value?.thread_id === threadQuery.data.value?.id
					? (threadQuery.data.value?.issues ?? [])
					: [],
			),
		})),
	),
)
const messages = provideReviewMessages(createReviewMessages(project, projectV2, panels))
const previousIssues = provideReviewPreviousIssues(
	createReviewPreviousIssues(project, threadQuery.data, wasReviewed, session, panels, messages),
)
const issueCount = computed(() => {
	const previousIds = previousIssues.associatedIssueIds.value
	return (
		panels.activeIssues.value.filter(({ id }) => !previousIds.has(id)).length +
		previousIssues.appliedIssues.value.length
	)
})
const reviewContext = provideReviewContext(
	createReviewContext(reviewProjectId, (target) => !!panels.resolve(target), shortcuts),
)
const {
	draft,
	pending,
	loadingAction,
	techReviewMode,
	maliciousSummaryModal,
	maliciousSummaryFiles,
} = provideReviewSubmission(createReviewSubmission(messages, panels, session, previousIssues))
const techReviewReadyProject = ref<string>()
const loadedSelection = ref<string>()
const openingProject = computed(
	() => !!selection.value && loadedSelection.value !== selection.value,
)
watch(
	selection,
	() => {
		loadedSelection.value = undefined
	},
	{ flush: 'sync' },
)
watch(
	projectId,
	() => {
		techReviewReadyProject.value = undefined
	},
	{ flush: 'sync' },
)
watch(
	[
		selection,
		initialLoading,
		layoutReady,
		error,
		navigation.busy,
		techReviewMode,
		techReviewReadyProject,
	],
	() => {
		if (initialLoading.value || navigation.busy.value) return
		if (
			!error.value &&
			(!layoutReady.value ||
				(techReviewMode.value && techReviewReadyProject.value !== projectId.value))
		)
			return
		loadedSelection.value = selection.value
	},
	{ immediate: true, flush: 'post' },
)
const { resetting, resetIssues } = useReReviewIssues(
	{ project, threadQuery },
	session,
	messages,
	pending,
)
const loadingState = injectLoadingState()
watch(
	() =>
		openingProject.value ||
		isLoading.value ||
		navigation.busy.value ||
		(loadingAction.value !== undefined &&
			loadingAction.value !== 'reply' &&
			loadingAction.value !== 'note'),
	(loading, _, onCleanup) => {
		if (!loading) return
		const token = loadingState.begin()
		onCleanup(() => loadingState.end(token))
	},
	{ immediate: true },
)
const hasPreviousStructuredIssues = computed(() => previousIssues.issues.value.length > 0)
const activeReviewTab = ref('thread')
onScopeDispose(
	reviewContext.registerRoute('re-review', () => {
		if (!hasPreviousStructuredIssues.value) {
			void reviewContext.revealPanel('re-review-misc')
		} else {
			activeReviewTab.value = 're-review'
		}
	}),
)
const resetIssuesModal = ref<InstanceType<typeof NewModal>>()
const resetCancelButton = ref<InstanceType<typeof Button>>()
const issuePicker = ref<InstanceType<typeof IssuePicker>>()
const messageThread = ref<InstanceType<typeof MessageThread>>()
const auth = useAuthState()
const keybinds = useModerationKeybinds()

async function addCodeToMessage(code: string, link: string) {
	if (pending.value) return
	const separator = draft.value.length ? (draft.value.endsWith('\n') ? '\n' : '\n\n') : ''
	draft.value += separator + `[View selected lines](<${link}>)\n\n` + formatCodeBlock(code, 'java')
	activeReviewTab.value = 'thread'
	await messageThread.value?.openEditor(true)
}

function resetAllIssues() {
	resetIssuesModal.value?.hide()
	void resetIssues()
}

function revertCustomizations() {
	if (!project.value || pending.value || resetting.value) return
	messages.resetAllIssueMessages()
	resetIssuesModal.value?.hide()
}

const rightPanelTabs = computed(() => [
	...(hasPreviousStructuredIssues.value
		? [
				{
					value: 're-review',
					label: `Re-review (${previousIssues.remainingReReviewIssues.value.length})`,
				},
			]
		: []),
	{ value: 'thread', label: 'Thread' },
	{
		value: 'issues',
		label: `Issues (${issueCount.value})`,
	},
	{ value: 'flags', label: `Flags (${reviewFlags.flags.value.length})` },
])

watch(
	[projectId, hasPreviousStructuredIssues],
	([, hasIssues]) => {
		activeReviewTab.value =
			hasIssues && !settings.value.get(moderationSettings.General.TechReviewMode)
				? 're-review'
				: 'thread'
	},
	{ immediate: true },
)

watch(projectId, () => {
	resetIssuesModal.value?.hide()
})

useShortcut('cycle-conversation', () => {
	const tabs = [
		'issues',
		'flags',
		'thread',
		...(hasPreviousStructuredIssues.value ? ['re-review'] : []),
	]
	activeReviewTab.value = tabs[(tabs.indexOf(activeReviewTab.value) + 1) % tabs.length]
	shortcuts.run('reveal-conversation')
})
useShortcut(
	'new-issue',
	() => {
		void issuePicker.value?.openPicker()
	},
	() => !!project.value && !isLoading.value && !pending.value,
)
useShortcut(
	'reset',
	() => resetIssuesModal.value?.show(),
	() => !!project.value && !pending.value && !resetting.value,
)
useShortcut(
	're-review',
	() => {
		void reviewContext.revealPanel('re-review')
		shortcuts.run('reveal-conversation')
	},
	() =>
		hasPreviousStructuredIssues.value || !!panels.resolve({ kind: 'panel', key: 're-review-misc' }),
)

shortcuts.listen('keydown', (event) => {
	if (!isStaff(auth.value.user) || reviewShortcutBlocked(event)) return
	if (keybinds.value.handle(event, { scope: 'review-actions', ...shortcuts })) return
	if (!layoutReady.value || !projectV2.value) return
	keybinds.value.handle(event, {
		scope: 'project',
		project: projectV2.value,
		notifyCopied,
	})
})
</script>
