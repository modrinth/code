<template>
	<div class="w-full min-w-0 self-start">
		<section class="flex min-w-0 flex-col gap-4" aria-label="Project scan results">
			<template v-if="result">
				<p v-if="tuningOutcome" class="m-0 text-sm font-medium text-contrast">
					Proposed outcome · {{ tuningOutcomeLabels[tuningOutcome] }}
					<span
						v-if="originalOutcome && originalOutcome !== tuningOutcome"
						class="font-normal text-secondary"
					>
						(was {{ tuningOutcomeLabels[originalOutcome] }} with run thresholds)
					</span>
				</p>
				<section v-if="retainedFlags.length" class="flex flex-col gap-2">
					<h3 class="m-0 text-base font-medium text-primary">
						Resolved · Retained ({{ retainedFlags.length }})
					</h3>
					<p class="m-0 text-sm text-secondary">
						These violations preserve their original evidence and still affect the review outcome.
					</p>
					<FlagCard
						v-for="flag in retainedFlags"
						:key="flag.key"
						:flag="flag"
						class="rounded-xl bg-surface-3 p-3"
					/>
				</section>
				<section v-if="result.error !== null" class="flex min-w-0 flex-col gap-3">
					<h3 class="m-0 text-base font-medium text-primary">Scan error</h3>
					<p class="m-0 whitespace-pre-wrap break-words text-sm text-red">
						{{ scanError }}
					</p>
				</section>
				<section
					v-for="section in ruleSections"
					:key="section.label"
					class="flex min-w-0 flex-col gap-3"
				>
					<div
						class="sticky top-[var(--sticky-top,0px)] z-[4] -mx-4 -my-2 flex min-w-0 flex-wrap items-center justify-between gap-2 bg-surface-1 px-4 py-2"
					>
						<h3 class="m-0 text-base font-medium text-primary">
							{{ section.label }} ({{ section.rules.length }})
						</h3>
						<Input
							v-if="section.searchable"
							v-model="searches[section.label]"
							:icon="SearchIcon"
							type="search"
							:aria-label="`Search ${section.label.toLowerCase()}`"
							placeholder="Search rules…"
							wrapper-class="min-w-0 w-full max-w-sm"
							clearable
						/>
					</div>
					<p v-if="!section.rules.length" class="m-0 text-sm text-primary">No flagged rules</p>
					<p v-else-if="!section.visibleRules.length" class="m-0 text-sm text-secondary">
						No rules match your search.
					</p>
					<RuleCard
						v-for="[ruleId, rule] in section.visibleRules"
						:key="`${result.project.id}:${ruleId}`"
						:rule="rule"
						:no-findings="section.noFindings"
						:original-thresholds="originalThresholds.get(ruleId)"
						:edit-to="
							readOnly
								? undefined
								: {
										query: { ...$route.query, rule: ruleId, ruleProject: result.project.id },
										hash: $route.hash,
									}
						"
					/>
				</section>
			</template>
			<p v-else class="m-0 text-sm text-secondary">Select a project to see its rule results.</p>
		</section>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRunResult } from '@modrinth/api-client'
import { SearchIcon } from '@modrinth/assets'
import { Input } from '@modrinth/ui'
import { computed, ref, watch } from 'vue'

import { type TuningOutcome, wouldFlag } from '../tuning/resolve-checks'
import { tuningOutcomeLabels } from '../tuning/run-preview'
import { injectRunResults } from './context'
import FlagCard from './flag-card.vue'
import RuleCard from './rule-card.vue'

const props = defineProps<{
	readOnly?: boolean
	result?: ProjectFlagRunResult
	tuningOutcome?: TuningOutcome | null
	originalOutcome?: TuningOutcome | null
}>()
const { tuning } = injectRunResults()
/** Threshold values the run used, by rule and name. */
const originalThresholds = computed(
	() =>
		new Map(
			tuning.rules.value.map((rule) => [
				rule.id,
				Object.fromEntries(rule.parameters.map((parameter) => [parameter.name, parameter.initial])),
			]),
		),
)
const retainedFlags = computed(
	() =>
		props.result?.effective_flags.filter(
			(flag) => !flag.active && (props.tuningOutcome !== undefined || wouldFlag(flag)),
		) ?? [],
)
const scanError = computed(() =>
	props.result?.error?.replace(/^([A-Za-z0-9]+): /gm, (prefix, ruleId: string) => {
		const rule = props.result?.rules[ruleId]
		return rule ? `${rule.name ?? 'Deleted rule'} (${ruleId}): ` : prefix
	}),
)
const ruleEntries = computed(() => Object.entries(props.result?.rules ?? {}))
/** Search text for each rule section, by section label. */
const searches = ref<Record<string, string>>({})
watch(
	() => props.result?.project.id,
	() => (searches.value = {}),
)
type RuleEntry = (typeof ruleEntries.value)[number]
function matchesSearch([ruleId, rule]: RuleEntry, query: string) {
	return (
		ruleId.toLowerCase().includes(query) ||
		(rule.name ?? 'Deleted rule').toLowerCase().includes(query)
	)
}
const ruleSections = computed(() =>
	[
		{
			label: 'Flagged rules',
			noFindings: false,
			rules: ruleEntries.value.filter(
				([, rule]) => rule.error !== null || rule.flags.some(wouldFlag),
			),
		},
		{
			label: 'Candidate rules',
			noFindings: false,
			rules: ruleEntries.value.filter(
				([, rule]) =>
					rule.error === null &&
					rule.flags.length > 0 &&
					rule.flags.every((flag) => !wouldFlag(flag)),
			),
		},
		{
			label: 'Not flagged',
			noFindings: true,
			rules: ruleEntries.value.filter(([, rule]) => rule.error === null && rule.flags.length === 0),
		},
	]
		.filter((section) => section.label === 'Flagged rules' || section.rules.length > 0)
		.map((section) => {
			const searchable = section.rules.length > 4
			const query = searchable ? (searches.value[section.label] ?? '').trim().toLowerCase() : ''
			return {
				...section,
				searchable,
				visibleRules: query
					? section.rules.filter((entry) => matchesSearch(entry, query))
					: section.rules,
			}
		}),
)
</script>
