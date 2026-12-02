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
					<span
						ref="detailsTrigger"
						tabindex="0"
						class="text-contrast underline decoration-dotted underline-offset-4"
						:aria-describedby="detailsOpen ? detailsId : undefined"
						@click="detailsMenu?.show()"
						@keydown.tab.exact="focusTableAction"
						@keydown.enter="focusTableAction"
					>
						{{ queue.selection ? 'Filters' : 'Project IDs' }}
					</span>
					<template #popper>
						<div :id="detailsId" class="max-w-[min(20rem,calc(100vw-2rem))] p-3">
							<dl
								v-if="queue.selection"
								class="m-0 grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2"
							>
								<template v-for="{ label, value } in filterDetails" :key="label">
									<dt class="text-secondary">{{ label }}</dt>
									<dd class="m-0 break-words">{{ value }}</dd>
								</template>
							</dl>
							<Button
								v-if="queue.selection"
								ref="tableAction"
								type="outlined"
								size="sm"
								class="mt-3"
								@click="viewInTable"
								@keydown.esc.stop="closeDetails"
							>
								View in table
							</Button>
							<span v-else>
								{{ queue.total.toLocaleString('en') }}
								{{ queue.total === 1 ? 'project ID' : 'project IDs' }} included
							</span>
						</div>
					</template>
				</FloatingMenu>
			</div>
		</template>
		<template #top-right-actions>
			<div class="flex flex-wrap items-center gap-2">
				<Button
					type="quiet"
					class="!text-contrast"
					:disabled="!hydrated || busy"
					@click="emit('choose')"
				>
					New queue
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
</template>

<script setup lang="ts">
import { ScaleIcon } from '@modrinth/assets'
import { Admonition, BulletDivider, Button, FloatingMenu } from '@modrinth/ui'

import {
	moderationProjectTypes,
	moderationQueueLabels,
	type ModerationQueueSelection,
	moderationSubmissionKinds,
	queueOrderOptions,
} from '~/helpers/moderation-queue'
import type { ModerationQueue } from '~/services/moderation/queue'

const props = defineProps<{ queue: ModerationQueue; hydrated: boolean; busy: boolean }>()
const emit = defineEmits<{ choose: []; resume: []; view: [selection: ModerationQueueSelection] }>()
const detailsId = useId()
const detailsMenu = useTemplateRef<InstanceType<typeof FloatingMenu>>('detailsMenu')
const detailsTrigger = useTemplateRef<HTMLSpanElement>('detailsTrigger')
const tableAction = useTemplateRef<InstanceType<typeof Button>>('tableAction')
const detailsOpen = ref(false)
const showSummary = computed(() => props.hydrated && props.queue.total > 0)
const canResume = computed(
	() => props.hydrated && (props.queue.items.length > 0 || props.queue.skipped.length > 0),
)

async function focusTableAction(event: KeyboardEvent) {
	if (!props.queue.selection || (event.key === 'Tab' && !detailsOpen.value)) return
	event.preventDefault()
	detailsMenu.value?.show()
	await nextTick()
	tableAction.value?.element?.focus()
}

function closeDetails() {
	detailsTrigger.value?.focus()
	detailsMenu.value?.hide()
}

function viewInTable() {
	if (!props.queue.selection) return
	emit('view', props.queue.selection)
	closeDetails()
}

const title = computed(() => {
	if (!props.hydrated) return 'Restoring review…'
	if (props.queue.items.length) return 'Continue project review'
	if (props.queue.skipped.length) return 'Review skipped projects'
	return props.queue.total ? 'Queue finished' : 'Start a review'
})

const filterDetails = computed(() => {
	const selection = props.queue.selection
	if (!selection) return []

	const projectTypes = selection.project_types.map(
		(type) => moderationProjectTypes.find((option) => option.value === type)?.label ?? type,
	)
	const submission = moderationSubmissionKinds.find(
		(option) => option.value === selection.submission_kind,
	)?.label
	const order = queueOrderOptions(selection.queue_kind).find(
		(option) => option.value === selection.order,
	)?.label

	return [
		{ label: 'Queue', value: moderationQueueLabels[selection.queue_kind] },
		{ label: 'Project type', value: projectTypes.join(', ') || 'All' },
		{ label: 'Submission', value: submission ?? 'All' },
		{ label: 'Review flags', value: selection.project_flags.join(', ') || 'All' },
		{ label: 'Order', value: order ?? selection.order },
	]
})
</script>
