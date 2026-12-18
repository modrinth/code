<template>
	<NewModal
		ref="modal"
		header="Choose projects to review"
		:disable-close="busy"
		width="36rem"
		actions-divider
		scrollable
		:on-hide="closePreview"
	>
		<Tabs
			v-model:value="mode"
			:tabs="tabs"
			:disabled="busy"
			aria-label="Review method"
			class="mb-4"
		/>
		<fieldset
			v-if="mode === 'filters'"
			role="tabpanel"
			aria-label="By filters"
			:disabled="busy"
			class="m-0 flex min-w-0 flex-col gap-6 border-0 p-0"
		>
			<p class="m-0 text-secondary">
				Choose which projects to include and the order to review them in.
			</p>
			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 px-0 text-lg font-semibold text-contrast">Project type</legend>
				<div class="flex flex-wrap gap-2 gap-x-1.5">
					<Button
						v-bind="filterButtonProps(!draft.project_types.length)"
						@click="draft.project_types = []"
					>
						All
					</Button>
					<Button
						v-for="type in moderationProjectTypes"
						:key="type.value"
						v-bind="filterButtonProps(draft.project_types.includes(type.value))"
						@click="toggleProjectType(type.value)"
					>
						{{ type.label }}
					</Button>
				</div>
			</fieldset>

			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 px-0 text-lg font-semibold text-contrast">Submission</legend>
				<div class="flex flex-wrap gap-2 gap-x-1.5">
					<Button
						v-bind="filterButtonProps(!draft.submission_kinds.length)"
						@click="draft.submission_kinds = []"
					>
						All
					</Button>
					<Button
						v-for="kind in moderationSubmissionKinds"
						:key="kind.value"
						v-bind="filterButtonProps(draft.submission_kinds.includes(kind.value))"
						@click="toggleSubmissionKind(kind.value)"
					>
						{{ kind.label }}
					</Button>
				</div>
			</fieldset>

			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 px-0 text-lg font-semibold text-contrast">Tech review</legend>
				<SegmentedControl
					v-model="draft.tech_review"
					:items="moderationTechReviewOptions.map((option) => option.value)"
					:format-label="(value) => techReviewShortLabel(value) ?? value"
					:disabled="busy"
				/>
			</fieldset>

			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 px-0 text-lg font-semibold text-contrast">Review flags</legend>
				<MultiSelect
					v-model="draft.project_flags"
					:options="flagOptions"
					:disabled="busy"
					placeholder="All flags"
					searchable
					search-placeholder="Search flags"
					:no-options-message="
						flagKeysError
							? 'Couldn’t load flags.'
							: flagKeysPending
								? 'Loading flags…'
								: 'No flags yet.'
					"
				/>
			</fieldset>
			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 text-lg font-semibold text-contrast">Order</legend>
				<Combobox
					v-model="draftSort"
					:options="sortOptions"
					:disabled="busy"
					aria-label="Review order"
					:max-height="480"
					listbox
				/>
				<Checkbox v-model="temporary" label="Temporary queue" class="mt-5" />
			</fieldset>
		</fieldset>

		<fieldset
			v-if="open"
			v-show="mode === 'ids'"
			role="tabpanel"
			aria-label="By project IDs"
			:disabled="busy"
			class="m-0 min-w-0 border-0 p-0"
		>
			<ModerationProjectIdsInput
				v-model="projectIds"
				v-model:input="projectIdsInput"
				:disabled="busy"
				preview-description="Preview the IDs that will be moderated."
			>
				<template #footer>
					<div class="flex items-center gap-2 px-3">
						<Checkbox :id="skipProcessedIdsId" v-model="skipProcessedIdsDraft" />
						<label class="text-xs text-secondary" :for="skipProcessedIdsId">
							Skip IDs that have already been processed
						</label>
					</div>
				</template>
			</ModerationProjectIdsInput>
			<Checkbox v-model="temporary" label="Temporary queue" />
		</fieldset>

		<template #actions>
			<div v-if="mode === 'filters'" class="flex flex-wrap items-center justify-between gap-3">
				<p class="m-0 text-sm text-secondary" aria-live="polite">
					<template v-if="busy">Preparing queue…</template>
					<template v-else-if="previewError || totalError">
						Couldn’t count projects. <Button size="sm" @click="retryCounts">Retry</Button>
					</template>
					<template v-else-if="!preview || !total">Counting matches…</template>
					<template v-else>
						<strong class="text-contrast">{{ formatNumber.format(preview.total) }}</strong>
						/ {{ formatNumber.format(total.total) }} projects
					</template>
				</p>
				<div class="ml-auto flex flex-wrap gap-2">
					<Button type="outlined" :disabled="busy" @click="viewTable">View table</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="busy || previewError || totalError || !total || !preview?.total"
						@click="emit('start', selected, temporary)"
					>
						Start queue
					</Button>
				</div>
			</div>
			<div v-else class="flex items-center justify-end gap-2">
				<Button type="outlined" :disabled="busy || !projectIds.length" @click="viewProjects">
					View table
				</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="busy || !projectIds.length"
					@click="startIds"
				>
					{{ busy ? 'Preparing queue…' : 'Start queue' }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	Button,
	Checkbox,
	Combobox,
	injectModrinthClient,
	MultiSelect,
	NewModal,
	SegmentedControl,
	Tabs,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import { projectFlagKeysQueryOptions } from '~/composables/queries/project-flag'
import {
	defaultModerationQueueFilters,
	moderationFlagOptions,
	moderationProjectTypes,
	type ModerationQueueFilters,
	type ModerationQueueKind,
	moderationQueueRequest,
	type ModerationQueueSelection,
	moderationSubmissionKinds,
	moderationTechReviewOptions,
	queueSortOptions,
	techReviewShortLabel,
	tickedValues,
} from '~/helpers/moderation-queue'

import ModerationProjectIdsInput from './ModerationProjectIdsInput.vue'

const props = defineProps<{
	filters: ModerationQueueFilters
	skipProcessedIds: boolean
	busy: boolean
	sort: ModerationQueueSelection['sort']
	queue: ModerationQueueKind
	scheduledOutcomes: ModerationQueueSelection['scheduled_outcomes']
}>()

const emit = defineEmits<{
	startIds: [ids: string[], skipProcessedIds: boolean, temporary: boolean]
	view: [selection: ModerationQueueSelection]
	viewProjects: [projects: string[]]
	start: [selection: ModerationQueueSelection, temporary: boolean]
}>()

const client = injectModrinthClient()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const open = ref(false)
const mode = ref<string | number>('filters')
const tabs = [
	{ value: 'filters', label: 'By filters' },
	{ value: 'ids', label: 'By project IDs' },
]
const projectIds = ref<string[]>([])
const projectIdsInput = ref('')
const skipProcessedIdsDraft = ref(props.skipProcessedIds)
const skipProcessedIdsId = useId()
const filtersVisible = computed(() => open.value && mode.value === 'filters')
const draft = ref(defaultModerationQueueFilters())
const sortOptions = computed(() => queueSortOptions(props.queue))
const draftSort = ref(props.sort)
/** Starts the queue without saving it, keeping the saved queue to come back to. */
const temporary = ref(false)
const formatNumber = new Intl.NumberFormat('en')
const selected = computed<ModerationQueueSelection>(() => ({
	...draft.value,
	queue_kind: props.queue,
	scheduled_outcomes: props.scheduledOutcomes,
	sort: draftSort.value,
}))
const totalRequest = computed(() => ({
	queue: moderationQueueRequest(selected.value).queue,
	limit: 1,
}))
const previewRequest = computed(() => {
	const { project_types, submission_kind, project_flags, tech_review } = moderationQueueRequest(
		selected.value,
	)
	return {
		...totalRequest.value,
		project_types: project_types?.length ? project_types : undefined,
		submission_kind,
		project_flags: project_flags?.length ? [...project_flags].sort() : undefined,
		tech_review,
	}
})

const {
	data: flagKeys,
	isPending: flagKeysPending,
	isError: flagKeysError,
} = useQuery({ ...projectFlagKeysQueryOptions(client), enabled: filtersVisible })
const flagOptions = computed(() =>
	moderationFlagOptions(flagKeys.value ?? [], draft.value.project_flags),
)

const {
	data: preview,
	isError: previewError,
	refetch: retryPreview,
} = useQuery({
	queryKey: computed(() => ['moderation-projects', 'count', previewRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryQueueIds(queryKey[2], signal),
	enabled: filtersVisible,
})

const {
	data: total,
	isError: totalError,
	refetch: retryTotal,
} = useQuery({
	queryKey: computed(() => ['moderation-projects', 'count', totalRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryQueueIds(queryKey[2], signal),
	enabled: filtersVisible,
})

function retryCounts() {
	if (previewError.value) void retryPreview()
	if (totalError.value) void retryTotal()
}

function filterButtonProps(selected: boolean) {
	return {
		'aria-pressed': selected,
		type: 'base',
		class: [
			'!py-1.5',
			selected && '!bg-brand-highlight !text-brand !shadow-[inset_0_0_0_1px_var(--color-brand)]',
		],
	} as const
}

function toggleSubmissionKind(kind: Labrinth.Moderation.Internal.QueueSubmissionKind) {
	draft.value.submission_kinds = tickedValues(
		moderationSubmissionKinds,
		draft.value.submission_kinds.includes(kind)
			? draft.value.submission_kinds.filter((selected) => selected !== kind)
			: [...draft.value.submission_kinds, kind],
	)
}

function toggleProjectType(type: string) {
	draft.value.project_types = draft.value.project_types.includes(type)
		? draft.value.project_types.filter((selected) => selected !== type)
		: [...draft.value.project_types, type]
}

function viewProjects() {
	if (!projectIds.value.length) return
	emit('viewProjects', projectIds.value)
	modal.value?.hide()
}

function startIds() {
	if (projectIds.value.length) {
		emit('startIds', projectIds.value, skipProcessedIdsDraft.value, temporary.value)
	}
}

function show() {
	mode.value = 'filters'
	draftSort.value = props.sort
	temporary.value = false
	projectIdsInput.value = ''
	skipProcessedIdsDraft.value = props.skipProcessedIds
	draft.value = {
		...props.filters,
		project_types: [...props.filters.project_types],
		submission_kinds: [...props.filters.submission_kinds],
		project_flags: [...props.filters.project_flags],
	}
	open.value = true
	modal.value?.show()
}

function closePreview() {
	open.value = false
}

function viewTable() {
	emit('view', selected.value)
	modal.value?.hide()
}

defineExpose({ show })
</script>
