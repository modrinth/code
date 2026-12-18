<template>
	<article
		ref="card"
		class="card-surface flex min-w-0 flex-col gap-2 rounded-xl border-surface-3 bg-surface-2 p-2.5 text-sm shadow-none"
	>
		<div class="flex min-w-0 flex-col gap-2">
			<div
				class="sticky top-0 z-10 -mx-2.5 -mb-2 -mt-2.5 flex items-center gap-2 rounded-t-xl bg-surface-2 px-2.5 pb-2 pt-2.5"
			>
				<button
					type="button"
					class="text-normal flex min-w-0 flex-1 items-center gap-1 border-0 bg-transparent p-0 text-left font-medium text-contrast"
					:aria-expanded="expanded"
					:aria-controls="contentId"
					@click="expanded = !expanded"
				>
					<Tooltip v-if="previousIssue && previousIssue.verdict !== 'resolved'" text="Re-review">
						<span class="flex shrink-0 items-center text-orange" role="img" aria-label="Re-review">
							<TagCategoryRefreshCcwIcon class="size-4" aria-hidden="true" />
						</span>
					</Tooltip>
					{{ issueTitle }}
					<ChevronDownIcon
						class="size-4 shrink-0 transition-transform duration-150 ease-in-out motion-reduce:transition-none"
						:class="{ 'rotate-180': expanded }"
						aria-hidden="true"
					/>
				</button>
				<div class="flex items-center gap-1">
					<Tooltip
						v-if="reviewMessages.hasIssueOverride(messageKey)"
						text="Issue message has been edited"
					>
						<span class="text-xs">(Edited)</span>
					</Tooltip>
					<p
						v-if="!resolved && missingRequiredFieldCount"
						class="m-0 text-sm text-red"
						role="status"
					>
						{{
							missingRequiredFieldCount === 1 ? 'Missing required field' : 'Missing required fields'
						}}
					</p>
					<slot name="action">
						<Button
							v-if="resolved && previousIssue?.verdict !== 'resolved'"
							size="sm"
							type="quiet"
							class="-my-1 -mb-2 -mr-1.5"
							:disabled="pending || disabled"
							:aria-label="`Add ${issueTitle}`"
							@click="restoreIssue()"
						>
							<PlusIcon aria-hidden="true" />
							Not resolved
						</Button>
						<Tooltip v-else-if="!resolved" text="Remove issue">
							<Button
								size="sm"
								type="quiet"
								circular
								class="-my-1 -mb-2 -mr-1.5 size-8"
								:disabled="pending || disabled"
								aria-label="Remove issue"
								@click="removeIssue()"
							>
								<XIcon aria-hidden="true" />
							</Button>
						</Tooltip>
					</slot>
				</div>
			</div>

			<Transition
				name="issue-content"
				@before-leave="(element) => element.setAttribute('inert', '')"
			>
				<div
					v-if="expanded"
					:id="contentId"
					class="issue-content"
					role="group"
					:aria-label="`Message for ${issueTitle}`"
				>
					<div class="min-h-0 min-w-0">
						<div class="flex flex-col gap-2">
							<fieldset
								v-if="issue.custom && !resolved"
								:disabled="pending || disabled"
								class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0"
							>
								<label class="flex min-w-0 flex-col gap-1">
									<span>
										Title
										<span class="text-red" aria-hidden="true">*</span>
									</span>
									<Input
										:model-value="issue.custom.title"
										required
										:aria-invalid="customTitleMissing"
										placeholder="Enter title..."
										@update:model-value="
											panels.updateCustomIssue(issue.id, { title: String($event ?? '') })
										"
									/>
								</label>
								<div class="flex min-w-0 flex-col gap-1">
									<span>Priority</span>
									<Combobox
										:model-value="issue.custom.priority"
										:options="priorityOptions"
										aria-label="Priority"
										:disabled="pending || disabled"
										trigger-class="!text-primary pl-3.5"
										@update:model-value="panels.updateCustomIssue(issue.id, { priority: $event })"
									/>
								</div>
								<div class="flex min-w-0 flex-col gap-1">
									<span>Actions</span>
									<MultiSelect
										:model-value="issue.custom.facets"
										:options="facetOptions"
										searchable
										:max-tag-rows="3"
										search-placeholder="Search actions…"
										:disabled="pending || disabled"
										placeholder="Mark as addressed"
										aria-label="Actions"
										@update:model-value="panels.updateCustomIssue(issue.id, { facets: $event })"
									/>
								</div>
							</fieldset>
							<fieldset
								v-if="!resolved && fields.length"
								:disabled="pending || disabled || resolved"
								:inert="pending || disabled || resolved"
								class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0"
							>
								<Controls v-for="binding in fields" :key="binding.key" :binding="binding" />
							</fieldset>
							<div class="flex min-w-0 flex-col gap-1">
								<span v-if="customMessageInput">Message</span>
								<div
									class="relative min-w-0"
									:class="{ 'issue-message-editor': editingMessage && !customMessageInput }"
									@keydown.capture="onMessageKeydown"
								>
									<TemplateMarkdownEditor
										v-if="customMessageInput || editingMessage"
										ref="messageEditor"
										:model-value="displayMessage"
										:disabled="pending || disabled || generating"
										:heading-buttons="false"
										:placeholder="issue.custom ? 'Enter custom issue message...' : undefined"
										:hide-formatting-buttons="
											settings.get(moderationSettings.General.HideMarkdownFormattingButtons)
										"
										:max-height="240"
										:min-height="96"
										hide-markdown-hint
										@update:model-value="reviewMessages.editIssueMessage(messageKey, $event)"
									/>
									<IssueMessage
										v-else
										class="issue-message min-h-12 rounded-xl border border-surface-4 px-2.5 pb-2.5 text-xs [overflow-wrap:anywhere]"
										:message="displayMessage"
										highlighted
									/>
									<div
										v-if="!resolved && !customMessageInput"
										class="absolute right-1.5 z-10 flex items-center gap-1"
										:class="editingMessage ? '-top-0' : 'top-1.5'"
									>
										<Tooltip
											v-if="editingMessage && reviewMessages.hasIssueOverride(messageKey)"
											text="Reset message"
										>
											<Button
												size="sm"
												type="quiet"
												circular
												icon-only
												class="!size-7"
												aria-label="Reset message"
												:disabled="pending || disabled || generating"
												@click="reviewMessages.resetIssueMessage(messageKey)"
											>
												<RefreshCwIcon class="size-4" aria-hidden="true" />
											</Button>
										</Tooltip>
										<Button
											size="sm"
											:type="editingMessage ? 'colored' : 'quiet'"
											:color="editingMessage ? 'brand' : undefined"
											:circular="!editingMessage"
											:icon-only="!editingMessage"
											:aria-label="editingMessage ? 'Done' : 'Edit'"
											:disabled="pending || disabled || generating"
											:class="editingMessage ? '!h-7' : ''"
											@click="editingMessage = !editingMessage"
										>
											<template v-if="editingMessage">Done</template>
											<EditIcon v-else aria-hidden="true" />
										</Button>
									</div>
								</div>
							</div>
						</div>
					</div>
				</div>
			</Transition>
			<div v-if="issueBindings.length || facetLabels.length" class="flex flex-wrap gap-1">
				<Button
					v-for="binding in issueBindings"
					:key="binding.key"
					size="xs"
					type="quiet"
					class="!h-auto !min-h-0 !rounded-full !bg-surface-3 !px-2.5 !py-1 !text-xs !font-medium hover:!bg-surface-4"
					:aria-label="`Open ${binding.panel.title} review panel`"
					@click="revealPanel(binding.key)"
				>
					<PanelTopIcon
						class="!mb-px -ml-px !size-3.5 !min-h-0 !min-w-0 shrink-0"
						aria-hidden="true"
					/>
					{{ binding.panel.title }}
				</Button>
				<span
					v-for="facet in facetLabels"
					:key="facet.type"
					class="inline-flex min-w-0 items-center rounded-full bg-surface-3 px-2.5 py-1 text-xs font-medium [overflow-wrap:anywhere]"
				>
					{{ facet.label }}
				</span>
			</div>
		</div>
		<IssueToggles v-if="!resolved" :issue="issue" :disabled="disabled" @remove="removeIssue" />
		<p v-if="!resolved && needsToggle" class="m-0 text-xs text-orange" role="status">
			Choose at least one option for this issue.
		</p>
	</article>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ChevronDownIcon,
	EditIcon,
	PanelTopIcon,
	PlusIcon,
	RefreshCwIcon,
	TagCategoryRefreshCcwIcon,
	XIcon,
} from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import { IssuePriority } from '@modrinth/moderation/src/data/issues'
import { Button, Combobox, Input, MultiSelect, Tooltip } from '@modrinth/ui'
import { computed, nextTick, ref, useId, watch } from 'vue'

