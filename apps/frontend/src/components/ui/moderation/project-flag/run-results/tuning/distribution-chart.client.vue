<template>
	<div class="flex min-w-0 flex-col gap-1">
		<div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-secondary">
			<span>Projects per value range</span>
			<span v-if="op" class="inline-flex items-center gap-1.5">
				<span aria-hidden="true" class="size-2.5 rounded-sm bg-purple" />
				Would be flagged
			</span>
			<span v-if="threshold !== parameter.initial" class="inline-flex items-center gap-1.5">
				<span aria-hidden="true" class="w-4 border-0 border-t-2 border-dashed border-secondary" />
				Run value {{ formatThreshold(parameter.initial) }}
			</span>
			<span class="ml-auto tabular-nums">Tallest bar {{ peak.toLocaleString('en-US') }}</span>
		</div>
		<div class="relative mx-2 h-28 min-w-0">
			<canvas
				ref="canvas"
				role="img"
				:aria-label="`Distribution of ${parameter.name}, from ${formatThreshold(parameter.min)} to ${formatThreshold(parameter.max)}`"
			/>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { FlagComparison } from '@modrinth/api-client'
import {
	BarController,
	BarElement,
	CategoryScale,
	Chart,
	type ChartOptions,
	LinearScale,
	type Plugin,
	Tooltip,
} from 'chart.js'

import { countMatching, formatThreshold, type NumericParameter } from '../../tuning-parameters'

const props = defineProps<{
	parameter: NumericParameter
	threshold: number
	op?: FlagComparison['op']
}>()

const canvas = useTemplateRef<HTMLCanvasElement>('canvas')
const theme = useTheme()
const percentage = new Intl.NumberFormat('en-US', { style: 'percent', maximumFractionDigits: 1 })

const bars = computed(() =>
	props.parameter.bins.map(({ start, end }) => ({
		count: end - start,
		matching: props.op
			? countMatching(props.parameter.observed, props.op, props.threshold, start, end)
			: 0,
	})),
)

const peak = computed(() => Math.max(0, ...bars.value.map(({ count }) => count)))

let chart: Chart<'bar'> | undefined
let colors: ReturnType<typeof readColors>
let frame: number | undefined

function readColors(element: HTMLCanvasElement) {
	const style = element.ownerDocument.defaultView!.getComputedStyle(element)
	return {
		bar: style.getPropertyValue('--surface-5').trim(),
		flagged: style.getPropertyValue('--color-purple').trim(),
		text: style.getPropertyValue('--color-secondary').trim(),
		contrast: style.getPropertyValue('--color-contrast').trim(),
		grid: style.getPropertyValue('--color-divider').trim(),
		tooltip: style.getPropertyValue('--color-tooltip-bg').trim(),
	}
}

const thresholdMarkers: Plugin<'bar'> = {
	id: 'tuning-threshold-markers',
	afterDatasetsDraw({ ctx, chartArea }) {
		const { initial, min, max } = props.parameter
		const { left, right, top, bottom, width } = chartArea
		const divisor = Number.isFinite(max - min) ? 1 : 2
		const range = max / divisor - min / divisor
		function draw(value: number, color: string, dash: number[]) {
			if (value < min || value > max) return
			const position = range === 0 ? 0.5 : (value / divisor - min / divisor) / range
			const x = Math.min(right - 0.5, Math.max(left + 0.5, left + width * position))
			ctx.strokeStyle = color
			ctx.setLineDash(dash)
			ctx.beginPath()
			ctx.moveTo(x, top)
			ctx.lineTo(x, bottom)
			ctx.stroke()
		}

		ctx.save()
		ctx.lineWidth = 1.5
		if (initial !== props.threshold) draw(initial, colors.text, [4, 3])
		draw(props.threshold, colors.contrast, [])
		ctx.restore()
	},
}

function options(): ChartOptions<'bar'> {
	return {
		animation: false,
		maintainAspectRatio: false,
		interaction: { mode: 'index', intersect: false, axis: 'x' },
		scales: {
			x: { display: false, stacked: true, offset: true },
			y: { display: false, stacked: true, beginAtZero: true },
		},
		plugins: {
			legend: { display: false },
			tooltip: {
				backgroundColor: colors.tooltip,
				borderColor: colors.grid,
				borderWidth: 1,
				titleColor: colors.contrast,
				bodyColor: colors.contrast,
				displayColors: false,
				filter: ({ datasetIndex }) => datasetIndex === 0,
				callbacks: {
					title(items) {
						const index = items[0]?.dataIndex
						if (index === undefined) return ''
						const bin = props.parameter.bins[index]
						const min = formatThreshold(bin.min)
						const max = formatThreshold(bin.max)
						if (bin.min === bin.max) return min
						return index === bars.value.length - 1 ? `${min} to ${max}` : `${min} to < ${max}`
					},
					label({ dataIndex }) {
						const { count, matching } = bars.value[dataIndex]
						const share = percentage.format(count / props.parameter.observed.length)
						const label = `${count.toLocaleString('en-US')} projects (${share} of all)`
						if (!props.op) return label
						return [label, `${matching.toLocaleString('en-US')} would be flagged`]
					},
				},
			},
		},
	}
}

function updateBars() {
	if (!chart) return
	const [other, matches] = chart.data.datasets
	const next = bars.value
	if (
		other.data.length === next.length &&
		next.every(
			({ count, matching }, index) =>
				other.data[index] === count - matching && matches.data[index] === matching,
		)
	) {
		chart.draw()
		return
	}
	chart.data.labels = next.map((_, index) => String(index))
	other.data = next.map(({ count, matching }) => count - matching)
	matches.data = next.map(({ matching }) => matching)
	chart.update('none')
}

onMounted(() => {
	const element = canvas.value
	if (!element) return
	Chart.register(BarController, BarElement, CategoryScale, LinearScale, Tooltip)
	colors = readColors(element)
	chart = new Chart<'bar'>(element, {
		type: 'bar',
		data: {
			labels: [],
			datasets: [
				{ data: [], backgroundColor: colors.bar, borderRadius: 2, categoryPercentage: 1 },
				{ data: [], backgroundColor: colors.flagged, borderRadius: 2, categoryPercentage: 1 },
			],
		},
		options: options(),
		plugins: [thresholdMarkers],
	})
	updateBars()
})

watch(
	[bars, () => props.threshold],
	() => {
		if (frame !== undefined) return
		frame = requestAnimationFrame(() => {
			frame = undefined
			updateBars()
		})
	},
	{ flush: 'post' },
)
watch(
	() => theme.active,
	() => {
		if (!canvas.value || !chart) return
		colors = readColors(canvas.value)
		chart.data.datasets[0]!.backgroundColor = colors.bar
		chart.data.datasets[1]!.backgroundColor = colors.flagged
		chart.options = options()
		chart.update('none')
	},
	{ flush: 'post' },
)
onBeforeUnmount(() => {
	if (frame !== undefined) cancelAnimationFrame(frame)
	chart?.destroy()
})
</script>
