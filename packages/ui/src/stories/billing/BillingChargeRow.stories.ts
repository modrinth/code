import type { Labrinth } from '@modrinth/api-client'
import type { Meta, StoryObj } from '@storybook/vue3-vite'

import BillingChargeRow from '../../components/billing/BillingChargeRow.vue'

type Charge = Labrinth.Billing.Internal.Charge & { productType?: string }

const paidCharge: Charge = {
	id: 'paid-charge',
	user_id: 'example-user',
	price_id: 'example-price',
	amount: 499,
	currency_code: 'USD',
	status: 'succeeded',
	due: '2026-12-01T00:00:00Z',
	last_attempt: null,
	type: 'subscription',
	subscription_id: 'example-subscription',
	subscription_interval: 'monthly',
	platform: 'Stripe',
	parent_charge_id: null,
	net: null,
	productType: 'midas',
}

const meta = {
	title: 'Billing/BillingChargeRow',
	component: BillingChargeRow,
	args: { charge: paidCharge },
} satisfies Meta<typeof BillingChargeRow>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {}

export const AllStates: StoryObj = {
	render: () => ({
		components: { BillingChargeRow },
		setup() {
			const examples: { label: string; charge: Charge }[] = [
				{ label: 'Paid with tax note', charge: paidCharge },
				{
					label: 'Refund without tax note',
					charge: {
						...paidCharge,
						id: 'refund',
						type: 'refund',
						amount: -499,
						parent_charge_id: paidCharge.id,
					},
				},
				{
					label: 'Free Medal trial',
					charge: {
						...paidCharge,
						id: 'free-trial',
						amount: 0,
						status: 'expiring',
						subscription_interval: 'five-days',
						platform: 'None',
						productType: 'medal',
					},
				},
				{
					label: 'Upcoming Hosting charge with tax note',
					charge: { ...paidCharge, id: 'upcoming', status: 'open', productType: 'pyro' },
				},
				{
					label: 'Failed charge',
					charge: { ...paidCharge, id: 'failed', status: 'failed' },
				},
				{
					label: 'Processing charge',
					charge: { ...paidCharge, id: 'processing', status: 'processing' },
				},
				{
					label: 'Unknown one-time purchase with receipt fallback',
					charge: {
						...paidCharge,
						id: 'unknown',
						type: 'one-time',
						subscription_id: null,
						subscription_interval: null,
						productType: undefined,
					},
				},
			]
			return { examples }
		},
		template: /* html */ `
			<div class="flex max-w-3xl flex-col gap-6">
				<div v-for="example in examples" :key="example.charge.id" class="flex flex-col gap-2">
					<h3 class="m-0 text-sm font-medium text-secondary">{{ example.label }}</h3>
					<BillingChargeRow :charge="example.charge" />
				</div>
			</div>
		`,
	}),
}