import TemplateMarkdownEditor from '~/components/project-review/message-thread/template-markdown-editor.vue'
import IssueMessage from '~/components/ui/project-issue-card/issue-message.vue'
import { useModerationSettings } from '~/composables/moderation'
import { injectReviewMessages } from '~/providers/project-review/review-messages'
import {
	customIssueActions,
	injectReviewPanels,
	type ReviewIssue,
	type ReviewPanelBinding,
} from '~/providers/project-review/review-panels'
import { injectReviewPreviousIssues } from '~/providers/project-review/review-previous-issues'
import { injectReviewSubmission } from '~/providers/project-review/review-submission'
import { issueTargetLabels } from '~/providers/project-review/review-target-labels'

import { injectReviewContext } from '../review-panel/context'
import Controls from '../review-panel/controls/index.vue'
import { useReviewInteraction } from '../shortcuts'
import IssueToggles from './issue-toggles.vue'

const props = withDefaults(
	defineProps<{
		issue: ReviewIssue | Labrinth.Threads.v3.ThreadIssue
		disabled?: boolean
		resolved?: boolean
		previewMessage?: string
	}>(),
	{ disabled: false, resolved: false, previewMessage: undefined },
)
const emit = defineEmits<{ add: [] }>()
const settings = useModerationSettings()
const panels = injectReviewPanels()
const previousIssues = injectReviewPreviousIssues()
const previousIssue = computed(() => {
	if (!('controls' in props.issue)) return props.issue
	return previousIssues.issues.value.find(
		(entry) =>
			entry.verdict !== 'resolved' && previousIssues.cardIssue(entry).id === props.issue.id,
	)
})
const issue = computed(() =>
	'controls' in props.issue ? props.issue : previousIssues.cardIssue(props.issue),
)
const issueTitle = computed(() => issue.value.title || 'Custom issue')
const active = computed(() =>
	panels.activeIssues.value.some((entry) => entry.id === issue.value.id),
)
const { revealPanel } = injectReviewContext()
const issueBindings = computed(() =>
	previousIssue.value &&
	(issue.value.custom || !active.value || panels.isRestoredIssue(issue.value.id))
		? previousIssues.issueBindings(previousIssue.value)
		: panels.issueBindings(issue.value.id),
)
const reviewMessages = injectReviewMessages()
const messageKey = computed(() =>
	previousIssue.value && !issue.value.custom
		? previousIssues.messageKey(previousIssue.value)
		: issue.value.id,
)
const { generating } = reviewMessages
const { pending } = injectReviewSubmission()
const card = ref<HTMLElement>()
const expanded = ref(!!issue.value.custom && !props.resolved)
const customMessageInput = computed(
	() => !!issue.value.custom && !props.resolved && !props.disabled,
)
const editingMessage = ref(false)
useReviewInteraction({
	element: () => card.value,
	collapse: () => {
		expanded.value = !expanded.value
	},
	editable: () => !props.disabled && !props.resolved && !pending.value && !generating.value,
	async edit() {
		expanded.value = true
		editingMessage.value = true
		await nextTick()
		await messageEditor.value?.focus()
	},
})
const messageEditor = ref<{ focus: () => Promise<void> }>()
watch(
	[messageEditor, expanded, editingMessage, generating, pending, () => props.disabled],
	async ([editor, isExpanded, isEditing, isGenerating, isPending, disabled]) => {
		if (!editor || !isExpanded || !isEditing || isGenerating || isPending || disabled) return
		await nextTick()
		await editor.focus()
	},
	{ flush: 'post' },
)
const contentId = useId()
watch(
	() => props.disabled,
	(disabled) => {
		if (disabled) editingMessage.value = false
	},
)

