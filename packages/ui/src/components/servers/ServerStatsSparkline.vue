<template>
	<div class="relative">
		<canvas ref="canvas" />
	</div>
</template>

<script setup lang="ts">
import { useMutationObserver } from '@vueuse/core'
import {
	CategoryScale,
	Chart,
	Filler,
	LinearScale,
	LineController,
	LineElement,
	type Plugin,
	PointElement,
} from 'chart.js'
import { color } from 'chart.js/helpers'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

Chart.register(LineController, LineElement, PointElement, LinearScale, CategoryScale, Filler)

const LINE_WIDTH = 3
const CONTROL_POINT_RATIO = 0.35
const FILL_TOP_ALPHA = 0.0625
const FILL_BOTTOM_COLOR = 'rgba(255, 255, 255, 0.0025)'

const props = defineProps<{
	data: number[]
	max: number
	warning: boolean
}>()

const emit = defineEmits<{
	ready: []
}>()

const canvas = ref<HTMLCanvasElement>()
let chart: Chart<'line'> | null = null

const levelControlPoints: Plugin<'line'> = {
	id: 'levelControlPoints',
	afterDatasetsUpdate(instance) {
		for (const meta of instance.getSortedVisibleDatasetMetas()) {
			meta.dataset?.updateControlPoints(instance.chartArea, meta.indexAxis)
			const points = meta.data
			points.forEach((point, index) => {
				const previous = points[index - 1]
				const next = points[index + 1]
				Object.assign(point, {
					cp1x: previous ? point.x - (point.x - previous.x) * CONTROL_POINT_RATIO : point.x,
					cp1y: point.y,
					cp2x: next ? point.x + (next.x - point.x) * CONTROL_POINT_RATIO : point.x,
					cp2y: point.y,
				})
			})
		}
	},
}

function lineColor() {
	const view = canvas.value?.ownerDocument.defaultView
	if (!canvas.value || !view) return 'transparent'
	return view
		.getComputedStyle(canvas.value)
		.getPropertyValue(props.warning ? '--color-orange' : '--color-brand')
		.trim()
}

function createChart(element: HTMLCanvasElement) {
	return new Chart(element, {
		type: 'line',
		data: {
			labels: props.data.map((_, index) => index),
			datasets: [
				{
					data: [...props.data],
					borderColor: lineColor,
					borderWidth: LINE_WIDTH,
					tension: 1,
					pointRadius: 0,
					clip: false,
					fill: 'origin',
					backgroundColor: ({ chart: instance }) => {
						const yScale = instance.scales.y
						if (!yScale || !instance.chartArea) return 'transparent'
						const values = instance.data.datasets[0].data as number[]
						const top = yScale.getPixelForValue(Math.max(...values))
						const bottom = yScale.getPixelForValue(0)
						if (!Number.isFinite(top) || !Number.isFinite(bottom) || bottom <= top) {
							return 'transparent'
						}
						const gradient = instance.ctx.createLinearGradient(0, top, 0, bottom)
						gradient.addColorStop(0, color(lineColor()).alpha(FILL_TOP_ALPHA).rgbString())
						gradient.addColorStop(1, FILL_BOTTOM_COLOR)
						return gradient
					},
				},
			],
		},
		options: {
			responsive: true,
			maintainAspectRatio: false,
			animation: false,
			events: [],
			layout: {
				padding: { top: LINE_WIDTH / 2, bottom: LINE_WIDTH / 2, left: 0, right: 0 },
			},
			scales: {
				x: { display: false },
				y: { display: false, min: 0, max: props.max },
			},
			plugins: {
				legend: { display: false },
				tooltip: { enabled: false },
			},
		},
		plugins: [levelControlPoints],
	})
}

onMounted(() => {
	if (!canvas.value) return
	chart = createChart(canvas.value)
	const view = canvas.value.ownerDocument.defaultView
	if (view) view.requestAnimationFrame(() => emit('ready'))
	else emit('ready')
})

onBeforeUnmount(() => {
	chart?.destroy()
	chart = null
})

watch(
	() => props.data,
	(data) => {
		if (!chart) return
		chart.data.labels = data.map((_, index) => index)
		chart.data.datasets[0].data = [...data]
		chart.update()
	},
)

watch(
	() => [props.warning, props.max] as const,
	([, max]) => {
		if (!chart?.options.scales?.y) return
		chart.options.scales.y.max = max
		chart.update()
	},
)

useMutationObserver(
	computed(() => canvas.value?.ownerDocument.documentElement),
	() => chart?.update(),
	{ attributes: true, attributeFilter: ['class', 'data-theme'] },
)
</script>
