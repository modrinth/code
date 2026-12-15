<script setup lang="ts">
import { defineMessages, GroupMenu, type GroupOption, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

import { injectLibraryView } from '../../library-context'
import type { LibraryGroupBy } from '../../types'

const { displayState, groupOptions: availableGroupOptions } = injectLibraryView()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	customGroup: { id: 'app.library.group-by.custom-group', defaultMessage: 'Custom group' },
	instanceType: { id: 'app.library.group-by.instance-type', defaultMessage: 'Instance type' },
	loader: { id: 'app.library.group-by.loader', defaultMessage: 'Loader' },
	gameVersion: { id: 'app.library.group-by.game-version', defaultMessage: 'Game version' },
	noGrouping: { id: 'app.library.group-by.none', defaultMessage: 'No grouping' },
})

const groupLabels: Record<LibraryGroupBy, (typeof messages)[keyof typeof messages]> = {
	Group: messages.customGroup,
	'Instance type': messages.instanceType,
	Loader: messages.loader,
	'Game version': messages.gameVersion,
	None: messages.noGrouping,
}

const groupOptions = computed<GroupOption<LibraryGroupBy>[]>(() =>
	availableGroupOptions.value.map((option) => ({
		value: option,
		label: formatMessage(groupLabels[option]),
	})),
)
</script>

<template>
	<GroupMenu v-model="displayState.group" :options="groupOptions" />
</template>
