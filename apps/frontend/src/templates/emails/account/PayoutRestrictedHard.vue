<script setup lang="ts">
import { Heading, Link as VLink, Section, Text } from '@vue-email/components'

import StyledEmail from '../shared/StyledEmail.vue'
</script>

<template>
	<StyledEmail
		title="You're no longer eligible for the Modrinth Rewards Program"
		:manual-links="[{ link: 'https://modrinth.com/legal/cmp', label: 'Rewards Program Terms' }]"
	>
		<Heading as="h1" class="mb-2 text-2xl font-bold">Rewards Program unavailable</Heading>

		<Text class="text-base">Hi <span class="no-auto-link">{user.name}</span>,</Text>

		<Text class="text-base">
			We've determined that your account is not eligible to take part in the
			<VLink href="https://modrinth.com/legal/cmp" class="text-green underline"
				>Rewards Program</VLink
			>. Your account can no longer earn revenue or withdraw any existing revenue in your balance.
		</Text>

		<Section class="bg-bg-super mb-4 mt-4 rounded-lg border border-divider pb-4 pl-4 pr-4 pt-4">
			<Text class="m-0 text-sm font-semibold text-secondary">Reason</Text>
			<Text class="m-0 text-base">{payoutrestriction.reason}</Text>
		</Section>
	</StyledEmail>
</template>
