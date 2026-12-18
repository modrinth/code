<script setup lang="ts">
import { CheckIcon } from '@modrinth/assets'
import { computed, ref } from 'vue'
import { RouterLink } from 'vue-router'

import type { ButtonMenuAction, ButtonMenuLink } from '../types'
import {
	buttonMenuItemClasses,
	buttonMenuTones,
	getButtonMenuItemAttrs,
	isLink,
} from './button-menu'

const trailingActionClasses =
	'button-menu-trailing peer relative flex size-10 shrink-0 cursor-pointer items-center justify-center border-0 bg-transparent p-0 opacity-0 ' +
	"pointer-events-none before:pointer-events-none before:absolute before:size-8 before:rounded-full before:content-[''] " +
	'focus-visible:outline-none ' +
	'group-hover/button-menu-item:pointer-events-auto group-hover/button-menu-item:opacity-100 ' +
	'focus-visible:pointer-events-auto focus-visible:opacity-100 ' +
	'[&>svg]:relative [&>svg]:z-[1] [&>svg]:size-5'

const props = defineProps<{
	option: ButtonMenuAction | ButtonMenuLink
	submenuItem?: boolean
}>()

const emit = defineEmits<{
	select: [option: ButtonMenuAction | ButtonMenuLink, event: MouseEvent]
	focus: [element: HTMLElement]
}>()

const wrapperElement = ref<HTMLElement | null>(null)
const trailingElement = ref<HTMLElement | null>(null)

const trailingActionStyle = computed(() => {
	const color = props.option.trailingAction?.color
	if (!color) return undefined
	return { '--button-menu-trailing-color': buttonMenuTones[color] }
})

const showInlineCheck = computed(
	() => typeof props.option.selected === 'boolean' && !props.option.trailingAction,
)

const itemAttrs = computed(() => ({
	...getButtonMenuItemAttrs(props.option),
	'data-button-menu-submenu-item': props.submenuItem || undefined,
	'aria-checked': typeof props.option.selected === 'boolean' ? props.option.selected : undefined,
	'aria-current': props.option.selected || undefined,
}))

function handleClick(event: MouseEvent) {
	if (props.option.disabled) {
		event.preventDefault()
		return
	}
	if (!isLink(props.option)) props.option.action(event)
	emit('select', props.option, event)
}

function handleKeydown(event: KeyboardEvent) {
	if (event.key === 'ArrowRight' && props.option.trailingAction) {
		event.preventDefault()
		event.stopPropagation()
		trailingElement.value?.focus()
		return
	}

	// links don't fire on space the way buttons do
	if (event.key !== ' ' || !isLink(props.option)) return
	event.preventDefault()
	if (props.option.disabled) return
	;(event.currentTarget as HTMLElement).click()
}

function focusRow() {
	wrapperElement.value?.querySelector<HTMLElement>('[role="menuitem"]')?.focus()
}

function handleTrailingKeydown(event: KeyboardEvent) {
	if (event.key === 'ArrowLeft') {
		event.preventDefault()
		event.stopPropagation()
		focusRow()
		return
	}

	if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) focusRow() // so the menu still moves from this row
}

function handleFocus(event: FocusEvent) {
	handleHover()
	emit('focus', event.currentTarget as HTMLElement)
}

function handleHover() {
	if (!props.option.disabled) props.option.onHover?.()
}
</script>

<template>
	<div
		ref="wrapperElement"
		class="group/button-menu-item relative flex items-center"
		@pointerenter="handleHover"
	>
		<RouterLink
			v-if="isLink(props.option) && props.option.to !== undefined && !props.option.disabled"
			v-tooltip="props.option.tooltip"
			v-bind="itemAttrs"
			:to="props.option.to"
			:class="[buttonMenuItemClasses, 'flex-1']"
			@click="handleClick"
			@keydown="handleKeydown"
			@focus="handleFocus"
		>
			<slot />
			<span
				v-if="showInlineCheck"
				class="ml-auto flex size-5 shrink-0 items-center justify-center pl-2 text-brand box-content"
			>
				<CheckIcon v-if="props.option.selected" aria-hidden="true" class="size-5" />
			</span>
		</RouterLink>

		<a
			v-else-if="isLink(props.option)"
			v-tooltip="props.option.tooltip"
			v-bind="itemAttrs"
			:href="props.option.disabled ? undefined : props.option.href"
			:target="props.option.target"
			:rel="
				props.option.rel ?? (props.option.target === '_blank' ? 'noopener noreferrer' : undefined)
			"
			:download="props.option.download"
			:aria-disabled="props.option.disabled || undefined"
			:class="[buttonMenuItemClasses, 'flex-1']"
			@click="handleClick"
			@keydown="handleKeydown"
			@focus="handleFocus"
		>
			<slot />
			<span
				v-if="showInlineCheck"
				class="ml-auto flex size-5 shrink-0 items-center justify-center pl-2 text-brand box-content"
			>
				<CheckIcon v-if="props.option.selected" aria-hidden="true" class="size-5" />
			</span>
		</a>

		<button
			v-else
			v-tooltip="props.option.tooltip"
			v-bind="itemAttrs"
			type="button"
			:aria-disabled="props.option.disabled || undefined"
			:class="[buttonMenuItemClasses, 'flex-1']"
			@click="handleClick"
			@keydown="handleKeydown"
			@focus="handleFocus"
		>
			<slot />
			<span
				v-if="showInlineCheck"
				class="ml-auto flex size-5 shrink-0 items-center justify-center pl-2 text-brand box-content"
			>
				<CheckIcon v-if="props.option.selected" aria-hidden="true" class="size-5" />
			</span>
		</button>

		<button
			v-if="props.option.trailingAction"
			ref="trailingElement"
			v-tooltip="props.option.trailingAction.label"
			type="button"
			:class="trailingActionClasses"
			:style="trailingActionStyle"
			tabindex="-1"
			@click="props.option.trailingAction.action($event)"
			@keydown="handleTrailingKeydown"
		>
			<component :is="props.option.trailingAction.icon" aria-hidden="true" />
		</button>
		<span
			v-if="props.option.trailingAction && props.option.selected"
			aria-hidden="true"
			class="pointer-events-none absolute right-0 flex size-10 items-center justify-center text-brand group-hover/button-menu-item:opacity-0 peer-focus-visible:opacity-0"
		>
			<CheckIcon class="size-5" />
		</span>
	</div>
</template>
