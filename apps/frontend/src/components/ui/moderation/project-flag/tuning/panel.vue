<template>
	<section class="universal-card mb-4 flex min-w-0 flex-col gap-4" aria-label="Rule tuning">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h2 class="m-0 text-lg font-semibold text-contrast">Tuning run</h2>
			<div class="flex gap-2">
				<Button :disabled="!dirty" @click="thresholds = {}">Reset thresholds</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="!dirty || !finished"
					:loading="prepare.isPending.value"
					@click="reviewChanges"
				>
					Review changes
				</Button>
			</div>
		</div>
		<dl class="m-0 flex flex-wrap gap-x-6 gap-y-2" aria-label="Proposed outcomes">
			<div v-for="(label, outcome) in tuningOutcomeLabels" :key="outcome">
				<dt class="text-sm text-secondary">{{ label }}</dt>
				<dd class="m-0 text-lg font-semibold tabular-nums">{{ counts[outcome] }}</dd>
			</div>
		</dl>
		<p v-if="!finished" class="m-0 text-sm text-secondary">
			Results are still coming in. You can save thresholds after the run finishes.
		</p>
		<p v-if="!parameters.length" class="m-0 text-sm text-secondary">
			The candidates in this run have no tunable thresholds.
		</p>
		<div v-else class="grid min-w-0 gap-3 lg:grid-cols-2">
			<div
				v-for="(parameter, index) in parameters"
				:key="`${parameter.ruleId}:${parameter.name}`"
				class="flex min-w-0 flex-col gap-2 rounded-xl bg-surface-3 p-3"
			>
				<div class="flex flex-wrap items-center justify-between gap-2">
					<label :for="`${id}-${index}`" class="break-all font-mono text-sm font-semibold">
						{{ parameter.name }}
						<span class="block font-sans text-xs font-normal text-secondary">{{
							parameter.ruleName
						}}</span>
					</label>
					<input
						v-if="parameter.type === 'number'"
						type="number"
						step="any"
						:aria-label="`${parameter.name} rule value`"
						:value="thresholdValue(parameter)"
						class="w-28 text-right text-sm tabular-nums"
						@input="setNumericThreshold(parameter, $event.target as HTMLInputElement)"
						@blur="($event.target as HTMLInputElement).value = String(thresholdValue(parameter))"
					/>
					<output v-else :for="`${id}-${index}`" class="text-sm tabular-nums">
						{{ thresholdValue(parameter) }}
					</output>
				</div>
				<template v-if="parameter.type === 'number'">
					<div
						class="relative flex h-16 items-end gap-px border-b border-solid border-surface-5"
						role="img"
						:aria-label="`Distribution of ${parameter.name}, from ${parameter.min} to ${parameter.max}. Bins: ${parameter.bins.join(', ')}`"
					>
						<div
							v-for="(count, bin) in parameter.bins"
							:key="bin"
							class="flex-1 rounded-t-sm bg-surface-5"
							:style="{ height: `${(count / Math.max(1, ...parameter.bins)) * 100}%` }"
							:title="`${count} observations`"
						/>
						<div
							class="pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-brand"
							:style="{ left: `${thresholdPosition(parameter)}%` }"
						/>
					</div>
					<input
						:id="`${id}-${index}`"
						:value="thresholdValue(parameter)"
						:min="parameter.min"
						:max="parameter.max"
						:disabled="parameter.min === parameter.max"
						type="range"
						step="any"
						class="w-full accent-[var(--color-brand)]"
						@input="setThreshold(parameter, ($event.target as HTMLInputElement).valueAsNumber)"
					/>
					<div class="flex justify-between text-xs tabular-nums text-secondary" aria-hidden="true">
						<span>{{ parameter.min }}</span>
						<span>{{ parameter.max }}</span>
					</div>
				</template>
				<template v-else-if="parameter.type === 'boolean'">
					<label class="flex items-center gap-2 text-sm">
						<input
							:id="`${id}-${index}`"
							:checked="Boolean(thresholdValue(parameter))"
							class="accent-[var(--color-brand)]"
							type="checkbox"
							role="switch"
							@change="setThreshold(parameter, ($event.target as HTMLInputElement).checked)"
						/>
						Rule value
					</label>
					<div class="grid grid-cols-2 gap-2 text-xs tabular-nums text-secondary">
						<div v-for="(count, bin) in parameter.bins" :key="bin" class="flex flex-col gap-1">
							<div class="relative flex h-8 items-end border-b border-solid border-surface-5">
								<div
									class="w-full rounded-t-sm bg-surface-5"
									:style="{ height: `${(count / Math.max(1, ...parameter.bins)) * 100}%` }"
								/>
								<div
									v-if="Boolean(bin) === thresholdValue(parameter)"
									class="absolute inset-y-0 left-1/2 w-0.5 bg-brand"
								/>
							</div>
							<span>{{ bin === 0 ? 'False' : 'True' }} ({{ count }})</span>
						</div>
					</div>
				</template>
				<p v-else :id="`${id}-${index}`" class="m-0 break-words text-sm text-secondary">
					Not tunable here
					<span v-for="[value, count] in parameter.values" :key="value">
						· {{ value }} ({{ count }})</span
					>
				</p>
			</div>
		</div>
		<p v-if="untunableRules.length" class="m-0 text-sm text-secondary">
			{{ untunableRules.join(', ') }} — not tunable
		</p>
		<p v-if="prepare.error.value" role="alert" class="m-0 text-sm text-red">
			Could not prepare changes. {{ prepare.error.value.message }}
		</p>
	</section>
	<NewModal ref="modal" header="Review rule value changes" :disable-close="save.isPending.value">
		<div v-if="prepare.data.value" class="flex w-[36rem] max-w-full flex-col gap-3">
			<p class="m-0 text-sm text-secondary">
				Save these values to the staging rules. To enforce them in live review, turn tuning off in
				FlagBuilder, then start and deploy a new run.
			</p>
			<div v-if="diff.length" class="flex max-h-[50vh] flex-col gap-3 overflow-auto">
				<section v-for="change in diff" :key="change.id" class="min-w-0">
					<h3 class="m-0 mb-1 text-sm font-medium">{{ change.name }}</h3>
					<pre
						class="m-0 overflow-auto rounded-lg bg-surface-2 p-3 font-mono text-xs"
					><template v-for="line in change.lines" :key="line.number"><span class="block text-secondary">@@ {{ line.number }} @@</span><span class="block text-red">- {{ line.before }}</span><span class="block text-green">+ {{ line.after }}</span></template></pre>
				</section>
			</div>
			<p v-else class="m-0 text-sm text-secondary">The saved rules already use these values.</p>
			<p v-if="save.error.value" role="alert" class="m-0 text-sm text-red">
				Could not save thresholds. {{ save.error.value.message }}
			</p>
			<div class="flex justify-end gap-2">
				<Button :disabled="save.isPending.value" @click="modal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="!diff.length"
					:loading="save.isPending.value"
					@click="save.mutate(prepare.data.value)"
				>
					Save thresholds
				</Button>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import type { FlagComparison } from '@modrinth/api-client'
