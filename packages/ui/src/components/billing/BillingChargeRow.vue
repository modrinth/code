<template>
	<div class="flex items-start gap-2 md:gap-3">
		<div
			class="flex size-10 shrink-0 items-center justify-center rounded-full border border-solid border-surface-4 bg-surface-2 shadow-md md:size-12"
		>
			<ModrinthHostingColorIcon
				v-if="charge.productType === 'pyro' || charge.productType === 'medal'"
				class="size-8 md:size-10"
				aria-hidden="true"
			/>
			<ModrinthPlusColorIcon
				v-else-if="charge.productType === 'midas'"
				class="size-8 md:size-10"
				aria-hidden="true"
			/>
			<ReceiptIcon v-else class="size-6 text-secondary md:size-8" aria-hidden="true" />
		</div>
		<div class="flex min-w-0 flex-1 flex-wrap items-center justify-between gap-x-4 gap-y-2">
			<div class="flex min-w-0 flex-col gap-1">
				<span class="text-base font-semibold text-contrast md:text-lg">
					<template v-if="charge.productType === 'midas'">{{
						formatMessage(messages.productMidas)
					}}</template>
					<template v-else-if="charge.productType === 'pyro'">{{
						formatMessage(messages.productPyro)
					}}</template>
					<template v-else-if="charge.productType === 'medal'">{{
						formatMessage(messages.productMedalTrial)
					}}</template>
					<template v-else>{{ formatMessage(messages.productUnknown) }}</template>
				</span>
				<div class="flex flex-wrap items-center gap-1 text-xs text-secondary md:text-sm">
					<span :class="status.color">{{ formatMessage(status.message) }}</span>
					<BulletDivider />
					{{ formatDate(charge.due) }}
					<template v-if="charge.subscription_interval">
						<BulletDivider />
						{{
							formatMessage(messages.interval, {
								interval:
									charge.subscription_interval === 'five-days'
										? 'fiveDays'
										: charge.subscription_interval,
							})
						}}
					</template>
				</div>
			</div>
			<div class="flex shrink-0 flex-col items-end gap-0">
				<span class="text-base font-semibold text-contrast md:text-lg">{{
					charge.amount === 0
						? formatMessage(messages.noCharge)
						: formatPrice(charge.amount, charge.currency_code)
				}}</span>
				<span
					v-if="charge.amount > 0 && charge.type !== 'refund'"
					class="text-xs text-secondary md:text-sm"
				>
					{{ formatMessage(messages.plusTax) }}
				</span>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { ModrinthHostingColorIcon, ModrinthPlusColorIcon, ReceiptIcon } from '@modrinth/assets'
import { computed } from 'vue'

import { useFormatDateTime, useFormatPrice } from '../../composables'
import { defineMessages, useVIntl } from '../../composables/i18n'
import BulletDivider from '../base/BulletDivider.vue'

const props = defineProps<{
	charge: Labrinth.Billing.Internal.Charge & {
		productType?: string
	}
}>()

const { formatMessage } = useVIntl()
const formatPrice = useFormatPrice()
const formatDate = useFormatDateTime({ dateStyle: 'medium' })

const messages = defineMessages({
	noCharge: {
		id: 'settings.billing.charges.no-charge',
		defaultMessage: 'Free',
	},
	plusTax: {
		id: 'settings.billing.charges.plus-tax',
		defaultMessage: '+ tax',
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
		defaultMessage: 'Modrinth Hosting - Medal Trial',
	},
	productUnknown: {
		id: 'settings.billing.charges.product.unknown',
		defaultMessage: 'Modrinth purchase',
	},
	statusPaid: {
		id: 'settings.billing.charges.status.paid',
		defaultMessage: 'Paid',
	},
	statusRefunded: {
		id: 'settings.billing.charges.status.refunded',
		defaultMessage: 'Refund',
	},
	statusFreeTrial: {
		id: 'settings.billing.charges.status.free-trial',
		defaultMessage: 'Free trial',
	},
	statusFailed: {
		id: 'settings.billing.charges.status.failed',
		defaultMessage: 'Failed',
	},
	statusProcessing: {
		id: 'settings.billing.charges.status.processing',
		defaultMessage: 'Processing',
	},
	statusUpcoming: {
		id: 'settings.billing.charges.status.upcoming',
		defaultMessage: 'Upcoming',
	},
	statusCancelled: {
		id: 'settings.billing.charges.status.cancelled',
		defaultMessage: 'Cancelled',
	},
	interval: {
		id: 'settings.billing.charges.interval',
		defaultMessage:
			'{interval, select, fiveDays {5-day trial} monthly {Monthly} quarterly {Quarterly} yearly {Yearly} other {{interval}}}',
	},
})

const chargeStatuses = {
	succeeded: { message: messages.statusPaid, color: '' },
	expiring: { message: messages.statusFreeTrial, color: 'text-secondary' },
	failed: { message: messages.statusFailed, color: 'text-red' },
	processing: { message: messages.statusProcessing, color: 'text-blue' },
	open: { message: messages.statusUpcoming, color: 'text-orange' },
	cancelled: { message: messages.statusCancelled, color: '' },
}

const status = computed(() => {
	const charge = props.charge
	if (charge.status === 'succeeded' && charge.type === 'refund') {
		return { message: messages.statusRefunded, color: 'text-green' }
	}
	return chargeStatuses[charge.status]
})
</script>
