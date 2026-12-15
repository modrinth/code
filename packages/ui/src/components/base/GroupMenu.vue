<script setup lang="ts" generic="T extends string">
import { ChevronsUpDownIcon, ListTreeIcon } from '@modrinth/assets'
import { computed } from 'vue'

import { type ButtonMenuOption, TeleportOverflowMenu } from '#ui/components/base/buttons'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

export interface GroupOption<V extends string = string> {
	value: V
	label: string
}

const props = defineProps<{ options: GroupOption<T>[] }>()

const groupBy = defineModel<T>({ required: true })

const { formatMessage } = useVIntl()

const messages = defineMessages({
	groupBy: {
		id: 'group-menu.label',
		defaultMessage: 'Group by',
	},
})

const activeLabel = computed(
	() => props.options.find((option) => option.value === groupBy.value)?.label ?? '',
)

const menuOptions = computed<ButtonMenuOption[]>(() =>
	props.options.map((option) => ({
		id: option.value,
		label: option.label,
		selected: option.value === groupBy.value,
		action: () => {
			groupBy.value = option.value
		},
	})),
)
</script>

<template>
	<TeleportOverflowMenu
		type="base"
		size="lg"
		:label="formatMessage(messages.groupBy)"
		:options="menuOptions"
		:icon-only="false"
		animate-width
	>
		<ListTreeIcon aria-hidden="true" />
		{{ activeLabel }}
		<ChevronsUpDownIcon aria-hidden="true" />
	</TeleportOverflowMenu>
</template>
