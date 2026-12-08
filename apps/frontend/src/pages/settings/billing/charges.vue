<template>
	<div>
		<section class="card">
			<Breadcrumbs
				:current-title="formatMessage(messages.title)"
				:link-stack="[
					{
						href: '/settings/billing',
						label: formatMessage(commonSettingsMessages.billing),
					},
				]"
			/>
			<h2>{{ formatMessage(messages.title) }}</h2>
			<p>{{ formatMessage(messages.description) }}</p>
			<p v-if="isPending" role="status">
				{{ formatMessage(messages.loading) }}
			</p>
			<div v-else-if="isError" role="alert">
				<p>{{ formatMessage(messages.loadError) }}</p>
				<Button :disabled="isFetching" @click="refetch()">
					{{ formatMessage(messages.retry) }}
				</Button>
			</div>
			<template v-else>
				<div
					v-for="charge in charges"
					:key="charge.id"
					class="universal-card recessed flex items-center justify-between gap-4"
				>
					<div class="flex flex-col gap-1">
						<div class="flex items-center gap-1">
							<span class="font-bold text-primary">
								<template v-if="charge.product?.metadata?.type === 'midas'">
									{{ formatMessage(messages.productMidas) }}
								</template>
								<template v-else-if="charge.product?.metadata?.type === 'pyro'">
									{{ formatMessage(messages.productPyro) }}
								</template>
								<template v-else>
									{{ formatMessage(messages.productMedalTrial) }}
								</template>
								<template v-if="charge.subscription_interval">
									{{ charge.subscription_interval }}
								</template>
							</span>
							⋅
							<span>{{ formatPrice(charge.amount, charge.currency_code) }}</span>
						</div>
						<div class="flex items-center gap-1">
							<Badge
								:color="charge.status === 'succeeded' ? 'green' : 'red'"
								:type="charge.status"
							/>
							⋅
							{{ formatDate(charge.due) }}
						</div>
					</div>
				</div>
			</template>
		</section>
	</div>
</template>
<script setup lang="ts">
import {
	Badge,
	Breadcrumbs,
	Button,
	commonSettingsMessages,
	defineMessages,
	injectModrinthClient,
	useFormatDateTime,
	useFormatPrice,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import { products } from '~/generated/state.json'

definePageMeta({
	middleware: 'auth',
})

const { formatMessage } = useVIntl()
const client = injectModrinthClient()

const formatPrice = useFormatPrice()
const formatDate = useFormatDateTime({
	year: 'numeric',
	month: '2-digit',
	day: '2-digit',
})

const messages = defineMessages({
	title: {
		id: 'settings.billing.charges.title',
		defaultMessage: 'Past charges',
	},
	description: {
		id: 'settings.billing.charges.description',
		defaultMessage: 'All of your past charges to your Modrinth account will be listed here:',
	},
	loading: {
		id: 'settings.billing.charges.loading',
		defaultMessage: 'Loading past charges...',
	},
	loadError: {
		id: 'settings.billing.charges.load-error',
		defaultMessage: 'Could not load your past charges.',
	},
	retry: {
		id: 'settings.billing.charges.retry',
		defaultMessage: 'Try again',
	},
	productMidas: {
		id: 'settings.billing.charges.product.midas',
		defaultMessage: 'Modrinth Plus',
	},
	productPyro: {
		id: 'settings.billing.charges.product.pyro',
		defaultMessage: 'Modrinth Hosting',
	},
	productMedalTrial: {
		id: 'settings.billing.charges.product.medal-trial',
		defaultMessage: 'Medal Server Trial',
	},
})

const {
	data: charges,
	isPending,
	isError,
	isFetching,
	refetch,
} = useQuery({
	queryKey: ['billing', 'payments'] as const,
	queryFn: () => client.labrinth.billing_internal.getPayments(),
	select: (charges) =>
		charges
			.filter((charge) => charge.status !== 'open' && charge.status !== 'cancelled')
			.map((charge) => ({
				...charge,
				product: products.find((product) =>
					product.prices.some((price) => price.id === charge.price_id),
				),
			})),
})
</script>
