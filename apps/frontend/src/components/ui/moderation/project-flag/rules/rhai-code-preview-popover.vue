<template>
	<slot :trigger-attrs="triggerAttrs" :close="close" />
	<Teleport v-if="active" :to="active.element.ownerDocument.body">
		<div
			:id="panelId"
			ref="panel"
			role="region"
			:aria-label="`Preview of ${active.source.name}`"
			class="card-shadow z-[100010] w-[min(620px,calc(100vw-1rem))] rounded-xl border border-solid border-surface-5 bg-surface-2"
			:style="[floatingStyles, { visibility: isPositioned ? undefined : 'hidden' }]"
			@mouseenter="onPanelEnter"
			@mouseleave="onPanelLeave"
		>
			<RhaiCodePreview
				:name="active.source.name"
				:script="active.source.script"
				:tokenize="tokenize"
				:empty-message="emptyMessage"
			/>
			<div
				ref="arrowElement"
				aria-hidden="true"
				class="absolute size-2 border-0 border-b border-r border-solid border-surface-5 bg-surface-2"
				:style="arrowStyles"
			/>
		</div>
	</Teleport>
</template>

<script setup lang="ts">
import { arrow, autoUpdate, flip, offset, shift, useFloating } from '@floating-ui/vue'
import { computed, onBeforeUnmount, shallowRef, useId, useTemplateRef } from 'vue'

import type { tokenizeRhai } from './ace-rhai'
import RhaiCodePreview from './rhai-code-preview.vue'

const props = withDefaults(
	defineProps<{
		tokenize?: typeof tokenizeRhai
		placement: 'right-start' | 'bottom-end'
		emptyMessage: string
		hoverDelay?: number
		hoverOnly?: boolean
	}>(),
	{ hoverDelay: 300 },
)

interface PreviewSource {
	id: number | string
	name: string
	script: string
}

interface Trigger {
	source: PreviewSource
	element: HTMLElement
}

const panelId = useId()
const panel = useTemplateRef<HTMLElement>('panel')
const arrowElement = useTemplateRef<HTMLElement>('arrowElement')
const active = shallowRef<Trigger>()
const anchor = computed(() => active.value?.element)
const { floatingStyles, isPositioned, middlewareData, placement } = useFloating(anchor, panel, {
	placement: () => props.placement,
	strategy: 'fixed',
	whileElementsMounted: autoUpdate,
	middleware: [offset(8), flip(), shift({ padding: 8 }), arrow({ element: arrowElement })],
})
const arrowEdges = {
	top: { edge: 'bottom', rotate: 45 },
	right: { edge: 'left', rotate: 135 },
	bottom: { edge: 'top', rotate: 225 },
	left: { edge: 'right', rotate: 315 },
} as const
const arrowStyles = computed(() => {
	const side = placement.value.split('-')[0] as keyof typeof arrowEdges
	const { edge, rotate } = arrowEdges[side]
	const { x, y } = middlewareData.value.arrow ?? {}
	return {
		left: x == null ? undefined : `${x}px`,
		top: y == null ? undefined : `${y}px`,
		[edge]: '-5px',
		transform: `rotate(${rotate}deg)`,
	}
})

let hovered: Trigger | undefined
let focused: Trigger | undefined
let panelHovered = false
let timer: ReturnType<typeof setTimeout> | undefined
const hideDelay = 400

function updatePreview() {
	clearTimeout(timer)
	if (panelHovered) return
	active.value = focused ?? hovered
}

function close() {
	hovered = undefined
	focused = undefined
	panelHovered = false
	updatePreview()
}

function onPanelEnter() {
	panelHovered = true
	updatePreview()
}

function onPanelLeave() {
	panelHovered = false
	timer = setTimeout(updatePreview, hideDelay)
}

function triggerAttrs(source: PreviewSource) {
	const expanded = active.value?.source.id === source.id
	return {
		'aria-expanded': expanded,
		'aria-controls': expanded ? panelId : undefined,
		onMouseenter(event: MouseEvent) {
			hovered = { source, element: event.currentTarget as HTMLElement }
			clearTimeout(timer)
			if (active.value) updatePreview()
			else timer = setTimeout(updatePreview, props.hoverDelay)
		},
		onMouseleave() {
			hovered = undefined
			clearTimeout(timer)
			timer = setTimeout(updatePreview, hideDelay)
		},
		onFocus(event: FocusEvent) {
			if (props.hoverOnly) return
			const element = event.currentTarget as HTMLElement
			if (!element.matches(':focus-visible')) return
			focused = { source, element }
			updatePreview()
		},
		onBlur() {
			if (props.hoverOnly) return
			focused = undefined
			updatePreview()
		},
		onKeydown(event: KeyboardEvent) {
			if (event.key !== 'Escape' || !active.value) return
			event.preventDefault()
			close()
		},
	}
}

onBeforeUnmount(close)
</script>