import { Button, injectModrinthClient, injectNotificationManager, NewModal } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'

import {
	projectFlagProjectContextQueryKey,
	projectFlagRuleQueryOptions,
} from '~/composables/queries/project-flag'

import type { RuleThresholds, TuningOutcome } from './resolve-checks'
import { tuningOutcomeLabels } from './run-preview'
import { updateThresholdSource } from './threshold-source'
import type { Parameter } from './tuning-parameters'

defineProps<{
	parameters: Parameter[]
	untunableRules: string[]
	counts: Record<TuningOutcome, number>
	finished: boolean
}>()
const thresholds = defineModel<RuleThresholds>({ required: true })
const id = useId()
const dirty = computed(() => Object.keys(thresholds.value).length > 0)
const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()
type RuleChange = { id: string; name: string; before: string; after: string }
const prepare = useMutation({
	mutationFn: async (values: RuleThresholds) => {
		const changes = await Promise.all(
			Object.entries(values).map(async ([id, thresholds]): Promise<RuleChange> => {
				const rule = await api.get(id)
				const before = rule.params.expression
				try {
					return {
						id,
						name: rule.name,
						before,
						after: updateThresholdSource(before, thresholds ?? {}),
					}
				} catch (error) {
					throw new Error(
						`${rule.name} — ${error instanceof Error ? error.message : String(error)}`,
					)
				}
			}),
		)
		return changes.filter(({ before, after }) => before !== after)
	},
})
const save = useMutation({
	mutationFn: async (changes: RuleChange[]) => {
		const pending = await Promise.all(
			changes.map(async (change) => {
				const current = await api.get(change.id)
				if (current.params.expression === change.after) return null
				if (current.params.expression !== change.before) {
					throw new Error(`${current.name} changed while you were reviewing. Open the diff again.`)
				}
				return { current, change }
			}),
		)

		for (const update of pending) {
			if (!update) continue
			const { current, change } = update
			try {
				const saved = await api.update(current.id, {
					name: current.name,
					params: { ...current.params, expression: change.after },
				})
				queryClient.setQueryData(projectFlagRuleQueryOptions(client, saved.id).queryKey, saved)
			} catch (error) {
				throw new Error(
					`${current.name} — ${error instanceof Error ? error.message : String(error)}`,
				)
			}
		}
	},
	onSuccess: () => {
		modal.value?.hide()
		addNotification({ type: 'success', title: 'Rule thresholds saved to staging' })
	},
	onSettled: async () => {
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: ['moderation', 'project-flag', 'rules'] }),
			queryClient.invalidateQueries({ queryKey: projectFlagProjectContextQueryKey }),
		])
	},
})
const diff = computed(() =>
	(prepare.data.value ?? []).map(({ id, name, before, after }) => {
		const newLines = after.split('\n')
		return {
			id,
			name,
			lines: before
				.split('\n')
				.flatMap((line, index) =>
					line === newLines[index]
						? []
						: [{ number: index + 1, before: line, after: newLines[index] }],
				),
		}
	}),
)

function thresholdValue(parameter: Parameter) {
	const values = thresholds.value[parameter.ruleId]
	return values && Object.hasOwn(values, parameter.name)
		? values[parameter.name]
		: parameter.initial
}

function setThreshold(parameter: Parameter, value: FlagComparison['rule_value']) {
	const values = { ...thresholds.value[parameter.ruleId], [parameter.name]: value }
	if (value === parameter.initial) delete values[parameter.name]
	const next = { ...thresholds.value, [parameter.ruleId]: values }
	if (!Object.keys(values).length) delete next[parameter.ruleId]
	thresholds.value = next
}

function setNumericThreshold(
	parameter: Extract<Parameter, { type: 'number' }>,
	input: HTMLInputElement,
) {
	if (Number.isFinite(input.valueAsNumber)) setThreshold(parameter, input.valueAsNumber)
}

function thresholdPosition(parameter: Extract<Parameter, { type: 'number' }>) {
	if (parameter.min === parameter.max) return 50
	const value = Math.min(parameter.max, Math.max(parameter.min, Number(thresholdValue(parameter))))
	return ((value - parameter.min) / (parameter.max - parameter.min)) * 100
}

function reviewChanges(event: MouseEvent) {
	save.reset()
	prepare.mutate(thresholds.value, { onSuccess: () => modal.value?.show(event) })
}
</script>
