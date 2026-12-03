<script setup lang="ts">
import { CheckIcon, LockIcon, RadioButtonCheckedIcon, RadioButtonIcon } from '@modrinth/assets'
import type { BrowseFilterOptionState } from '@modrinth/ui'
import type { Component } from 'vue'
import { computed } from 'vue'

const props = defineProps<{
	label: string
	state: BrowseFilterOptionState
	variant: 'check' | 'radio'
	icon?: Component
}>()

const emit = defineEmits<{
	toggle: []
}>()

const stateClass = computed(() => {
	if (props.state === 'locked') {
		return 'cursor-default border-dashed border-surface-5 bg-surface-4 text-primary'
	}
	if (props.state === 'included') {
		return props.variant === 'check'
			? 'border-transparent bg-brand-highlight text-contrast'
			: 'border-transparent bg-transparent text-contrast'
	}
	return 'border-transparent bg-transparent text-secondary hover:bg-surface-4 hover:text-contrast'
})
</script>

<template>
	<button
		type="button"
		class="flex w-full items-center gap-2 rounded-xl border border-solid px-2 py-1.5 text-left text-sm font-semibold transition-all"
		:class="[stateClass, state !== 'locked' && 'cursor-pointer active:scale-[0.98]']"
		:role="variant === 'radio' ? 'radio' : undefined"
		:aria-checked="variant === 'radio' ? state === 'included' : undefined"
		:aria-pressed="variant === 'check' && state !== 'locked' ? state === 'included' : undefined"
		@click="state !== 'locked' && emit('toggle')"
	>
		<template v-if="variant === 'radio'">
			<RadioButtonCheckedIcon
				v-if="state === 'included'"
				class="size-5 shrink-0 text-brand"
				aria-hidden="true"
			/>
			<RadioButtonIcon v-else class="size-5 shrink-0" aria-hidden="true" />
		</template>
		<component :is="icon" v-else-if="icon" class="size-4 shrink-0" aria-hidden="true" />
		<span class="truncate">{{ label }}</span>
		<LockIcon v-if="state === 'locked'" class="ml-auto size-4 shrink-0" aria-hidden="true" />
		<CheckIcon
			v-else-if="variant === 'check' && state === 'included'"
			class="ml-auto size-4 shrink-0"
			aria-hidden="true"
		/>
	</button>
</template>
