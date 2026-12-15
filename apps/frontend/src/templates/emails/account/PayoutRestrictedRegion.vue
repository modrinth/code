<script setup lang="ts">
import { Button, Heading, Link as VLink, Section, Text } from '@vue-email/components'

import StyledEmail from '../shared/StyledEmail.vue'
</script>

<template>
	<StyledEmail
		title="Withdrawals are unavailable on your Modrinth account"
		:manual-links="[
			{ link: 'https://modrinth.com/legal/cmp', label: 'Rewards Program Terms' },
			{ link: 'https://support.modrinth.com', label: 'Support Portal' },
		]"
	>
		<Heading as="h1" class="mb-2 text-2xl font-bold">Withdrawals unavailable</Heading>

		<Text class="text-base">Hi <span class="no-auto-link">{user.name}</span>,</Text>

		<Text class="text-base">
			Your account was used in a country or region our payment provider isn't allowed to send
			payouts to, so withdrawals from the
			<VLink href="https://modrinth.com/legal/cmp" class="text-green underline"
				>Rewards Program</VLink
			>
			are no longer available on your account.
		</Text>

		<Text class="text-base">
			Your projects will remain monetized and you will still be able to view the revenue earned from
			the
			<VLink href="https://modrinth.com/legal/cmp" class="text-green underline"
				>Rewards Program</VLink
			>.
		</Text>

		<Text class="text-base">If you think this is a mistake, please contact support.</Text>

		<Section class="mb-4 mt-4">
			<Button
				href="https://support.modrinth.com"
				target="_blank"
				class="text-accentContrast inline-block rounded-[12px] bg-brand pb-3 pl-4 pr-4 pt-3 text-[14px] font-bold"
			>
				Contact support
			</Button>
		</Section>
	</StyledEmail>
</template>
