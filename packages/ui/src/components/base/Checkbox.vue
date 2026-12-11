<template>
	<button
		type="button"
		class="group bg-transparent border-none p-0 m-0 flex items-center text-left gap-3 checkbox-outer outline-offset-4 text-contrast"
		:disabled="disabled"
		:class="
			disabled
				? 'cursor-not-allowed opacity-50'
				: 'cursor-pointer hover:brightness-[--hover-brightness] focus-visible:brightness-[--hover-brightness]'
		"
		:aria-label="description || label || undefined"
		:aria-checked="indeterminate ? 'mixed' : modelValue"
		role="checkbox"
		@click="toggle"
	>
		<span
			class="aspect-square flex shrink-0 items-center justify-center border-[1px] border-solid"
			:class="[
				color === 'white'
					? {
							'w-6 h-6 rounded-lg': true,
							'bg-contrast border-contrast text-surface-4': modelValue,
							'bg-transparent border-primary text-primary': !modelValue,
							'group-active:scale-95': !disabled,
						}
					: {
							'w-5 h-5 rounded-md': true,
							'bg-brand border-button-border text-brand-inverted': modelValue,
							'bg-checkbox-bg border-surface-5 text-primary': !modelValue,
							'checkbox-shadow group-active:scale-95': !disabled,
						},
			]"
		>
			<MinusIcon v-if="indeterminate" aria-hidden="true" stroke-width="3" />
			<CheckIcon v-else-if="modelValue" aria-hidden="true" stroke-width="3" />
		</span>
		<!-- aria-hidden is set so screenreaders only use the <button>'s aria-label -->
		<span v-if="label" :class="labelClass" aria-hidden="true">
			{{ label }}
		</span>
		<slot v-else />
	</button>
</template>
<script setup lang="ts">
import { CheckIcon, MinusIcon } from '@modrinth/assets'
import type { HTMLAttributes } from 'vue'

const emit = defineEmits<{
	'update:modelValue': [modelValue: boolean, event?: MouseEvent]
}>()

const props = withDefaults(
	defineProps<{
		label?: string
		labelClass?: HTMLAttributes['class']
		disabled?: boolean
		description?: string
		modelValue: boolean
		clickEvent?: () => void
		indeterminate?: boolean
		color?: 'brand' | 'white'
	}>(),
	{
		label: '',
		labelClass: '',
		disabled: false,
		description: '',
		modelValue: false,
		clickEvent: () => {},
		indeterminate: false,
		color: 'brand',
	},
)

function toggle(event: MouseEvent) {
	if (!props.disabled) {
		emit('update:modelValue', !props.modelValue, event)
	}
}
</script>

<style lang="scss" scoped>
.checkbox-shadow {
	box-shadow: 1px 1px 2px 0 rgba(0, 0, 0, 0.08);
}
</style>
