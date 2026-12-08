<template>
	<section class="universal-card !mb-4 flex min-w-0 flex-col gap-4" aria-label="Rule tuning">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="min-w-0">
				<h2 class="m-0 text-lg font-semibold text-contrast">Tuning</h2>
				<p class="m-0 text-sm text-secondary">
					{{
						tuning.changedCount.value
							? `${tuning.changedCount.value} ${tuning.changedCount.value === 1 ? 'threshold' : 'thresholds'} changed · kept in this browser for this run`
							: 'Drag a slider or type a value. Results update when you let go.'
					}}
				</p>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button :disabled="!tuning.changedCount.value" @click="tuning.resetThresholds()">
					<UndoIcon aria-hidden="true" /> Reset all
				</Button>
				<Button :disabled="!jsonKeys.size" @click="copyThresholds">
					<CopyIcon aria-hidden="true" /> Copy thresholds
				</Button>
				<Button :disabled="!jsonKeys.size" @click="openImport">
					<UploadIcon aria-hidden="true" /> Import thresholds
				</Button>
			</div>
		</div>

		<dl class="m-0 grid grid-cols-3 gap-2" aria-label="Proposed outcomes">
			<div
				v-for="(label, outcome) in tuningOutcomeLabels"
				:key="outcome"
				class="rounded-xl bg-surface-3 px-3 py-2"
			>
				<dt class="text-sm text-secondary">{{ label }}</dt>
				<dd class="m-0 flex items-baseline gap-2">
					<span class="text-xl font-semibold tabular-nums text-contrast">
						{{ tuning.outcomeCounts.value.tuned[outcome].toLocaleString('en-US') }}
					</span>
					<span
						v-if="outcomeDelta(outcome)"
						class="text-sm font-medium tabular-nums text-secondary"
					>
						{{ formatDelta(outcomeDelta(outcome)) }}
					</span>
				</dd>
			</div>
		</dl>

		<div class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				placeholder="Search rules, flags, or thresholds…"
				aria-label="Search tuning rules"
				wrapper-class="w-full max-w-sm"
				clearable
			/>
			<Checkbox v-model="changedOnly" label="Changed only" />
		</div>

		<p v-if="!tunableRules.length" class="m-0 text-sm text-secondary">
			The candidates in this run have no tunable thresholds.
		</p>
		<p v-else-if="!visibleRules.length" class="m-0 text-sm text-secondary">
			No rules match your search.
		</p>
		<div class="flex flex-col gap-2">
			<details
				v-for="rule in visibleRules"
				:key="rule.id"
				class="group rounded-xl border border-solid border-surface-5 bg-surface-2"
				:open="expanded.has(rule.id)"
				@toggle="setExpanded(rule.id, ($event.target as HTMLDetailsElement).open)"
			>
				<summary
					class="flex cursor-pointer list-none flex-wrap items-center justify-between gap-2 px-3 py-2 [&::-webkit-details-marker]:hidden"
				>
					<span class="flex min-w-0 items-center gap-2">
						<ChevronRightIcon
							class="size-4 shrink-0 transition-transform group-open:rotate-90"
							aria-hidden="true"
						/>
						<span class="font-medium text-contrast">{{ rule.name }}</span>
						<span
							v-if="ruleChanged(rule.id)"
							class="rounded-full bg-brand-highlight px-2 text-xs font-medium text-brand"
						>
							Changed
						</span>
					</span>
					<FlagCountChange :counts="ruleCounts(rule)" />
				</summary>
				<div
					v-if="expanded.has(rule.id)"
					class="flex flex-col gap-4 border-0 border-t border-solid border-surface-5 p-3"
				>
					<section v-for="flag in rule.flags" :key="flag.key" class="flex flex-col gap-2">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<h3 class="m-0 min-w-0 text-sm font-medium text-contrast">
								{{ flag.name }}
								<code class="ml-1 text-xs font-normal text-secondary">{{ flag.key }}</code>
							</h3>
							<FlagCountChange :counts="flagCounts(rule.id, flag.key)" />
						</div>
						<div
							v-if="flag.parameters.length"
							class="grid min-w-0 gap-2"
							:class="{ 'lg:grid-cols-2': flag.parameters.length > 1 }"
						>
							<ParameterControl
								v-for="parameter in flagParameters(rule, flag)"
								:key="parameter.name"
								:parameter="parameter"
								:value="tuning.thresholdValue(parameter)"
								@commit="tuning.setThreshold(parameter, $event)"
							/>
						</div>
						<p v-else class="m-0 text-sm text-secondary">
							No thresholds. This flag is raised whenever the rule emits it.
						</p>
					</section>
					<Button
						v-if="ruleChanged(rule.id)"
						class="self-start"
						@click="tuning.resetThresholds(rule.id)"
					>
						<UndoIcon aria-hidden="true" /> Reset {{ rule.name }}
					</Button>
				</div>
			</details>
		</div>
		<p v-if="untunableRules.length" class="m-0 text-sm text-secondary">
			No thresholds: {{ untunableRules.join(', ') }}
		</p>
		<NewModal
			ref="importModal"
			header="Import thresholds"
			max-width="38rem"
			:initial-focus="() => importBody?.querySelector('textarea') ?? null"
		>
			<div ref="importBody" class="flex flex-col gap-3">
				<p class="m-0 text-sm text-secondary">
					Paste a JSON object of threshold names and values. Import updates the listed thresholds
					in this run’s preview. Shared names use keys in the form <code>/rule-id/name</code>.
				</p>
				<Textarea
					v-model="importJson"
					aria-label="Threshold JSON"
					:aria-describedby="importError ? importErrorId : undefined"
					:error="!!importError"
					:rows="9"
					:spellcheck="false"
					input-class="font-mono"
					@update:model-value="importError = ''"
				/>
			<p v-if="importError" :id="importErrorId" role="alert" class="m-0 break-words text-sm text-red">
					{{ importError }}
				</p>
			</div>
			<template #actions>
				<div class="flex justify-end gap-2">
					<Button @click="importModal?.hide()">Cancel</Button>
					<Button
						type="colored"
						color="brand"
						:disabled="!importJson?.trim()"
						@click="importThresholds"
					>
						Import thresholds
					</Button>
				</div>
			</template>
		</NewModal>
	</section>
