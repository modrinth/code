<script setup lang="ts" generic="T extends string">
import { ListTreeIcon } from '@modrinth/assets'

import SelectMenu, { type SelectMenuOption } from '#ui/components/base/SelectMenu.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

export type GroupOption<V extends string = string> = SelectMenuOption<V>

defineProps<{ options: GroupOption<T>[] }>()

const groupBy = defineModel<T>({ required: true })

const { formatMessage } = useVIntl()

const messages = defineMessages({
	groupBy: {
		id: 'group-menu.label',
		defaultMessage: 'Group by',
	},
})
</script>

<template>
	<SelectMenu
		v-model="groupBy"
		:options="options"
		:icon="ListTreeIcon"
		:label="formatMessage(messages.groupBy)"
	/>
</template>
