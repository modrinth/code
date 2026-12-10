<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { createStripeElements } from '@modrinth/utils'
import type { Stripe as StripsJs, StripeElements } from '@stripe/stripe-js'
import { ref } from 'vue'

import { useDebugLogger } from '../../composables/debug-logger'
import ModalLoadingIndicator from '../modal/ModalLoadingIndicator.vue'

const debug = useDebugLogger('AddPaymentMethod')

const emit = defineEmits<{
	(e: 'startLoading' | 'stopLoading'): void
}>()

export type SetupIntentResponse = {
	client_secret: string
}

export type AddPaymentMethodProps = {
	publishableKey: string
	createSetupIntent: () => Promise<SetupIntentResponse>
	returnUrl: string
	onError: (error: Error) => void
}

const props = defineProps<AddPaymentMethodProps>()

const elementsLoaded = ref<0 | 1 | 2>(0)
const stripe = ref<StripsJs>()
const elements = ref<StripeElements>()
const error = ref(false)

function handleError(cause: unknown) {
	error.value = true
	props.onError(cause instanceof Error ? cause : new Error(String(cause)))
}

async function reload(paymentMethods: Labrinth.Billing.Internal.PaymentMethod[]) {
	try {
		elementsLoaded.value = 0
		error.value = false

		const result = await props.createSetupIntent()

		const { loadStripe } = await import('@stripe/stripe-js/pure')
		const loadedStripe = await loadStripe(props.publishableKey)
		if (!loadedStripe) throw new Error('Failed to initialize Stripe.')
		stripe.value = loadedStripe
		const {
			elements: newElements,
			addressElement,
			paymentElement,
		} = createStripeElements(stripe.value, paymentMethods, {
			clientSecret: result.client_secret,
		})

		elements.value = newElements
		paymentElement.on('ready', () => {
			elementsLoaded.value += 1
		})
		addressElement.on('ready', () => {
			elementsLoaded.value += 1
		})
	} catch (err) {
		handleError(err)
	}
}

async function submit(): Promise<boolean> {
	if (!stripe.value || !elements.value || elementsLoaded.value !== 2) return false

	emit('startLoading')
	try {
		const result = await stripe.value.confirmSetup({
			elements: elements.value,
			confirmParams: {
				return_url: props.returnUrl,
			},
		})

		debug(result)

		if (result.error) {
			if (result.error.type !== 'validation_error') {
				handleError(new Error(result.error.message ?? 'Failed to add payment method.'))
			}
			return false
		}
		return true
	} catch (err) {
		handleError(err)
		return false
	} finally {
		emit('stopLoading')
	}
}

defineExpose({
	reload,
	submit,
})
</script>

<template>
	<div class="min-h-[16rem] flex flex-col gap-2 justify-center items-center">
		<div v-show="elementsLoaded < 2">
			<ModalLoadingIndicator :error="error">
				Loading...
				<template #error> Error loading Stripe payment UI. </template>
			</ModalLoadingIndicator>
		</div>
		<div class="w-full">
			<div id="address-element"></div>
			<div id="payment-element" class="mt-4"></div>
		</div>
	</div>
</template>
