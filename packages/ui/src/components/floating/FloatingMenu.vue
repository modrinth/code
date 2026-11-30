<script setup lang="ts">
import {
	arrow as floatingArrow,
	autoUpdate,
	flip as floatingFlip,
	offset,
	type Placement,
	shift,
	useFloating,
} from '@floating-ui/vue'
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, useTemplateRef } from 'vue'

import { registerFloatingMenu } from '../../providers/floating-menu'
import { dismissTooltip } from '../../providers/tooltip'

const SIDES = {
	top: { origin: 'center bottom', arrow: 'bottom', rotate: 45 },
	right: { origin: 'left center', arrow: 'left', rotate: 135 },
	bottom: { origin: 'center top', arrow: 'top', rotate: 225 },
	left: { origin: 'right center', arrow: 'right', rotate: 315 },
} as const

const props = withDefaults(
	defineProps<{
		trigger?: 'click' | 'hover'
		showDelay?: number
		placement?: Placement
		flip?: boolean
		distance?: number
		theme?: string
		disabled?: boolean
		bare?: boolean
		arrow?: boolean
		panelClass?: string
	}>(),
	{
		trigger: 'click',
		showDelay: 0,
		placement: 'bottom',
		flip: true,
		distance: 8,
		theme: 'dropdown',
		disabled: false,
		bare: false,
		arrow: true,
		panelClass: undefined,
	},
)

const emit = defineEmits<{
	open: []
	close: []
}>()

const hover = computed(() => props.trigger === 'hover')
const isOpen = ref(false)
const menuDocument = shallowRef<Document>()
const triggerEl = useTemplateRef<HTMLElement>('triggerEl')
const teleportTarget = computed(
	() =>
		menuDocument.value?.body ??
		triggerEl.value?.ownerDocument.body ??
		(typeof document !== 'undefined' ? document.body : 'body'),
)
const floating = useTemplateRef<HTMLElement>('floating')
const arrowEl = useTemplateRef<HTMLElement>('arrowEl')
const expandOrigin = ref<string>(SIDES.bottom.origin)
const { floatingStyles, middlewareData, placement, x, y, isPositioned } = useFloating(
	triggerEl,
	floating,
	{
		placement: () => props.placement,
		strategy: 'fixed',
		transform: false,
		whileElementsMounted(reference, floatingEl, update) {
			return autoUpdate(reference, floatingEl, () => {
				update()
				updateOrigin()
			})
		},
		open: isOpen,
		middleware: computed(() => [
			offset(() => props.distance),
			...(props.flip ? [floatingFlip()] : []),
			shift({ padding: 8 }),
			floatingArrow({ element: arrowEl, padding: 12 }),
		]),
	},
)

const side = computed(() => (placement.value.split('-')[0] ?? 'bottom') as keyof typeof SIDES)
const expandStyle = computed(() => {
	const horizontal = side.value === 'left' || side.value === 'right'
	return {
		transformOrigin: expandOrigin.value,
		'--floating-expand-origin': expandOrigin.value,
		...(horizontal ? { '--floating-expand-x': '0.3', '--floating-expand-y': '0.8' } : {}),
	}
})
const arrowStyles = computed(() => {
	const { arrow: edge, rotate } = SIDES[side.value]
	const { x, y } = middlewareData.value.arrow ?? {}
	return {
		left: x != null ? `${x}px` : undefined,
		top: y != null ? `${y}px` : undefined,
		[edge]: '-5px',
		transform: `rotate(${rotate}deg)`,
	}
})

let showTimer: ReturnType<typeof setTimeout> | undefined
let hideTimer: ReturnType<typeof setTimeout> | undefined
let unregister: (() => void) | undefined

function keywordOrigin(p: string) {
	const [s, align] = p.split('-')
	const base = SIDES[(s as keyof typeof SIDES) ?? 'bottom'].origin
	if ((s === 'top' || s === 'bottom') && (align === 'start' || align === 'end')) {
		return base.replace('center', align === 'end' ? 'right' : 'left')
	}
	return base
}

function updateOrigin() {
	const trigger = triggerEl.value
	if (!trigger || !isPositioned.value) {
		return
	}
	const rect = trigger.getBoundingClientRect()
	const horizontal = side.value === 'left' || side.value === 'right'
	const originX = horizontal
		? (side.value === 'right' ? rect.right : rect.left) - x.value
		: rect.left + rect.width / 2 - x.value
	expandOrigin.value = `${originX}px ${rect.top + rect.height / 2 - y.value}px`
}

