<template>
	<Admonition
		type="moderation"
		:header="title"
		:center-content="!showSummary"
		class="!bg-highlight-orange"
	>
		<template #icon="{ iconClass }"><ScaleIcon :class="iconClass" /></template>
		<template v-if="showSummary" #default>
			<div class="flex flex-wrap items-center gap-x-1">
				<div role="status" class="flex flex-wrap items-center gap-x-1">
					<template v-if="queue.temporary">
						<span
							v-tooltip="'This queue isn’t saved. Clearing it brings back your saved queue.'"
							class="font-semibold text-contrast"
						>
							Temporary
						</span>
						<BulletDivider class="!bg-current text-contrast opacity-60" aria-hidden="true" />
					</template>
					<span>{{ queue.completed.length.toLocaleString('en') }} complete</span>
					<div class="flex items-center gap-1">
						<BulletDivider class="!bg-current text-contrast opacity-60" aria-hidden="true" />
						<span>{{ queue.skipped.length.toLocaleString('en') }} skipped</span>
					</div>
					<div class="flex items-center gap-1">
						<BulletDivider class="!bg-current text-contrast opacity-60" aria-hidden="true" />
						<span>{{ queue.items.length.toLocaleString('en') }} remaining</span>
					</div>
				</div>
				<FloatingMenu
					ref="detailsMenu"
					trigger="hover"
					placement="bottom-start"
					:distance="4"
					class="items-center gap-1"
					@open="detailsOpen = true"
					@close="detailsOpen = false"
				>
					<BulletDivider class="!bg-current text-contrast opacity-60" aria-hidden="true" />
					<button
						ref="detailsTrigger"
						type="button"
						class="cursor-pointer border-0 bg-transparent p-0 text-contrast underline decoration-dotted underline-offset-4"
						:aria-controls="detailsOpen ? detailsId : undefined"
						:aria-expanded="detailsOpen"
						@click="detailsMenu?.show()"
						@keydown.tab.exact="focusFirstAction"
					>
						{{ queue.selection ? 'Filters' : 'Project IDs' }}
					</button>
					<template #popper>
						<div
							:id="detailsId"
							class="max-w-[min(20rem,calc(100vw-2rem))] p-3"
							@keydown.esc.stop="closeDetails"
						>
							<dl
								v-if="queue.selection"
								class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2"
							>
								<template v-for="{ label, value } in filterDetails" :key="label">
									<dt class="text-secondary">{{ label }}</dt>
									<dd class="m-0 break-words">{{ value }}</dd>
								</template>
							</dl>
							<span v-else>
								{{ queue.total.toLocaleString('en') }}
								{{ queue.total === 1 ? 'project ID' : 'project IDs' }} included
							</span>
							<div class="mt-3 flex flex-wrap gap-2">
								<Button ref="tableAction" size="sm" @click="viewInTable"> View in table </Button>
								<Button
									ref="clearAction"
									type="quiet"
									size="sm"
									class="!text-contrast"
									:disabled="busy"
									@click="requestClear"
								>
									Clear queue
								</Button>
							</div>
						</div>
					</template>
				</FloatingMenu>
			</div>
		</template>
		<template #top-right-actions>
			<div class="flex flex-wrap items-center gap-2">
				<Button
					:type="canResume ? 'quiet' : 'colored'"
					:color="canResume ? undefined : 'orange'"
					:class="{ '!text-contrast': canResume }"
					:disabled="!hydrated || busy"
					@click="emit('choose')"
				>
					<ScaleIcon v-if="!canResume" aria-hidden="true" />
					{{ canResume ? 'New queue' : 'Moderate' }}
				</Button>
				<Button
					v-if="canResume"
					type="colored"
					color="orange"
					:disabled="busy"
					@click="emit('resume')"
				>
					<ScaleIcon aria-hidden="true" />
					{{ busy ? 'Opening…' : queue.items.length ? 'Moderate' : 'Review skipped' }}
				</Button>
			</div>
		</template>
	</Admonition>
	<ConfirmModal
		ref="clearModal"
		title="Clear this review queue?"
		:description="
			queue.temporary
				? 'This ends the temporary queue and brings back your saved queue.'
				: 'This discards your saved queue progress.'
		"
		proceed-label="Clear queue"
		:markdown="false"
		@proceed="emit('clear')"
	/>
