<template>
	<section class="universal-card !mb-4 flex min-w-0 flex-col gap-4" aria-label="Rule tuning">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="min-w-0">
				<h2 class="m-0 text-lg font-semibold text-contrast">Tuning</h2>
				<p class="m-0 text-sm text-secondary">
					Adjust thresholds to preview how this run would turn out. Changes stay in this browser.
				</p>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button :disabled="!jsonKeys.size" @click="copyThresholds">
					<CopyIcon aria-hidden="true" /> Copy thresholds
				</Button>
				<Button :disabled="!jsonKeys.size" @click="openImport">
					<UploadIcon aria-hidden="true" /> Import thresholds
				</Button>
			</div>
		</div>

		<div
			class="sticky top-2 z-10 flex flex-wrap items-center gap-x-6 gap-y-3 rounded-xl border border-solid border-surface-5 bg-surface-2 px-4 py-3 shadow-lg"
		>
			<ul class="m-0 flex flex-1 flex-wrap items-center gap-2 p-0" aria-label="Preview outcomes">
				<li class="list-none">
					<ScanErrorBadge :count="scanErrors" :scanned="scanned" />
				</li>
				<li v-for="stat in stats" :key="stat.outcome" class="list-none">
					<TagItem v-tooltip="stat.tooltip" :style="`--_color: ${stat.color}`">
						<component :is="stat.icon" aria-hidden="true" />
						<span aria-hidden="true">{{ stat.label }}</span>
						<span class="sr-only">{{ stat.tooltip }}</span>
					</TagItem>
				</li>
			</ul>
			<div class="flex items-center gap-3">
				<span class="text-sm text-secondary">
					{{
						tuning.changedCount.value
							? `${tuning.changedCount.value} ${tuning.changedCount.value === 1 ? 'threshold' : 'thresholds'} changed`
							: 'No changes'
					}}
				</span>
				<Button :disabled="!tuning.changedCount.value" @click="tuning.resetThresholds()">
					<RotateCounterClockwiseIcon aria-hidden="true" /> Reset all
				</Button>
			</div>
		</div>

		<div class="flex flex-wrap items-center gap-3">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				placeholder="Search rules, flags, or thresholds…"
				aria-label="Search tuning rules"
				wrapper-class="w-full max-w-sm"
				clearable
			/>
			<DropdownFilterBar
				v-model="selectedFilters"
				:categories="filterCategories"
				:show-label="false"
				add-label="Filters"
			/>
			<Checkbox v-model="changedOnly" label="Changed only" />
		</div>

		<p v-if="!tunableRules.length" class="m-0 text-sm text-secondary">
			The candidates in this run have no tunable thresholds.
		</p>
		<p v-else-if="!visibleRules.length" class="m-0 text-sm text-secondary">
			No rules match your search or filters.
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
					class="flex cursor-pointer list-none flex-wrap items-center justify-between gap-2 px-3 py-2.5 [&::-webkit-details-marker]:hidden"
				>
					<span class="flex min-w-0 items-center gap-2">
						<ChevronRightIcon
							class="size-4 shrink-0 text-secondary transition-transform group-open:rotate-90"
							aria-hidden="true"
						/>
						<span class="font-medium text-contrast">{{ rule.name }}</span>
						<span
							v-if="ruleChanged(rule.id)"
							class="rounded-full bg-highlight-blue px-2 text-sm font-medium text-blue"
						>
							Edited
						</span>
					</span>
					<span class="flex shrink-0 items-center gap-2">
						<span
							v-for="outcome in rule.outcomes"
							:key="outcome"
							class="inline-flex items-center gap-1 rounded-full px-2 text-sm font-medium"
							:class="outcomeStyles[outcome].badge"
						>
							<component :is="outcomeStyles[outcome].icon" class="size-3.5" aria-hidden="true" />
							{{ tuningOutcomeLabels[outcome] }}
							<template v-if="rule.outcomes.length === 1">
								<span aria-hidden="true">·</span>
								<span
									class="tabular-nums"
									:title="
										ruleCounts(rule).tuned === ruleCounts(rule).original
											? undefined
											: `Was ${ruleCounts(rule).original.toLocaleString('en-US')}`
									"
								>
									{{ ruleCounts(rule).tuned.toLocaleString('en-US') }}
								</span>
							</template>
						</span>
						<FlagCountChange v-if="rule.outcomes.length !== 1" :counts="ruleCounts(rule)" />
					</span>
				</summary>
				<div
					v-if="expanded.has(rule.id)"
					class="flex flex-col gap-5 border-0 border-t border-solid border-surface-5 p-3"
				>
					<section v-for="flag in visibleFlags(rule)" :key="flag.key" class="flex flex-col gap-2">
						<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
							<h3 class="m-0 flex min-w-0 flex-wrap items-baseline gap-2 text-sm font-medium">
								<span class="text-contrast">{{ flag.name }}</span>
								<code class="font-normal text-secondary">{{ flag.key }}</code>
							</h3>
							<FlagCountChange
								v-if="rule.flags.length > 1"
								:counts="flagCounts(rule.id, flag.key)"
							/>
						</div>
						<ParameterControl
							v-for="parameter in flagParameters(rule, flag)"
							:key="parameter.name"
							:parameter="parameter"
							:value="tuning.thresholdValue(parameter)"
							@preview="tuning.setDraftThreshold(parameter, $event)"
							@commit="tuning.setThreshold(parameter, $event)"
						/>
						<p v-if="!flag.parameters.length" class="m-0 text-sm text-secondary">
							No thresholds. This flag is raised whenever the rule emits it.
						</p>
					</section>
					<Button
						v-if="ruleChanged(rule.id)"
						class="self-start"
						@click="tuning.resetThresholds(rule.id)"
					>
						<RotateCounterClockwiseIcon aria-hidden="true" /> Reset this rule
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
					Paste a JSON object of threshold names and values. Import updates the listed thresholds in
					this run’s preview. Shared names use keys in the form <code>/rule-id/name</code>.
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
				<p
					v-if="importError"
					:id="importErrorId"
					role="alert"
					class="m-0 break-words text-sm text-red"
				>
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
import {
	ChevronRightIcon,
	CopyIcon,
	RotateCounterClockwiseIcon,
	SearchIcon,
	UploadIcon,
} from '@modrinth/assets'
import {
	Button,
	Checkbox,
	DropdownFilterBar,
	type DropdownFilterBarCategory,
	injectNotificationManager,
	Input,
	NewModal,
	TagItem,
	Textarea,
} from '@modrinth/ui'
import ScanErrorBadge from '../scan-error-badge.vue'
import FlagCountChange from './flag-count-change.vue'
import ParameterControl from './parameter-control.vue'
import { outcomeStyles } from './outcome-styles'
import { tuningOutcomes } from './resolve-checks'
import { tuningOutcomeLabels } from './run-preview'
import { parseThresholdJson, thresholdJsonKeys } from './threshold-json'
import type { Parameter, TuningFlag, TuningRule } from './tuning-parameters'
import { flagCountKey, type FlagCounts, type RunTuning } from './use-run-tuning'

