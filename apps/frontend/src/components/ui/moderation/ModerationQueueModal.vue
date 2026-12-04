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
						v-bind="filterButtonProps(!draft.submission_kind)"
						@click="draft.submission_kind = undefined"
					>
						All
					</Button>
					<Button
						v-for="kind in moderationSubmissionKinds"
						:key="kind.value"
						v-bind="filterButtonProps(draft.submission_kind === kind.value)"
						@click="draft.submission_kind = kind.value"
					>
						{{ kind.label }}
					</Button>
				</div>
			</fieldset>

			<label class="flex flex-col gap-2">
				<span class="text-lg font-semibold text-contrast">Review flags</span>
				<Input v-model="flagKeysInput" placeholder="All flags" aria-label="Review flag keys" />
				<span class="text-sm text-secondary">Enter flag keys separated by commas.</span>
			</label>
			<fieldset class="m-0 min-w-0 border-0 p-0">
				<legend class="mb-2 text-lg font-semibold text-contrast">Order</legend>
				<SegmentedControl
					v-model="draftOrder"
					:items="orderOptions.map((option) => option.value)"
					:format-label="
						(value) => orderOptions.find((option) => option.value === value)?.label ?? value
					"
					:disabled="busy"
					aria-label="Review order"
				/>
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
			<ModerationProjectIdsInput ref="idInput" :skip-processed-ids="skipProcessedIds" />
		</fieldset>

		<template #actions>
			<div v-if="mode === 'filters'" class="flex flex-wrap items-center justify-between gap-3">
				<p class="m-0 text-sm text-secondary" aria-live="polite">
					<template v-if="busy">{{ progress || 'Preparing queue…' }}</template>
					<template v-else-if="previewError || totalError">
						Couldn’t count projects. <Button size="sm" @click="retryCounts">Retry</Button>
					</template>
					<template v-else-if="previewPending || !preview || !total">Counting matches…</template>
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
						:disabled="
							busy || previewPending || previewError || totalError || !total || !preview?.total
						"
						@click="emit('start', selected)"
						>Start queue</Button
					>
				</div>
			</div>
			<div v-else class="flex items-center justify-end gap-3">
				<Button
					type="colored"
					color="brand"
					:disabled="busy || !idInput?.projectIds.length"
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
import { Button, injectModrinthClient, Input, NewModal, SegmentedControl, Tabs } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { refDebounced } from '@vueuse/core'

import ModerationProjectIdsInput from './ModerationProjectIdsInput.vue'

import {
	defaultModerationQueueFilters,
	type ModerationQueueFilters,
	moderationProjectTypes,
	moderationSubmissionKinds,
	queueOrderOptions,
	type ModerationQueueSelection,
} from '~/helpers/moderation-queue'

const props = defineProps<{
	filters: ModerationQueueFilters
	skipProcessedIds: boolean
	busy: boolean
	progress: string
	order: ModerationQueueSelection['order']
	queue: Labrinth.Moderation.Internal.QueueKind
}>()

const emit = defineEmits<{
	startIds: [ids: string[], skipProcessedIds: boolean]
	view: [selection: ModerationQueueSelection]
	start: [selection: ModerationQueueSelection]
}>()

const client = injectModrinthClient()
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const open = ref(false)
const mode = ref<string | number>('filters')
const tabs = [
	{ value: 'filters', label: 'By filters' },
	{ value: 'ids', label: 'By project IDs' },
]
const idInput = useTemplateRef<InstanceType<typeof ModerationProjectIdsInput>>('idInput')
const filtersVisible = computed(() => open.value && mode.value === 'filters')
const draft = ref(defaultModerationQueueFilters())
const orderOptions = computed(() => queueOrderOptions(props.queue))
const draftOrder = ref(props.order)
const flagKeysInput = ref('')
const debouncedFlagKeysInput = refDebounced(flagKeysInput, 200)
const formatNumber = new Intl.NumberFormat('en')
const selected = computed<ModerationQueueSelection>(() => ({
	...draft.value,
	queue_kind: props.queue,
	project_flags: parseFlagKeys(flagKeysInput.value),
	order: draftOrder.value,
}))
const totalRequest = computed(() => ({ queue_kind: props.queue, limit: 0 }))
const previewRequest = computed(() => {
	const { project_types, submission_kind } = draft.value
	const projectFlags = parseFlagKeys(debouncedFlagKeysInput.value)
	return {
		...totalRequest.value,
		project_types: project_types.length ? project_types : undefined,
		submission_kind,
		project_flags: projectFlags.length ? projectFlags : undefined,
	}
})
const previewPending = computed(() => flagKeysInput.value !== debouncedFlagKeysInput.value)

const {
	data: preview,
	isError: previewError,
	refetch: retryPreview,
} = useQuery({
	queryKey: computed(() => ['moderation-projects', 'count', previewRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryQueue(queryKey[2], signal),
	enabled: computed(() => filtersVisible.value && !previewPending.value),
})

const {
	data: total,
	isError: totalError,
	refetch: retryTotal,
} = useQuery({
	queryKey: computed(() => ['moderation-projects', 'count', totalRequest.value] as const),
	queryFn: ({ queryKey, signal }) =>
		client.labrinth.moderation_internal.queryQueue(queryKey[2], signal),
	enabled: filtersVisible,
})

function parseFlagKeys(input: string) {
	return [...new Set(input.split(',').map((key) => key.trim()).filter(Boolean))].sort()
}

function retryCounts() {
	if (previewError.value) void retryPreview()
	if (totalError.value) void retryTotal()
}

function filterButtonProps(selected: boolean) {
	return {
		'aria-pressed': selected,
		type: selected ? 'colored' : 'base',
		color: selected ? 'green' : undefined,
		class: [
			'!py-1.5',
			selected && '!bg-[var(--color-button-bg-selected)] !text-[var(--color-button-text-selected)]',
		],
	} as const
}

function toggleProjectType(type: string) {
	draft.value.project_types = draft.value.project_types.includes(type)
		? draft.value.project_types.filter((selected) => selected !== type)
		: [...draft.value.project_types, type]
}

function startIds() {
	if (idInput.value?.projectIds.length) {
		emit('startIds', idInput.value.projectIds, idInput.value.skipProcessedIds)
	}
}

function show() {
	mode.value = 'filters'
	draftOrder.value = props.order
	flagKeysInput.value = props.filters.project_flags.join(', ')
	draft.value = {
		...props.filters,
		project_types: [...props.filters.project_types],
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
