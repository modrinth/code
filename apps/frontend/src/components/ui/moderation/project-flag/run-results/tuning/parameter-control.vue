<template>
	<div class="flex min-w-0 flex-col gap-3 rounded-xl bg-surface-3 p-3 text-sm">
		<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
			<div class="min-w-0">
				<label v-tooltip="parameter.name" :for="inputId" class="block font-medium text-contrast">
					{{ label }}
				</label>
			</div>
			<div class="flex items-center gap-2">
				<span
					v-if="changed"
					v-tooltip="'Value used by the run'"
					class="tabular-nums text-secondary line-through"
				>
					{{ formatValue(parameter.initial) }}
				</span>
				<Input
					v-if="parameter.type === 'number'"
					:id="inputId"
					:model-value="draftNumber"
					type="number"
					:input-attrs="{ step: 'any' }"
					size="small"
					wrapper-class="w-28"
					input-class="text-right tabular-nums"
					:aria-label="`${parameter.name} threshold`"
					@update:model-value="draftNumber = typeof $event === 'number' ? $event : undefined"
					@change="commitTypedNumber"
					@keydown.enter="commitTypedNumber"
				/>
				<Toggle
					v-else-if="parameter.type === 'boolean'"
					:id="inputId"
					:model-value="Boolean(value)"
					small
					@update:model-value="emit('commit', Boolean($event))"
				/>
				<Combobox
					v-else
					:model-value="String(value)"
					:options="stringOptions"
					searchable
					class="w-56"
					@update:model-value="emit('commit', $event)"
				/>
				<IconButton
					v-if="changed"
					v-tooltip="'Reset to run value'"
					type="quiet"
					size="sm"
					:label="`Reset ${parameter.name}`"
					@click="emit('commit', parameter.initial)"
				>
					<RotateCounterClockwiseIcon aria-hidden="true" />
				</IconButton>
			</div>
		</div>

		<div v-if="numeric" class="flex min-w-0 flex-col gap-1">
			<ClientOnly v-if="numeric.observed.length">
				<DistributionChart
					:parameter="numeric"
					:threshold="draftNumber ?? numeric.initial"
					:op="singleOp"
				/>
			</ClientOnly>
			<input
				:value="draftNumber"
				:min="numeric.min"
				:max="numeric.max"
				:step="numeric.step"
				:disabled="numeric.min === numeric.max"
				:aria-label="`${parameter.name} threshold slider`"
				type="range"
				class="threshold-slider m-0 h-5 min-h-0 w-full cursor-ew-resize border-0 bg-transparent p-0 shadow-none outline-none focus:shadow-none focus:outline-none focus-visible:outline-none"
				@input="previewSlider"
				@pointercancel="cancelSlider"
				@change="commit(($event.target as HTMLInputElement).valueAsNumber)"
			/>
			<div class="flex items-center justify-between gap-2 tabular-nums text-secondary">
				<span>{{ formatThreshold(numeric.min) }}</span>
				<span
					v-if="liveMatches !== undefined"
					class="inline-flex flex-wrap items-center justify-center gap-1.5"
					aria-live="polite"
				>
					<span class="font-medium text-purple">{{ liveMatches.toLocaleString('en-US') }}</span>
					of {{ numeric.observed.length.toLocaleString('en-US') }} projects match
					<DeltaBadge v-if="matchDelta" :delta="matchDelta" />
				</span>
				<span v-else>{{ numeric.observed.length.toLocaleString('en-US') }} projects</span>
				<span>{{ formatThreshold(numeric.max) }}</span>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { FlagComparison } from '@modrinth/api-client'
import { RotateCounterClockwiseIcon } from '@modrinth/assets'
import { Combobox, IconButton, Input, Toggle } from '@modrinth/ui'

import { countMatching, formatThreshold, type Parameter } from '../../tuning-parameters'
import DeltaBadge from './delta-badge.vue'
import DistributionChart from './distribution-chart.client.vue'

const props = defineProps<{
	parameter: Parameter
	value: FlagComparison['rule_value']
}>()
const emit = defineEmits<{
	commit: [value: FlagComparison['rule_value']]
	preview: [value: number | undefined]
}>()