const props = defineProps<{ tuning: RunTuning; scanErrors: number; scanned: number }>()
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
			Array.from(jsonKeys.value, ([key, parameter]) => [
				key,
				props.tuning.thresholdValue(parameter),
			]),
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
const selectedFilters = ref<Record<string, string[]>>({})
const selectedRules = computed(() => new Set(selectedFilters.value.rule ?? []))
const selectedFlagKeys = computed(() => new Set(selectedFilters.value.flagKey ?? []))

function countLabel(name: string, count: number) {
	return `${name} (${count.toLocaleString('en-US')})`
}

const filterCategories = computed(() =>
	(
		[
			{
				key: 'rule',
				label: 'Rules',
				options: tunableRules.value.map((rule) => ({
					value: rule.id,
					label: countLabel(rule.name, ruleCounts(rule).tuned),
				})),
				searchable: true,
				searchPlaceholder: 'Search rules…',
				submenuClass: 'w-[500px]',
			},
			{
				key: 'flagKey',
				label: 'Flag keys',
				options: [...flagKeyCounts.value]
					.sort(([a], [b]) => a.localeCompare(b, 'en'))
					.map(([value, count]) => ({ value, label: countLabel(value, count) })),
				searchable: true,
				searchPlaceholder: 'Search flag keys…',
				submenuClass: 'w-[500px]',
			},
		] satisfies DropdownFilterBarCategory[]
	).filter((category) => category.options.length > 0),
)

const flagKeyCounts = computed(() => {
	const counts = new Map<string, number>()
	for (const rule of tunableRules.value) {
		for (const flag of rule.flags) {
			counts.set(flag.key, (counts.get(flag.key) ?? 0) + flagCounts(rule.id, flag.key).tuned)
		}
	}
	return counts
})

function visibleFlags(rule: TuningRule) {
	const keys = selectedFlagKeys.value
	return keys.size ? rule.flags.filter((flag) => keys.has(flag.key)) : rule.flags
}

const visibleRules = computed(() => {
	const term = search.value.trim().toLowerCase()
	return tunableRules.value.filter(
		(rule) =>
			(!changedOnly.value || ruleChanged(rule.id)) &&
			(!selectedRules.value.size || selectedRules.value.has(rule.id)) &&
			visibleFlags(rule).length > 0 &&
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

const percentFormatter = new Intl.NumberFormat('en-US', { style: 'percent' })

const stats = computed(() => {
	const { original, tuned: counts } = props.tuning.outcomeCounts.value
	const total = Object.values(counts).reduce((sum, count) => sum + count, 0)
	return tuningOutcomes.flatMap((outcome) => {
		const count = counts[outcome]
		const formatted = count.toLocaleString('en-US')
		const percentage = percentFormatter.format(total === 0 ? 0 : count / total)
		const delta = count - original[outcome]
		const change = delta
			? `, ${delta > 0 ? '+' : '−'}${Math.abs(delta).toLocaleString('en-US')} compared to the run`
			: ''
		if (!count && !original[outcome] && outcome !== 'approved') return []
		return [
			{
				outcome,
				label: `${formatted} ${tuningOutcomeLabels[outcome].toLowerCase()} (${percentage})`,
				tooltip: `${formatted} ${count === 1 ? 'project' : 'projects'} ${outcomeStyles[outcome].noun} (${percentage})${change}`,
				...outcomeStyles[outcome],
			},
		]
	})
})
</script>
