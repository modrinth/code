<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'

import { useVIntl } from '../../composables/i18n'
import { getPaymentMethodIcon, paymentMethodMessages } from '../../utils'

const { formatMessage } = useVIntl()
defineProps<{
	method: Labrinth.Billing.Internal.PaymentMethod
}>()
</script>

<template>
	<template v-if="'type' in method">
		<component :is="getPaymentMethodIcon(method.type)" class="size-[1.5em]" />
		<span v-if="method.type === 'card' && 'card' in method && method.card">
			{{
				formatMessage(paymentMethodMessages.paymentMethodCardDisplay, {
					card_brand: formatMessage(
						paymentMethodMessages[method.card.brand as keyof typeof paymentMethodMessages] ??
							paymentMethodMessages.unknown,
					),
					last_four: method.card.last4,
				})
			}}
		</span>
		<template v-else>
			{{
				formatMessage(
					paymentMethodMessages[method.type as keyof typeof paymentMethodMessages] ??
						paymentMethodMessages.unknown,
				)
			}}
		</template>

		<span
			v-if="
				method.type === 'cashapp' &&
				typeof method.cashapp?.cashtag === 'string' &&
				method.cashapp.cashtag
			"
		>
			({{ method.cashapp.cashtag }})
		</span>
		<span v-else-if="method.type === 'paypal' && 'paypal' in method && method.paypal?.payer_email">
			({{ method.paypal.payer_email }})
		</span>
	</template>
</template>
