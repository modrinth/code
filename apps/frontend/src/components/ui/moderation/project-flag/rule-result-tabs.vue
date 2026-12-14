<template>
	<div class="flex min-h-0 min-w-0 flex-col">
		<Tabs
			v-model:value="activeView"
			:tabs="tabs"
			wrap
			color="gray"
			aria-label="Rule result views"
			class="!h-auto !w-full shrink-0 !rounded-none !border-x-0 !border-t-0 !border-b-surface-4 !px-2 !py-0 !shadow-none [&_[role=tab][aria-selected=true]]:!border-b-green [&_[role=tab]]:!rounded-none [&_[role=tab]]:!border-0 [&_[role=tab]]:!border-b-2 [&_[role=tab]]:!border-transparent [&_[role=tab]]:!bg-transparent [&_[role=tab]]:py-2"
		/>
		<div
			role="tabpanel"
			:aria-label="tabs.find((tab) => tab.value === activeView)?.label"
			:aria-busy="running"
			tabindex="0"
			class="min-h-0 min-w-0"
			:class="panelClass"
		>
			<p v-if="running" role="status" class="m-0 text-sm text-secondary">
				Running AI scans and testing rules… This can take up to a minute.
			</p>
			<pre
				v-else-if="activeView === 'error' && error != null"
				role="alert"
				class="m-0 whitespace-pre-wrap break-words font-mono text-sm text-red"
				v-text="error"
			/>
			<p v-else-if="!result" class="m-0 text-sm text-secondary">
				{{ error ? 'Test failed.' : 'Run all to see this project’s results.' }}
			</p>
			<div v-else-if="activeView === 'thresholds'" class="flex min-w-0 flex-col gap-4 text-sm">
				<section
					v-for="(group, index) in thresholdGroups"
					:key="index"
					class="flex min-w-0 flex-col gap-1"
				>
					<div
						class="flex min-w-0 flex-wrap items-start gap-1.5"
						:class="group.flagged ? 'text-purple' : 'text-secondary'"
					>
						<TagCategoryFlagIcon class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
						<code class="break-all font-mono">{{ group.key }}</code>
						<span class="text-xs">{{ group.flagged ? 'Would flag' : 'Wouldn’t flag' }}</span>
					</div>
					<table class="w-full border-collapse text-left">
						<thead class="text-xs text-secondary">
							<tr>
								<th scope="col" class="py-1 pr-3 font-medium">Name</th>
								<th scope="col" class="py-1 pr-3 text-right font-medium">Project value</th>
								<th scope="col" class="py-1 pr-3 text-center font-medium">
									<span class="sr-only">Comparison</span>
								</th>
								<th scope="col" class="py-1 pr-3 font-medium">Threshold</th>
								<th scope="col" class="py-1 font-medium">Met</th>
							</tr>
						</thead>
						<tbody>
							<tr
								v-for="comparison in group.comparisons"
								:key="comparison.name"
								class="border-0 border-t border-solid border-surface-4"
							>
								<td class="py-1 pr-3">
									<code class="break-all">{{ comparison.name }}</code>
								</td>
								<td class="py-1 pr-3 text-right tabular-nums text-contrast">
									{{ formatValue(comparison.project_value) }}
								</td>
								<td class="py-1 pr-3 text-center">
									{{ opLabels[comparison.op] ?? comparison.op }}
								</td>
								<td class="py-1 pr-3 tabular-nums">
									<span
										v-if="
											comparison.original !== undefined &&
											comparison.original !== comparison.rule_value
										"
										v-tooltip="'Value used by the run'"
										class="mr-1.5 text-secondary line-through"
									>
										{{ formatValue(comparison.original) }}
									</span>
									<span class="text-contrast">{{ formatValue(comparison.rule_value) }}</span>
								</td>
								<td class="py-1">
									<CheckIcon v-if="comparison.met" class="size-4 text-green" aria-label="Met" />
									<XIcon v-else class="size-4 text-secondary" aria-label="Not met" />
								</td>
							</tr>
						</tbody>
					</table>
				</section>
			</div>
			<pre
				v-else-if="activeView === 'raw' || (activeView === 'log' && result.log.length)"
				class="m-0 whitespace-pre-wrap break-words font-mono"
				:class="[activeView === 'raw' ? 'bg-surface-2 text-xs' : 'text-sm', codeClass]"
				v-text="activeView === 'raw' ? JSON.stringify(result, null, 2) : result.log.join('\n')"
			/>
			<p v-else-if="activeView === 'log'" class="m-0 text-sm text-secondary">No print output.</p>
			<p v-else-if="!result.flags.length" class="m-0 text-sm text-secondary">
				{{ result.error ? 'Test failed.' : 'No flags found.' }}
			</p>
			<ul v-else class="m-0 flex list-none flex-col gap-2 p-0">
				<li
					v-for="(flag, index) in result.flags"
					:key="index"
					class="flex min-w-0 flex-col gap-1 text-sm"
				>
					<div
						class="flex min-w-0 flex-wrap items-start gap-1.5"
						:class="!wouldFlag(flag) ? 'text-secondary' : 'text-purple'"
					>
						<TagCategoryFlagIcon class="mt-0.5 size-4 shrink-0" aria-hidden="true" />
						<code class="break-all font-mono">{{ flag.key }}</code>
						<span v-if="candidateResult(flag) !== undefined" class="text-xs">
							{{ wouldFlag(flag) ? 'Would flag' : 'Wouldn’t flag' }}
						</span>
					</div>
					<span v-if="flag.reason" class="min-w-0 whitespace-pre-wrap break-words">{{
						flag.reason
					}}</span>
					<ProjectFlagAppliedIssues v-if="flag.apply_issues?.length" :issues="flag.apply_issues" />
				</li>
			</ul>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { FlagComparison, ProjectFlagRuleResult } from '@modrinth/api-client'
