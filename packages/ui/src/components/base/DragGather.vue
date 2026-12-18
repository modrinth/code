<script setup lang="ts" generic="T">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

import {
	DRAG_GATHER_DURATION,
	type DragGatherItem,
	type DragGatherPoint,
} from '../../composables/drag-gather'

const props = withDefaults(
	defineProps<{
		items: DragGatherItem<T>[]
		target: DragGatherPoint
		teleportTo?: HTMLElement | string
		duration?: number
		fadeLead?: number
		matchSourceSize?: boolean
	}>(),
	{
		teleportTo: 'body',
		duration: DRAG_GATHER_DURATION,
		fadeLead: 250,
		matchSourceSize: false,
	},
)

const emit = defineEmits<{
	complete: []
}>()

defineSlots<{
	default(props: { item: DragGatherItem<T> }): unknown
}>()

const overlay = ref<HTMLElement | null>(null)
const gathered = ref(false)
const finishing = ref(false)
let ownerWindow: Window | undefined
let animationFrame: number | undefined
let completionTimer: number | undefined

const containerStyles = computed(() =>
	props.items.map((_, index) => ({
		left: `${props.target.x}px`,
		top: `${props.target.y}px`,
		zIndex: `${index}`,
	})),
)

function itemTransform(item: DragGatherItem<T>) {
	const originX = item.rect.left - props.target.x
	const originY = item.rect.top - props.target.y
	if (props.matchSourceSize) {
		return gathered.value
			? `translate3d(${-item.rect.width / 2}px, ${-item.rect.height / 2}px, 0)`
			: `translate3d(${originX}px, ${originY}px, 0)`
	}
	return gathered.value
		? 'translate3d(0, 0, 0) translate(-50%, -50%)'
		: `translate3d(${originX}px, ${originY}px, 0) translate(0, 0)`
}

const itemStyles = computed(() =>
	props.items.map((item, index) => ({
		width: props.matchSourceSize ? `${item.rect.width}px` : undefined,
		height: props.matchSourceSize ? `${item.rect.height}px` : undefined,
		transform: itemTransform(item),
		transitionDuration: gathered.value ? `${props.duration}ms` : '0ms',
		transitionDelay: gathered.value ? `${Math.min(index, 8) * 10}ms` : '0ms',
	})),
)

onMounted(() => {
	const view = overlay.value?.ownerDocument.defaultView ?? window
	ownerWindow = view
	animationFrame = view.requestAnimationFrame(() => {
		animationFrame = view.requestAnimationFrame(() => {
			gathered.value = true
			completionTimer = view.setTimeout(
				() => {
					finishing.value = true
					emit('complete')
				},
				Math.max(props.duration - props.fadeLead, 0),
			)
		})
	})
})

onBeforeUnmount(() => {
	if (animationFrame !== undefined) ownerWindow?.cancelAnimationFrame(animationFrame)
	if (completionTimer !== undefined) ownerWindow?.clearTimeout(completionTimer)
})
</script>

<template>
	<Teleport :to="teleportTo">
		<div
			ref="overlay"
			class="pointer-events-none fixed inset-0 z-[9998] overflow-hidden transition-opacity duration-150 ease-out"
			:class="finishing ? 'opacity-0' : 'opacity-100'"
			aria-hidden="true"
		>
			<div
				v-for="(item, index) in items"
				:key="item.key"
				class="fixed"
				:style="containerStyles[index]"
			>
				<div
					class="origin-center transition-transform ease-[cubic-bezier(0.2,0.8,0.2,1)]"
					:style="itemStyles[index]"
				>
					<slot :item="item" />
				</div>
			</div>
		</div>
	</Teleport>
</template>
