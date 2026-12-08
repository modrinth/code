<template>
	<div class="flex min-w-0 flex-col gap-2 rounded-xl bg-surface-3 p-3">
		<div class="flex flex-wrap items-start justify-between gap-2">
			<div class="min-w-0">
				<label :for="inputId" class="block break-all font-mono text-sm font-semibold text-contrast">
					{{ parameter.name }}
				</label>
				<span class="block text-xs text-secondary">
					Flags when value {{ parameter.ops.join(' / ') }} threshold
				</span>
			</div>
			<div class="flex items-center gap-1">
				<span
					v-if="changed"
					v-tooltip="`Run value: ${parameter.initial}`"
					class="text-xs tabular-nums text-secondary line-through"
				>
					{{ parameter.initial }}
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
				<IconButton
					v-if="changed"
					v-tooltip="'Reset to run value'"
					type="quiet"
					size="sm"
					:label="`Reset ${parameter.name}`"
					@click="emit('commit', parameter.initial)"
				>
					<UndoIcon aria-hidden="true" />
				</IconButton>
			</div>
		</div>

		<template v-if="parameter.type === 'number'">
			<ClientOnly v-if="parameter.observed.length">
				<DistributionChart
					:parameter="parameter"
					:threshold="draftNumber ?? parameter.initial"
					:op="singleOp"
				/>
			</ClientOnly>
			<input
				:value="draftNumber"
				:min="parameter.min"
				:max="parameter.max"
				:step="parameter.step"
				:disabled="parameter.min === parameter.max"
				:aria-label="`${parameter.name} threshold slider`"
				type="range"
				class="w-full accent-[var(--color-brand)]"
				@input="draftNumber = ($event.target as HTMLInputElement).valueAsNumber"
				@change="commit(($event.target as HTMLInputElement).valueAsNumber)"
			/>
			<div class="flex justify-between gap-2 text-xs tabular-nums text-secondary">
				<span>{{ formatThreshold(parameter.min) }}</span>
				<span v-if="liveMatches !== undefined" class="font-medium text-primary">
					{{ liveMatches.toLocaleString('en-US') }} of
					{{ parameter.observed.length.toLocaleString('en-US') }} values match
				</span>
				<span v-else>{{ parameter.observed.length.toLocaleString('en-US') }} values</span>
				<span>{{ formatThreshold(parameter.max) }}</span>
			</div>
		</template>

		<div v-else-if="parameter.type === 'boolean'" class="flex flex-wrap items-center gap-3 text-sm">
			<Toggle
				:id="inputId"
				:model-value="Boolean(value)"
				small
				@update:model-value="emit('commit', Boolean($event))"
			/>
			<span class="font-mono">{{ value }}</span>
			<span class="tabular-nums text-secondary">
				Observed · false {{ parameter.bins[0].toLocaleString('en-US') }} · true
				{{ parameter.bins[1].toLocaleString('en-US') }}
			</span>
		</div>

		<Combobox
			v-else
			:model-value="String(value)"
			:options="stringOptions"
			searchable
			@update:model-value="emit('commit', $event)"
		/>
	</div>
</template>

<script setup lang="ts">
import type { FlagComparison } from '@modrinth/api-client'
import { UndoIcon } from '@modrinth/assets'
import { Combobox, IconButton, Input, Toggle } from '@modrinth/ui'

import DistributionChart from './distribution-chart.client.vue'
import { countMatching, formatThreshold, type Parameter } from './tuning-parameters'

const props = defineProps<{
	parameter: Parameter
	value: FlagComparison['rule_value']
}>()
const emit = defineEmits<{ commit: [value: FlagComparison['rule_value']] }>()

const inputId = useId()
const changed = computed(() => props.value !== props.parameter.initial)

/** The value shown while dragging or typing; the preview only updates on commit. */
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
const liveMatches = computed(() =>
	numeric.value && singleOp.value && draftNumber.value !== undefined
		? countMatching(numeric.value.observed, singleOp.value, draftNumber.value)
		: undefined,
)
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

function commit(value: number) {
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