import { CheckIcon, TagCategoryFlagIcon, XIcon } from '@modrinth/assets'
import { Tabs, type TabsValue } from '@modrinth/ui'
import { computed } from 'vue'

import ProjectFlagAppliedIssues from './ProjectFlagAppliedIssues.vue'
import { isEvaluationTimeout } from './test-projects'
import {
	candidateResult,
	conditionMatches,
	flagCondition,
	wouldFlag,
} from './tuning/resolve-checks'
import { comparisons } from './tuning/tuning-parameters'

const props = defineProps<{
	result?: ProjectFlagRuleResult
	error?: string | null
	running?: boolean
	panelClass?: string
	codeClass?: string
	/** Threshold values the run used, by name, to show which ones tuning changed. */
	originalThresholds?: Readonly<Record<string, FlagComparison['rule_value']>>
}>()
const activeView = defineModel<TabsValue>('value', { required: true })
const tuning = computed(() =>
	props.result?.flags.some((flag) => candidateResult(flag) !== undefined),
)
const opLabels: Partial<Record<FlagComparison['op'], string>> = {
	'>': '>',
	'>=': '≥',
	'<': '<',
	'<=': '≤',
	'==': '=',
	'!=': '≠',
}

function formatValue(value: FlagComparison['project_value'] | undefined) {
	if (value === null || value === undefined) return '—'
	if (typeof value === 'number') return value.toLocaleString('en-US', { maximumFractionDigits: 4 })
	return String(value)
}

/** Each flag's threshold comparisons, with the project's value and whether it meets them. */
const thresholdGroups = computed(() =>
	(props.result?.flags ?? []).flatMap((flag) => {
		const condition = flagCondition(flag)
		if (!condition) return []
		return [
			{
				key: flag.key,
				flagged: wouldFlag(flag),
				comparisons: [...comparisons(condition)].map((comparison) => ({
					...comparison,
					met: conditionMatches(comparison),
					original: props.originalThresholds?.[comparison.name],
				})),
			},
		]
	}),
)

const tabs = computed(() => [
	{
		value: 'issues',
		label: props.result
			? `${tuning.value ? 'Candidates' : 'Flags'} (${props.result.flags.length})`
			: 'Flags',
	},
	...(thresholdGroups.value.length ? [{ value: 'thresholds', label: 'Thresholds' }] : []),
	{ value: 'log', label: props.result ? `Log (${props.result.log.length})` : 'Log' },
	...(props.error != null
		? [{ value: 'error', label: isEvaluationTimeout(props.error) ? 'Timed out' : 'Error' }]
		: []),
	{ value: 'raw', label: 'Raw JSON' },
])
</script>