const inputId = useId()
const changed = computed(() => props.value !== props.parameter.initial)

/** The value shown while dragging or typing. */
const draftNumber = ref<number | undefined>()
watch(
	() => props.value,
	(value) => {
		draftNumber.value = typeof value === 'number' ? value : undefined
	},
	{ immediate: true },
)

const numeric = computed(() => (props.parameter.type === 'number' ? props.parameter : undefined))
const singleOp = computed(() =>
	props.parameter.ops.length === 1 ? props.parameter.ops[0] : undefined,
)

/** The last segment of the threshold name, e.g. `min_confidence` → `Min confidence`. */
const label = computed(() => {
	const words = (props.parameter.name.split('.').at(-1) ?? props.parameter.name).replace(/_/g, ' ')
	return words.charAt(0).toUpperCase() + words.slice(1)
})

function matches(threshold: number | undefined) {
	return numeric.value && singleOp.value && threshold !== undefined
		? countMatching(numeric.value.observed, singleOp.value, threshold)
		: undefined
}
const liveMatches = computed(() => matches(draftNumber.value))
const matchDelta = computed(() => {
	const initial = matches(numeric.value?.initial)
	return liveMatches.value === undefined || initial === undefined ? 0 : liveMatches.value - initial
})

const stringOptions = computed(() => {
	if (props.parameter.type !== 'string') return []
	const counts = new Map(props.parameter.values)
	if (!counts.has(props.parameter.initial)) counts.set(props.parameter.initial, 0)
	const current = String(props.value)
	if (!counts.has(current)) counts.set(current, 0)
	return [...counts].map(([value, count]) => ({
		value,
		label: `${value} (${count.toLocaleString('en-US')})`,
	}))
})

function formatValue(value: FlagComparison['rule_value']) {
	return typeof value === 'number' ? formatThreshold(value) : String(value)
}

let cancelFrame: (() => void) | undefined
let sliding = false

function previewSlider(event: Event) {
	const input = event.target as HTMLInputElement
	draftNumber.value = input.valueAsNumber
	sliding = true
	if (cancelFrame) return
	const view = input.ownerDocument.defaultView
	if (!view) return
	const frame = view.requestAnimationFrame(() => {
		cancelFrame = undefined
		emit('preview', draftNumber.value)
	})
	cancelFrame = () => view.cancelAnimationFrame(frame)
}

function cancelSlider() {
	cancelFrame?.()
	cancelFrame = undefined
	if (sliding) emit('preview', undefined)
	sliding = false
	draftNumber.value = typeof props.value === 'number' ? props.value : undefined
}

onBeforeUnmount(cancelSlider)

function commit(value: number) {
	cancelSlider()
	if (!Number.isFinite(value)) return
	draftNumber.value = value
	emit('commit', value)
}

function commitTypedNumber() {
	if (draftNumber.value === undefined || !Number.isFinite(draftNumber.value)) {
		draftNumber.value = typeof props.value === 'number' ? props.value : undefined
		return
	}
	if (draftNumber.value !== props.value) emit('commit', draftNumber.value)
}
</script>

<style scoped>
.threshold-slider::-webkit-slider-runnable-track {
	height: 0.375rem;
	border-radius: 9999px;
	background: var(--surface-5);
}

.threshold-slider::-moz-range-track {
	height: 0.375rem;
	border-radius: 9999px;
	background: var(--surface-5);
}

.threshold-slider::-webkit-slider-thumb {
	appearance: none;
	margin-top: -0.3125rem;
	width: 1rem;
	height: 1rem;
	border: 0;
	border-radius: 9999px;
	background: var(--color-purple);
}

.threshold-slider::-moz-range-thumb {
	width: 1rem;
	height: 1rem;
	border: 0;
	border-radius: 9999px;
	background: var(--color-purple);
}

.threshold-slider:disabled::-webkit-slider-thumb {
	background: var(--surface-5);
}

.threshold-slider:disabled::-moz-range-thumb {
	background: var(--surface-5);
}
</style>