function listen() {
	menuDocument.value?.addEventListener('click', onDocumentClick)
	menuDocument.value?.addEventListener('keydown', onKeydown)
	menuDocument.value?.defaultView?.addEventListener('beforeunload', close)
}

function unlisten() {
	menuDocument.value?.removeEventListener('click', onDocumentClick)
	menuDocument.value?.removeEventListener('keydown', onKeydown)
	menuDocument.value?.defaultView?.removeEventListener('beforeunload', close)
}

function show() {
	clearTimeout(showTimer)
	clearTimeout(hideTimer)
	if (props.disabled || isOpen.value) {
		return
	}
	menuDocument.value = triggerEl.value?.ownerDocument ?? document
	dismissTooltip()
	expandOrigin.value = keywordOrigin(props.placement)
	isOpen.value = true
	unregister?.()
	unregister = registerFloatingMenu(close)
	listen()
	emit('open')
	nextTick(updateOrigin)
}

function scheduleShow() {
	clearTimeout(hideTimer)
	clearTimeout(showTimer)
	if (props.showDelay <= 0 || isOpen.value) {
		show()
	} else {
		showTimer = setTimeout(show, props.showDelay)
	}
}

function close() {
	clearTimeout(showTimer)
	clearTimeout(hideTimer)
	if (!isOpen.value) {
		return
	}
	unlisten()
	unregister?.()
	unregister = undefined
	isOpen.value = false
	emit('close')
}

function hide() {
	clearTimeout(showTimer)
	if (hover.value) {
		clearTimeout(hideTimer)
		hideTimer = setTimeout(close, 80)
		return
	}
	close()
}

function toggle() {
	if (hover.value || props.disabled) {
		return
	}
	if (isOpen.value) {
		close()
	} else {
		show()
	}
}

function onTriggerClick(event: MouseEvent) {
	if (hover.value) {
		return
	}
	event.stopPropagation()
	toggle()
}

function onDocumentClick(event: MouseEvent) {
	if (
		!triggerEl.value?.contains(event.target as Node) &&
		!floating.value?.contains(event.target as Node)
	) {
		close()
	}
}

function onFocusOut(event: FocusEvent) {
	if (!hover.value) {
		return
	}
	const next = event.relatedTarget
	const inside =
		next instanceof Node && (triggerEl.value?.contains(next) || floating.value?.contains(next))
	if (inside) {
		return
	}
	const ownerDocument = triggerEl.value?.ownerDocument
	const focusDropped =
		!(next instanceof Node) ||
		next === ownerDocument?.body ||
		next === ownerDocument?.documentElement
	const pointerInside = Boolean(
		triggerEl.value?.matches(':hover') || floating.value?.matches(':hover'),
	)
	if (focusDropped && pointerInside) {
		return
	}
	hide()
}

function onKeydown(event: KeyboardEvent) {
	if (event.key === 'Escape') {
		close()
	}
}

onBeforeUnmount(() => {
	clearTimeout(showTimer)
	clearTimeout(hideTimer)
	unregister?.()
	unlisten()
})

defineExpose({ show, hide: close })
</script>
<template>
	<div
		ref="triggerEl"
		class="relative inline-flex"
		:class="`v-popper--theme-${theme}`"
		@click="onTriggerClick"
		@mouseenter="hover && scheduleShow()"
		@mouseleave="hover && hide()"
		@focusin="hover && show()"
		@focusout="onFocusOut"
	>
		<slot />
		<Teleport :to="teleportTarget">
			<Transition name="floating-expand">
				<div
					v-if="isOpen"
					ref="floating"
					class="isolate z-[100000] overflow-visible"
					:class="`v-popper--theme-${theme}`"
					:style="[floatingStyles, expandStyle]"
					:data-popper-placement="placement"
					@click.stop
					@mouseenter="hover && show()"
					@mouseleave="hover && hide()"
					@focusin="hover && show()"
					@focusout="onFocusOut"
				>
					<div
						:class="[
							'relative overflow-visible',
							bare ? undefined : 'v-popper__inner text-sm font-medium text-contrast',
							panelClass,
						]"
					>
						<div class="overflow-y-auto">
							<slot name="popper" :hide="close" />
						</div>
						<div
							v-if="arrow"
							ref="arrowEl"
							class="tooltip-arrow pointer-events-none absolute z-10 size-2 border-b border-r border-0 border-solid border-surface-5 bg-surface-3"
							:style="arrowStyles"
						/>
					</div>
				</div>
			</Transition>
		</Teleport>
	</div>
</template>
