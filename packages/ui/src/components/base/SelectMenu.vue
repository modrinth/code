<script setup lang="ts" generic="T extends string | number">
import { ChevronsUpDownIcon } from '@modrinth/assets'
import { type Component, computed } from 'vue'

import { type ButtonMenuOption, TeleportOverflowMenu } from '#ui/components/base/buttons'

export interface SelectMenuOption<V extends string | number = string> {
	value: V
	label: string
}

const props = defineProps<{
	options: SelectMenuOption<T>[]
	icon: Component
	label: string
	tooltip?: string
	remainOpen?: boolean
}>()

const selected = defineModel<T>({ required: true })

const emit = defineEmits<{
	hover: [value: T]
}>()

const activeLabel = computed(
	() => props.options.find((option) => option.value === selected.value)?.label ?? '',
)

const menuOptions = computed<ButtonMenuOption[]>(() =>
	props.options.map((option) => ({
		id: String(option.value),
		label: option.label,
		selected: option.value === selected.value,
		remainOpen: props.remainOpen,
		onHover: () => emit('hover', option.value),
		action: () => {
			selected.value = option.value
		},
	})),
)
</script>

<template>
	<TeleportOverflowMenu
		type="base"
		size="lg"
		:tooltip="tooltip"
		:label="label"
		:options="menuOptions"
		:icon-only="false"
		animate-width
	>
		<component :is="icon" aria-hidden="true" />
		{{ activeLabel }}
		<ChevronsUpDownIcon aria-hidden="true" />
		<template v-if="$slots.footer" #footer="{ close }">
			<slot name="footer" :close="close" />
		</template>
	</TeleportOverflowMenu>
</template>
