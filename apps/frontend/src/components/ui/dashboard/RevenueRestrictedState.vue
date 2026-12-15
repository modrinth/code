<template>
	<EmptyState
		type="error"
		:heading="formatMessage(messages.heading)"
		:description="formatMessage(messages.description)"
	/>
</template>

<script setup lang="ts">
import { defineMessages, EmptyState, useVIntl } from '@modrinth/ui'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	heading: {
		id: 'dashboard.revenue.restricted.heading',
		defaultMessage: 'Removed from the Rewards Program',
	},
	description: {
		id: 'dashboard.revenue.restricted.description',
		defaultMessage: 'Your account can no longer earn revenue or make withdrawals.',
	},
})
</script>
