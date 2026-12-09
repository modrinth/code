<template>
	<div class="mb-20 flex flex-col gap-4">
		<div v-if="viewedUserId" class="flex items-center gap-3">
			<ButtonLink
				v-tooltip="'Back to admin billing'"
				:to="`/admin/billing/${viewedUserId}`"
				aria-label="Back to admin billing"
				size="lg"
				class="!w-10 shrink-0 !rounded-full !px-0"
			>
				<LeftArrowIcon aria-hidden="true" />
			</ButtonLink>
			<div
				class="flex min-w-0 flex-1 flex-col gap-1 rounded-2xl border border-solid border-brand bg-surface-3 p-4"
			>
				<strong class="text-brand">Admin view</strong>
				<p class="m-0">
					Viewing charges for <strong>{{ viewedUser?.username ?? viewedUserId }}</strong>
					<template v-if="viewedUser?.username"> ({{ viewedUserId }})</template>.
				</p>
			</div>
		</div>
		<div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
			<div class="flex items-center gap-3">
				<ButtonLink
					v-if="!viewedUserId"
					v-tooltip="formatMessage(messages.backToBilling)"
					to="/settings/billing"
					:aria-label="formatMessage(messages.backToBilling)"
					size="lg"
					class="!w-10 !rounded-full !px-0"
				>
					<LeftArrowIcon aria-hidden="true" />
				</ButtonLink>
				<h2 class="m-0 text-xl font-semibold text-contrast md:text-2xl">
					{{ formatMessage(messages.title) }}
				</h2>
			</div>
			<div class="w-full sm:max-w-[250px]">
				<Combobox
					v-model="selectedYear"
					:options="yearOptions"
					:display-value="
						selectedYear === 'all' ? formatMessage(messages.allYears) : String(selectedYear)
					"
					:disabled="isPending"
					listbox
				/>
			</div>
		</div>
		<p v-if="!viewedUserId" class="m-0 leading-tight">{{ formatMessage(messages.description) }}</p>
		<div v-if="isPending" role="status" class="flex flex-col gap-3 md:gap-4">
			<span class="sr-only">{{ formatMessage(messages.loading) }}</span>
			<div
				v-for="i in 4"
				:key="`charge-skeleton-${i}`"
				aria-hidden="true"
				class="flex items-center gap-3"
			>
				<div
					class="size-10 shrink-0 animate-pulse rounded-full bg-surface-3 motion-reduce:animate-none md:size-12"
				/>
				<div class="flex min-w-0 flex-1 flex-col gap-2">
					<div
						class="h-5 w-40 max-w-full animate-pulse rounded-lg bg-surface-3 motion-reduce:animate-none"
					/>
					<div
						class="h-3 w-28 max-w-full animate-pulse rounded-lg bg-surface-3 motion-reduce:animate-none"
					/>
				</div>
				<div
					class="h-5 w-20 shrink-0 animate-pulse rounded-lg bg-surface-3 motion-reduce:animate-none"
				/>
			</div>
		</div>
		<div
			v-else-if="isError"
			role="alert"
			class="flex flex-col items-start gap-3 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
		>
			<p class="m-0">{{ formatMessage(messages.loadError) }}</p>
			<Button :disabled="isFetching" @click="refetch()">
				{{ formatMessage(messages.retry) }}
			</Button>
		</div>
		<div v-else-if="groupedCharges.length" class="-mt-2 flex flex-col gap-5 md:gap-6">
			<section v-for="group in groupedCharges" :key="group.period" class="flex flex-col">
				<h3 class="text-base font-medium text-primary md:text-lg">{{ group.label }}</h3>
				<div class="flex flex-col gap-3 md:gap-4">
					<BillingChargeRow v-for="charge in group.charges" :key="charge.id" :charge="charge" />
				</div>
			</section>
		</div>
		<EmptyState
			v-else
			:heading="formatMessage(messages.noCharges)"
			:description="formatMessage(messages.noChargesDescription)"
		/>
	</div>
</template>
<script setup lang="ts">
import { LeftArrowIcon } from '@modrinth/assets'
import {
	BillingChargeRow,
	Button,
	ButtonLink,
	Combobox,
	defineMessages,
	EmptyState,
	injectModrinthClient,
	useFormatDateTime,
	useVIntl,
} from '@modrinth/ui'
import { isAdmin } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import dayjs from 'dayjs'
import { computed, ref, watch } from 'vue'

import { products } from '~/generated/state.json'

definePageMeta({
	middleware: [
		'auth',
		async (to) => {
			if (to.query.user_id === undefined) return

			const auth = await useAuth()
			if (!isAdmin(auth.value.user)) {
				throw createError({ statusCode: 403, statusMessage: 'Forbidden' })
			}
			if (typeof to.query.user_id !== 'string' || !to.query.user_id.trim()) {
				throw createError({ statusCode: 400, statusMessage: 'Invalid user ID' })
			}
		},
	],
})

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const auth = await useAuth()
const route = useRoute()
const viewedUserId = computed(() =>
	isAdmin(auth.value.user) && typeof route.query.user_id === 'string'
		? route.query.user_id.trim() || undefined
		: undefined,
)
const { data: viewedUser } = useQuery({
	queryKey: computed(() => ['user', viewedUserId.value] as const),
	queryFn: () => client.labrinth.users_v2.get(viewedUserId.value ?? ''),
	enabled: computed(() => !!viewedUserId.value),
})