const priorityOptions = Object.keys(IssuePriority).map((value) => ({
	value,
	label: value.charAt(0).toUpperCase() + value.slice(1).toLowerCase(),
}))
const facetOptions = computed(() =>
	Object.keys(customIssueActions)
		.filter((type) => type !== 'mark_addressed')
		.filter((type) => type !== 'modify_server_languages' || panels.hasServer.value)
		.map((value) => ({
			value,
			label:
				value === 'acknowledge_checkbox'
					? 'Acknowledge checkbox'
					: value === 'acknowledge_reply'
						? 'Acknowledge reply'
						: issueTargetLabels[value as keyof typeof issueTargetLabels],
		})),
)
const customTitleMissing = computed(() => !!issue.value.custom && !issue.value.custom.title.trim())
const facetLabels = computed(() => {
	const facets =
		panels.activeIssues.value.find((entry) => entry.id === issue.value.id)?.facets ??
		previousIssue.value?.facets ??
		[]
	return [...new Set(facets.map(({ what }) => what.type))]
		.filter((type) => type !== 'mark_addressed')
		.map((type) => ({ type, label: issueTargetLabels[type] }))
})
const displayMessage = computed(() => {
	if (props.disabled && props.previewMessage !== undefined) return props.previewMessage
	if (previousIssue.value) return previousIssues.reviewMessage(previousIssue.value)
	return reviewMessages.issueMessage(issue.value.id)
})
const fields = computed(() => {
	const bindings = new Map<string, ReviewPanelBinding>()
	for (const { binding, control } of issue.value.controls) {
		if (control.type === 'toggle') continue
		const entry: ReviewPanelBinding = bindings.get(binding.key) ?? {
			...binding,
			panel: { ...binding.panel, sections: [{ controls: [] }] },
		}
		entry.panel.sections[0].controls.push(control)
		bindings.set(binding.key, entry)
	}
	return [...bindings.values()]
})
const missingRequiredFieldCount = computed(
	() =>
		panels.validationErrors.value.filter(
			({ issueId, key }) => issueId === issue.value.id && key !== 'toggle',
		).length,
)
const needsToggle = computed(() =>
	panels.validationErrors.value.some(
		({ issueId, key }) => issueId === issue.value.id && key === 'toggle',
	),
)
function onMessageKeydown(event: KeyboardEvent) {
	if (
		customMessageInput.value ||
		event.defaultPrevented ||
		event.repeat ||
		event.isComposing ||
		!editingMessage.value ||
		pending.value ||
		props.disabled ||
		generating.value ||
		event.key !== 'Enter' ||
		!(event.ctrlKey || event.metaKey) ||
		event.altKey ||
		event.shiftKey
	)
		return
	event.preventDefault()
	event.stopPropagation()
	editingMessage.value = false
}