</template>

<script setup lang="ts">
import { ChevronRightIcon, CopyIcon, SearchIcon, UndoIcon, UploadIcon } from '@modrinth/assets'
import { Button, Checkbox, injectNotificationManager, Input, NewModal, Textarea } from '@modrinth/ui'

import FlagCountChange from './flag-count-change.vue'
import ParameterControl from './parameter-control.vue'
import type { TuningOutcome } from './resolve-checks'
import { tuningOutcomeLabels } from './run-preview'
import { parseThresholdJson, thresholdJsonKeys } from './threshold-json'
import type { Parameter, TuningFlag, TuningRule } from './tuning-parameters'
import { flagCountKey, type FlagCounts, type RunTuning } from './use-run-tuning'

const props = defineProps<{ tuning: RunTuning }>()
const { addNotification } = injectNotificationManager()
const importModal = useTemplateRef<InstanceType<typeof NewModal>>('importModal')
const importBody = useTemplateRef<HTMLDivElement>('importBody')
const importErrorId = useId()
const importJson = ref<string | undefined>('')
const importError = ref('')
const jsonKeys = computed(() =>
	thresholdJsonKeys(props.tuning.rules.value.flatMap((rule) => rule.parameters)),
)

const search = ref('')
const changedOnly = ref(false)
const expanded = ref(new Set<string>())

async function copyThresholds(event: MouseEvent) {
	const view = (event.currentTarget as HTMLElement).ownerDocument.defaultView
	const clipboard = view?.navigator.clipboard
	try {
		if (!clipboard) throw new Error('Clipboard unavailable')
		const values = Object.fromEntries(
			Array.from(jsonKeys.value, ([key, parameter]) => [key, props.tuning.thresholdValue(parameter)]),
		)
		await clipboard.writeText(JSON.stringify(values, null, 2))
		addNotification({ title: 'Thresholds copied', type: 'success' })
	} catch {
		addNotification({ title: 'Could not copy thresholds', type: 'error' })
	}
}

function openImport(event: MouseEvent) {
	importJson.value = ''
	importError.value = ''
	importModal.value?.show(event)
}

function importThresholds() {
	try {
		props.tuning.applyThresholds(parseThresholdJson(importJson.value ?? '', jsonKeys.value))
		importModal.value?.hide()
		addNotification({ title: 'Thresholds imported', type: 'success' })
	} catch (error) {
		importError.value = error instanceof Error ? error.message : 'Could not import thresholds.'
	}
}

function setExpanded(ruleId: string, open: boolean) {
	if (open === expanded.value.has(ruleId)) return
	const next = new Set(expanded.value)
	if (open) next.add(ruleId)
	else next.delete(ruleId)
	expanded.value = next
}

const tunableRules = computed(() =>
	props.tuning.rules.value.filter((rule) => rule.parameters.length > 0),
)
const untunableRules = computed(() =>
	props.tuning.rules.value.filter((rule) => !rule.parameters.length).map((rule) => rule.name),
)
const visibleRules = computed(() => {
	const term = search.value.trim().toLowerCase()
	return tunableRules.value.filter(
		(rule) =>
			(!changedOnly.value || ruleChanged(rule.id)) &&
			(!term ||
				[
					rule.name,
					...rule.flags.flatMap((flag) => [flag.name, flag.key]),
					...rule.parameters.map((parameter) => parameter.name),
				].some((text) => text.toLowerCase().includes(term))),
	)
})

function ruleChanged(ruleId: string) {
	return Object.keys(props.tuning.thresholds.value[ruleId] ?? {}).length > 0
}

function flagParameters(rule: TuningRule, flag: TuningFlag): Parameter[] {
	return flag.parameters.flatMap((name) => rule.parameters.find((p) => p.name === name) ?? [])
}

function flagCounts(ruleId: string, flagKey: string): FlagCounts {
	return (
		props.tuning.flagCounts.value.get(flagCountKey(ruleId, flagKey)) ?? { original: 0, tuned: 0 }
	)
}

function ruleCounts(rule: TuningRule): FlagCounts {
	return rule.flags.reduce(
		(total, flag) => {
			const counts = flagCounts(rule.id, flag.key)
			return { original: total.original + counts.original, tuned: total.tuned + counts.tuned }
		},
		{ original: 0, tuned: 0 },
	)
}

function outcomeDelta(outcome: TuningOutcome) {
	const { original, tuned } = props.tuning.outcomeCounts.value
	return tuned[outcome] - original[outcome]
}

function formatDelta(delta: number) {
	return `${delta > 0 ? '+' : '−'}${Math.abs(delta).toLocaleString('en-US')}`
}
</script>
