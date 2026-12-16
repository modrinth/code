<template>
	<ScrollFade class="flex max-h-[130px] flex-wrap items-center gap-y-1 px-3" size="1.25rem">
		<div
			v-for="legendEntry in legendEntries"
			:key="legendEntry.id"
			class="inline-flex items-center"
		>
			<button
				v-tooltip="legendEntry.tooltip ?? legendEntry.projectName ?? ''"
				type="button"
				class="inline-flex items-center gap-1.5 px-2 py-0.5 text-sm !outline-0 transition-all focus-within:!outline-0 focus:!outline-0 focus-visible:!outline-0"
				:class="[
					legendEntry.hidden ? 'text-secondary opacity-70' : 'text-primary',
					isLegendEntryToggleDisabled(legendEntry) && !isShiftKeyPressed
						? 'cursor-default'
						: 'cursor-pointer hover:brightness-125',
				]"
				:aria-pressed="!legendEntry.hidden"
				@mouseenter="emit('entry-hover', legendEntry.id)"
				@mouseleave="emit('entry-hover-clear', legendEntry.id)"
				@focus="emit('entry-hover', legendEntry.id)"
				@blur="emit('entry-hover-clear', legendEntry.id)"
				@click="emit('entry-click', $event, legendEntry.id)"
			>
				<span
					:class="
						legendEntry.isPreviousPeriod
							? 'h-0 w-2 rounded-none border-0 border-t-2 border-dashed bg-transparent'
							: 'size-2 rounded-full'
					"
					:style="
						legendEntry.isPreviousPeriod
							? { borderColor: legendEntry.color }
							: { backgroundColor: legendEntry.color }
					"
				/>
				<span
					:class="{
						'line-through': legendEntry.hidden,
						capitalize: shouldCapitalizeDatasetLabels,
					}"
				>
					{{ legendEntry.name }}
				</span>
			</button>
			<FloatingMenu
				v-if="showUnmonetizedInfo && legendEntry.id === 'breakdown:unmonetized'"
				bare
				trigger="hover"
				placement="top"
			>
				<InfoIcon
					class="-ml-1 mt-px inline-flex size-4 items-center justify-center rounded-full border-0 bg-transparent p-0 text-secondary transition-all hover:text-contrast focus-visible:text-contrast"
					:aria-label="formatMessage(analyticsChartMessages.viewMonetizedAnalyticsDetails)"
				/>
				<template #popper>
					<div
						role="dialog"
						:aria-label="formatMessage(analyticsChartMessages.monetizedAnalyticsDetails)"
						class="font-base w-[292px] rounded-xl border border-solid border-surface-4 bg-surface-3 p-3 text-sm leading-snug shadow-2xl"
					>
						{{ formatMessage(analyticsChartMessages.monetizedAnalyticsDetailsDescription) }}
					</div>
				</template>
			</FloatingMenu>
		</div>
	</ScrollFade>
</template>

<script setup lang="ts">
import { InfoIcon } from '@modrinth/assets'
import { FloatingMenu, ScrollFade, useVIntl } from '@modrinth/ui'

import { analyticsChartMessages } from '../../analytics-messages'
import type { AnalyticsChartLegendEntry } from '../analytics-chart-types'

const props = defineProps<{
	legendEntries: AnalyticsChartLegendEntry[]
	shouldCapitalizeDatasetLabels: boolean
	showUnmonetizedInfo: boolean
}>()

const emit = defineEmits<{
	'entry-hover': [datasetId: string]
	'entry-hover-clear': [datasetId: string]
	'entry-click': [event: MouseEvent, datasetId: string]
}>()

const isShiftKeyPressed = ref(false)
const { formatMessage } = useVIntl()

function updateShiftKeyState(event: KeyboardEvent) {
	isShiftKeyPressed.value = event.shiftKey
}

function clearShiftKeyState() {
	isShiftKeyPressed.value = false
}

function isLegendEntryToggleDisabled(legendEntry: AnalyticsChartLegendEntry) {
	if (legendEntry.hidden) return false
	const visibleCount = props.legendEntries.filter((entry) => !entry.hidden).length
	return visibleCount <= 1
}

onMounted(() => {
	window.addEventListener('keydown', updateShiftKeyState)
	window.addEventListener('keyup', updateShiftKeyState)
	window.addEventListener('blur', clearShiftKeyState)
})

onBeforeUnmount(() => {
	window.removeEventListener('keydown', updateShiftKeyState)
	window.removeEventListener('keyup', updateShiftKeyState)
	window.removeEventListener('blur', clearShiftKeyState)
})
</script>