function removeIssue() {
	if (pending.value || props.disabled) return
	if (previousIssue.value) previousIssues.markNoLongerApplicable(previousIssue.value)
	else {
		panels.removeIssue(issue.value.id)
		reviewMessages.resetIssueMessage(messageKey.value)
	}
}

function restoreIssue() {
	if (pending.value || props.disabled || !previousIssue.value) return
	previousIssues.restoreIssue(previousIssue.value)
	emit('add')
}
</script>

<style scoped>
.issue-content {
	display: grid;
	grid-template-rows: 1fr;
}

.issue-content-enter-active,
.issue-content-leave-active {
	transition: grid-template-rows 0.2s ease-in-out;
}

.issue-content-enter-active > div,
.issue-content-leave-active > div {
	overflow: hidden;
}

.issue-content-enter-from,
.issue-content-leave-to {
	grid-template-rows: 0fr;
}

@media (prefers-reduced-motion: reduce) {
	.issue-content-enter-active,
	.issue-content-leave-active {
		transition: none;
	}
}

.issue-message-editor :deep(.editor-action-row) {
	box-sizing: border-box;
	padding-right: 6.5rem;
}
.issue-message :deep(h1),
.issue-message :deep(h2),
.issue-message :deep(h3) {
	font-size: 0.875rem;
	margin-block: 0.5rem;
}
.issue-message :deep(p) {
	margin-block: 0.5rem;
}

.issue-message :deep(pre) {
	white-space: pre-wrap;
	overflow-wrap: anywhere;
}
.markdown-body :deep(.review-card-image-targets) {
	display: flex;
	flex-direction: column;
	gap: 1rem;
}

.markdown-body :deep(.review-card-image-target) {
	display: flex;
	flex-direction: column;
	align-items: flex-start;
	gap: 0.5rem;
}

.markdown-body :deep(.review-card-image-list) {
	display: flex;
	flex-wrap: wrap;
	gap: 0.75rem;
	margin: 0;
	padding: 0;
	list-style: none;
}

.markdown-body :deep(.review-card-image-entry) {
	width: 140px;
	max-width: 100%;
	margin: 0;
	padding: 0;
	list-style: none;
}

.markdown-body :deep(.review-card-image-entry > a) {
	display: block;
}

.markdown-body :deep(.review-card-image-entry .review-card-gallery-image) {
	display: block;
	box-sizing: border-box;
	width: 100%;
	max-width: 140px;
	height: 112px;
	padding: 0.5rem;
	border-radius: 0.5rem;
	background: var(--surface-3);
	object-fit: contain;
}

.markdown-body :deep(.review-card-image-caption) {
	display: block;
	margin-top: 0.375rem;
	overflow-wrap: anywhere;
	font-size: 0.875em;
}

.markdown-body :deep(.review-card-image-target .review-card-image-description) {
	margin: 0;
}
</style>
