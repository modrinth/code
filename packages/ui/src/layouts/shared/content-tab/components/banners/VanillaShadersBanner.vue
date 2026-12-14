<template>
	<Admonition
		type="info"
		:header="formatMessage(messages.header)"
		dismissible
		@dismiss="emit('dismiss')"
	>
		{{ formatMessage(messages.body) }}
	</Admonition>
</template>

<script setup lang="ts">
import Admonition from '#ui/components/base/Admonition.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

const emit = defineEmits<{
	dismiss: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'content.vanilla-shaders-banner.header',
		defaultMessage: 'Looking for vanilla shaders?',
	},
	body: {
		id: 'content.vanilla-shaders-banner.body',
		defaultMessage:
			'You installed some shaders packaged as resource packs, these can be found in the resource packs tab.',
	},
})
</script>