</template>

<script setup lang="ts">
import { ScaleIcon } from '@modrinth/assets'
import { Admonition, BulletDivider, Button, ConfirmModal, FloatingMenu } from '@modrinth/ui'

import {
	moderationProjectTypes,
	moderationQueueLabels,
	type ModerationQueueSelection,
	moderationSubmissionKinds,
	moderationTechReviewOptions,
	queueSortOptions,
	scheduledOutcomeOptions,
} from '~/helpers/moderation-queue'
import type { ModerationQueue } from '~/services/moderation/queue'

const props = defineProps<{ queue: ModerationQueue; hydrated: boolean; busy: boolean }>()
const emit = defineEmits<{
	choose: []
	clear: []
	resume: []
	view: [selection: ModerationQueueSelection]
	viewProjects: [projects: string[]]
}>()
const detailsId = useId()
const detailsMenu = useTemplateRef<InstanceType<typeof FloatingMenu>>('detailsMenu')
const detailsTrigger = useTemplateRef<HTMLButtonElement>('detailsTrigger')
const tableAction = useTemplateRef<InstanceType<typeof Button>>('tableAction')
const clearAction = useTemplateRef<InstanceType<typeof Button>>('clearAction')
const clearModal = useTemplateRef<InstanceType<typeof ConfirmModal>>('clearModal')
const detailsOpen = ref(false)
const showSummary = computed(() => props.hydrated && props.queue.total > 0)
const canResume = computed(
	() => props.hydrated && (props.queue.items.length > 0 || props.queue.skipped.length > 0),
)

function focusFirstAction(event: KeyboardEvent) {
	const action = tableAction.value ?? clearAction.value
	if (!detailsOpen.value || !action?.element || action.element.hasAttribute('disabled')) return
	event.preventDefault()
	action.element.focus()
}

function requestClear() {
	closeDetails()
	if (canResume.value) clearModal.value?.show()
	else emit('clear')
}

function closeDetails() {
	detailsTrigger.value?.focus()
	detailsMenu.value?.hide()
}

function viewInTable() {
	if (props.queue.selection) emit('view', props.queue.selection)
	else emit('viewProjects', props.queue.projectOrder)
	closeDetails()
}

const title = computed(() => {
	if (!props.hydrated) return 'Restoring review…'
	if (props.queue.items.length) return 'Continue project review'
	if (props.queue.skipped.length) return 'Review skipped projects'
	return props.queue.total ? 'Queue finished' : 'Start a review queue'
})

const filterDetails = computed(() => {
	const selection = props.queue.selection
	if (!selection) return []

	const projectTypes = selection.project_types.map(
		(type) => moderationProjectTypes.find((option) => option.value === type)?.label ?? type,
	)
	const submissions = moderationSubmissionKinds
		.filter((option) => selection.submission_kinds.includes(option.value))
		.map((option) => option.label)
	const techReview = moderationTechReviewOptions.find(
		(option) => option.value === selection.tech_review,
	)?.label
	const order = queueSortOptions(selection.queue_kind).find(
		(option) => option.value === selection.sort,
	)?.label
	const outcomes = scheduledOutcomeOptions
		.filter((option) => selection.scheduled_outcomes.includes(option.value))
		.map((option) => option.label)

	return [
		{ label: 'Queue', value: moderationQueueLabels[selection.queue_kind] },
		...(selection.queue_kind === 'scheduled'
			? [{ label: 'Outcome', value: outcomes.join(', ') || 'All' }]
			: []),
		...(selection.query ? [{ label: 'Search', value: selection.query }] : []),
		...(selection.project_ids?.length
			? [
					{
						label: 'Projects',
						value: `${selection.project_ids.length.toLocaleString('en')} project ${selection.project_ids.length === 1 ? 'ID' : 'IDs'}`,
					},
				]
			: []),
		{ label: 'Project type', value: projectTypes.join(', ') || 'All' },
		{ label: 'Submission', value: submissions.join(', ') || 'All' },
		{ label: 'Review flags', value: selection.project_flags.join(', ') || 'All' },
		{ label: 'Tech review', value: techReview ?? 'Include tech review' },
		{ label: 'Order', value: order ?? selection.sort },
	]
})
</script>
