<template>
	<EmptyState
		type="error"
		:heading="formatMessage(messages.heading)"
		:description="formatMessage(messages.description)"
	>
		<template #actions>
			<ButtonLink
				type="colored"
				color="brand"
				size="lg"
				href="https://support.modrinth.com"
				target="_blank"
			>
				<SupportChatIcon />
				{{ formatMessage(messages.contactSupport) }}
			</ButtonLink>
		</template>
	</EmptyState>
</template>

<script setup lang="ts">
import { SupportChatIcon } from '@modrinth/assets'
import { ButtonLink, defineMessages, EmptyState, useVIntl } from '@modrinth/ui'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	heading: {
		id: 'dashboard.revenue.restricted.heading',
		defaultMessage: 'Rewards Program unavailable',
	},
	description: {
		id: 'dashboard.revenue.restricted.description',
		defaultMessage:
			'Your account is not eligible to take part in the Rewards Program. If you think this is a mistake, please contact support.',
	},
	contactSupport: {
		id: 'dashboard.revenue.restricted.contact-support',
		defaultMessage: 'Contact support',
	},
})
</script>
