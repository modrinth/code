<template>
	<EmptyState
		type="no-credit-card"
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
		defaultMessage: 'Rewards Program unavailable',
	},
	description: {
		id: 'dashboard.revenue.restricted.description',
		defaultMessage: 'Your account has been removed from the Rewards Program.',
	},
})
</script>
