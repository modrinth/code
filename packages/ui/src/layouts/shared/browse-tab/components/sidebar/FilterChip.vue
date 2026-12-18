<script setup lang="ts">
import { BanIcon, CheckIcon } from '@modrinth/assets'
import type { Component } from 'vue'
import { computed } from 'vue'

import { CHIP_CLASS } from '#ui/components/base/chip'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

const props = defineProps<{
	label: string
	state: 'off' | 'included' | 'excluded'
	excludable?: boolean
	icon?: Component
	iconColor?: string
	iconClass?: string
}>()

const emit = defineEmits<{
	toggle: []
	exclude: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	exclude: {
		id: 'browse.filters.exclude',
		defaultMessage: 'Exclude {option}',
	},
})

const included = computed(() => props.state === 'included')
const excluded = computed(() => props.state === 'excluded')

const leadingIcon = computed(() => {
	if (included.value) return CheckIcon
	if (excluded.value) return BanIcon
	return props.icon
})

const toneClass = computed(() => {
	if (included.value) return 'border-brand bg-brand-highlight text-brand'
	if (excluded.value) return 'border-brand-red bg-highlight-red text-brand-red'
	return 'border-surface-5 bg-transparent text-primary hover:bg-surface-4 hover:text-contrast'
})

const splitToneClass = computed(() => {
	if (included.value) return 'border-brand bg-brand-highlight text-brand'
	if (excluded.value) return 'border-brand-red bg-highlight-red text-brand-red'
	return 'border-surface-5 bg-transparent text-primary'
})

const splitHoverClass = computed(() => {
	if (included.value) return 'hover:bg-brand-highlight'
	if (excluded.value) return 'hover:bg-highlight-red'
	return 'hover:bg-surface-4 hover:text-contrast'
})

const excludeButtonClass = computed(() => {
	if (included.value) return 'text-inherit hover:bg-brand-highlight'
	if (excluded.value) return 'text-inherit hover:bg-highlight-red'
	return 'text-secondary hover:bg-surface-4 hover:text-brand-red'
})

const excludeLabel = computed(() => formatMessage(messages.exclude, { option: props.label }))
</script>

<template>
	<span
		v-if="excludable"
		class="inline-flex h-7 max-w-full items-stretch overflow-hidden rounded-lg border text-sm font-semibold transition-colors duration-150"
		:class="splitToneClass"
	>
		<button
			type="button"
			class="flex min-w-0 cursor-pointer items-center gap-1.5 border-none bg-transparent px-2 text-inherit transition-[background-color] duration-150"
			:class="splitHoverClass"
			:aria-pressed="included"
			@click="emit('toggle')"
		>
			<component
				:is="icon"
				v-if="icon"
				class="size-4 shrink-0"
				:class="[!iconColor && 'text-secondary', iconClass]"
				:style="iconColor ? { color: iconColor } : undefined"
				aria-hidden="true"
			/>
			<span class="truncate" :class="excluded && 'line-through'">{{ label }}</span>
		</button>
		<button
			type="button"
			class="grid w-7 shrink-0 cursor-pointer place-items-center border-0 border-l border-inherit bg-transparent p-0 transition-[background-color,color] duration-150"
			:class="excludeButtonClass"
			:aria-label="excludeLabel"
			:aria-pressed="excluded"
			@click="emit('exclude')"
		>
			<BanIcon class="size-4" aria-hidden="true" />
		</button>
	</span>
	<button
		v-else
		type="button"
		:class="[CHIP_CLASS, 'cursor-pointer transition-colors duration-150', toneClass]"
		:aria-pressed="included"
		@click="emit('toggle')"
	>
		<component
			:is="leadingIcon"
			v-if="leadingIcon"
			class="size-4 shrink-0"
			:class="[
				!included && !excluded && !iconColor && 'text-secondary',
				leadingIcon === icon && iconClass,
			]"
			:style="!included && !excluded && iconColor ? { color: iconColor } : undefined"
			v-bind="included ? { 'stroke-width': 3 } : {}"
			aria-hidden="true"
		/>
		<span class="truncate" :class="excluded && 'line-through'">{{ label }}</span>
	</button>
</template>