const formatMonth = useFormatDateTime({ year: 'numeric', month: 'long' })

const messages = defineMessages({
	backToBilling: {
		id: 'settings.billing.charges.back-to-billing',
		defaultMessage: 'Back to billing settings',
	},
	title: {
		id: 'settings.billing.charges.title',
		defaultMessage: 'Charges',
	},
	description: {
		id: 'settings.billing.charges.description',
		defaultMessage: 'View your past and upcoming charges to your Modrinth account.',
	},
	loading: {
		id: 'settings.billing.charges.loading',
		defaultMessage: 'Loading charges...',
	},
	loadError: {
		id: 'settings.billing.charges.load-error',
		defaultMessage: 'Could not load your charges.',
	},
	retry: {
		id: 'settings.billing.charges.retry',
		defaultMessage: 'Try again',
	},
	allYears: {
		id: 'settings.billing.charges.year.all',
		defaultMessage: 'All years',
	},
	thisMonth: {
		id: 'settings.billing.charges.period.this-month',
		defaultMessage: 'This month',
	},
	lastMonth: {
		id: 'settings.billing.charges.period.last-month',
		defaultMessage: 'Last month',
	},
	noCharges: {
		id: 'settings.billing.charges.none',
		defaultMessage: 'No charges',
	},
	noChargesDescription: {
		id: 'settings.billing.charges.none.description',
		defaultMessage: 'Your charges for the selected year will appear here.',
	},
})

useHead({
	title: () => `${formatMessage(messages.title)} - Modrinth`,
})

const chargesQuery = useQuery({
	queryKey: computed(() =>
		viewedUserId.value
			? (['billing', 'payments', viewedUserId.value] as const)
			: (['billing', 'payments'] as const),
	),
	queryFn: () => client.labrinth.billing_internal.getPayments(viewedUserId.value),
})
const subscriptionsQuery = useQuery({
	queryKey: computed(() =>
		viewedUserId.value
			? (['billing', 'subscriptions', viewedUserId.value] as const)
			: (['billing', 'subscriptions'] as const),
	),
	queryFn: () => client.labrinth.billing_internal.getSubscriptions(viewedUserId.value),
})
const historyQueries = [chargesQuery, subscriptionsQuery]
const isPending = computed(() => historyQueries.some((query) => query.isPending.value))
const isError = computed(() => historyQueries.some((query) => query.isError.value))
const isFetching = computed(() => historyQueries.some((query) => query.isFetching.value))
const refetch = () => Promise.all(historyQueries.map((query) => query.refetch()))

const subscriptionsById = computed(
	() =>
		new Map(subscriptionsQuery.data.value?.map((subscription) => [subscription.id, subscription])),
)
const charges = computed(() =>
	(chargesQuery.data.value ?? [])
		.filter((charge) => charge.status !== 'cancelled')
		.map((charge) => {
			const product = products.find((product) =>
				product.prices.some((price) => price.id === charge.price_id),
			)
			const subscription = charge.subscription_id
				? subscriptionsById.value.get(charge.subscription_id)
				: undefined
			return {
				...charge,
				productType: product?.metadata?.type ?? subscription?.metadata?.type,
			}
		}),
)

type Charge = NonNullable<typeof charges.value>[number]

const selectedYear = ref<number | 'all'>('all')
watch(viewedUserId, () => {
	selectedYear.value = 'all'
})
const sortedCharges = computed(() =>
	[...(charges.value ?? [])].sort((a, b) => dayjs(b.due).valueOf() - dayjs(a.due).valueOf()),
)
const yearOptions = computed(() => {
	const years = [...new Set(sortedCharges.value.map((charge) => dayjs(charge.due).year()))]
	return [
		{ value: 'all' as const, label: formatMessage(messages.allYears) },
		...years.sort((a, b) => b - a).map((year) => ({ value: year, label: String(year) })),
	]
})
const filteredCharges = computed(() =>
	sortedCharges.value.filter(
		(charge) => selectedYear.value === 'all' || dayjs(charge.due).year() === selectedYear.value,
	),
)

function getPeriodLabel(date: string) {
	const chargeDate = dayjs(date)
	const now = dayjs()
	if (chargeDate.isSame(now, 'month')) return formatMessage(messages.thisMonth)
	if (chargeDate.isSame(now.subtract(1, 'month'), 'month')) return formatMessage(messages.lastMonth)
	return formatMonth(chargeDate.toDate())
}

const groupedCharges = computed(() => {
	const groups = new Map<string, { period: string; label: string; charges: Charge[] }>()
	for (const charge of filteredCharges.value) {
		const period = dayjs(charge.due).format('YYYY-MM')
		const group = groups.get(period)
		if (group) {
			group.charges.push(charge)
		} else {
			groups.set(period, { period, label: getPeriodLabel(charge.due), charges: [charge] })
		}
	}
	return [...groups.values()]
})
</script>
