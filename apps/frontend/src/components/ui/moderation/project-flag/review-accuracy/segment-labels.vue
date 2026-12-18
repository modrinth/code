<template>
	<div
		ref="container"
		class="relative"
		:style="{ height: `${Math.max(1, laneCount) * LINE_HEIGHT}px` }"
	>
		<div
			v-for="(segment, index) in visible"
			:key="segment.key"
			ref="labels"
			class="absolute whitespace-nowrap"
			:style="{
				left: `${layout[index]?.left ?? 0}px`,
				top: `${(layout[index]?.lane ?? 0) * LINE_HEIGHT}px`,
				visibility: layout[index] ? 'visible' : 'hidden',
			}"
		>
			<slot :segment="segment" />
		</div>
	</div>
</template>

<script setup lang="ts" generic="T extends { key: string; start: number; share: number }">
import { useResizeObserver } from '@vueuse/core'

/** Labels for the segments of a bar, centred under each segment and moved onto another line when they would overlap. */
const props = defineProps<{
	/** Segments with their start and width as percentages of the bar. */
	segments: T[]
}>()

const LINE_HEIGHT = 18
const GAP = 8

const container = useTemplateRef<HTMLElement>('container')
const labels = useTemplateRef<HTMLElement[]>('labels')
const layout = ref<{ left: number; lane: number }[]>([])
const visible = computed(() => props.segments.filter((segment) => segment.share > 0))
const laneCount = computed(() => Math.max(0, ...layout.value.map(({ lane }) => lane + 1)))

function arrange() {
	const width = container.value?.clientWidth
	const elements = labels.value
	if (!width || !elements) return
	const laneEnds: number[] = []
	layout.value = visible.value.map((segment, index) => {
		const labelWidth = elements[index]?.offsetWidth ?? 0
		const centre = ((segment.start + segment.share / 2) / 100) * width
		const left = Math.min(Math.max(0, centre - labelWidth / 2), Math.max(0, width - labelWidth))
		let lane = laneEnds.findIndex((end) => end + GAP <= left)
		if (lane === -1) lane = laneEnds.length
		laneEnds[lane] = left + labelWidth
		return { left, lane }
	})
}

useResizeObserver(container, arrange)
watch(visible, () => nextTick(arrange), { deep: true })
onMounted(() => nextTick(arrange))
</script>
