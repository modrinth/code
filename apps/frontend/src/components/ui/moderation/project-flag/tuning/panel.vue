<template>
	<section class="universal-card !mb-2 flex min-w-0 flex-col gap-4" aria-label="Rule tuning">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="min-w-0">
				<h2 class="m-0 text-lg font-semibold text-contrast">Tuning</h2>
				<p class="m-0 text-sm text-secondary">
					Adjust thresholds from each rule in the Rules tab to preview how this run would turn out.
					Changes stay in this browser.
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
	<div
		class="sticky top-2 z-20 !mb-4 flex flex-wrap items-center gap-x-6 gap-y-3 rounded-xl border border-solid border-surface-5 bg-surface-2 px-4 py-3 shadow-lg"
	>
		<ul class="m-0 flex flex-1 flex-wrap items-center gap-2 p-0" aria-label="Preview outcomes">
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
</template>

<script setup lang="ts">
import { CopyIcon, RotateCounterClockwiseIcon, UploadIcon } from '@modrinth/assets'
import { Button, injectNotificationManager, NewModal, TagItem, Textarea } from '@modrinth/ui'

import { outcomeStyles } from './outcome-styles'
import { tuningOutcomes } from './resolve-checks'
import { tuningOutcomeLabels } from './run-preview'
import { parseThresholdJson, thresholdJsonKeys } from './threshold-json'
import type { RunTuning } from './use-run-tuning'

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
