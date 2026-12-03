<script setup lang="ts">
import { BanIcon, CheckIcon, LockIcon } from '@modrinth/assets'
import type { BrowseFilterOptionState } from '@modrinth/ui'
import { defineMessages, useVIntl } from '@modrinth/ui'
import type { Component } from 'vue'
import { computed } from 'vue'

const props = defineProps<{
	label: string
	state: BrowseFilterOptionState
	excludable?: boolean
	icon?: Component
	iconColor?: string
}>()

const emit = defineEmits<{
	toggle: []
	exclude: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	exclude: {
		id: 'app.browse.filters.exclude',
		defaultMessage: 'Exclude {option}',
	},
})

const stateClass = computed(() => {
	switch (props.state) {
		case 'included':
			return 'border-brand bg-brand-highlight text-contrast'
		case 'excluded':
			return 'border-brand-red bg-highlight-red text-contrast'
		case 'locked':
			return 'cursor-default border-dashed border-surface-5 bg-surface-4 text-primary'
		default:
			return 'border-surface-5 bg-transparent text-secondary hover:bg-surface-4 hover:text-contrast'
	}
})

const showExclude = computed(
	() => props.excludable && (props.state === 'off' || props.state === 'included'),
)

function onContextMenu() {
	if (props.excludable && props.state !== 'locked') emit('exclude')
}
</script>

<template>
	<span class="group relative inline-flex max-w-full">
		<button
			type="button"
			class="inline-flex max-w-full items-center gap-1 rounded-full border border-solid px-2.5 py-1 text-sm font-semibold transition-all"
			:class="[stateClass, state !== 'locked' && 'cursor-pointer active:scale-[0.97]']"
			:aria-pressed="state === 'locked' ? undefined : state !== 'off'"
			@click="state !== 'locked' && emit('toggle')"
			@contextmenu.prevent="onContextMenu"
		>
			<LockIcon v-if="state === 'locked'" class="size-3.5 shrink-0" aria-hidden="true" />
			<CheckIcon v-else-if="state === 'included'" class="size-3.5 shrink-0" aria-hidden="true" />
			<BanIcon
				v-else-if="state === 'excluded'"
				class="size-3.5 shrink-0 text-brand-red"
				aria-hidden="true"
			/>
			<component
				:is="icon"
				v-if="icon"
				class="size-4 shrink-0"
				:style="iconColor ? { color: iconColor } : undefined"
				aria-hidden="true"
			/>
			<span class="truncate">{{ label }}</span>
		</button>
		<button
			v-if="showExclude"
			v-tooltip="formatMessage(messages.exclude, { option: label })"
			type="button"
			class="pointer-events-none absolute -right-1.5 -top-1.5 z-10 flex size-5 cursor-pointer items-center justify-center rounded-full border border-solid border-surface-5 bg-surface-4 p-0 text-secondary opacity-0 transition-opacity hover:text-brand-red focus-visible:pointer-events-auto focus-visible:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100"
			:aria-label="formatMessage(messages.exclude, { option: label })"
			@click="emit('exclude')"
		>
			<BanIcon class="size-3" aria-hidden="true" />
		</button>
	</span>
</template>
