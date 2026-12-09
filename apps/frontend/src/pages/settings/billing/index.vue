<template>
	<div class="flex flex-col gap-8">
		<div
			v-if="queryErrors.length"
			role="alert"
			class="flex flex-col gap-2 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
		>
			<strong>{{ formatMessage(messages.loadError) }}</strong>
			<p v-for="(error, index) in queryErrors" :key="index" class="m-0">
				{{ getApiErrorMessage(error) }}
			</p>
			<Button class="w-fit" :disabled="isFetching" @click="retryFailedQueries">{{
				formatMessage(messages.retry)
			}}</Button>
		</div>
		<ServersUpgradeModalWrapper ref="upgradeModal" />
		<ResubscribeModal
			ref="pyroResubscribeModal"
			:payment-methods="paymentMethods"
			:regions="regions"
			:on-add-payment-method="addPaymentMethod"
			@resubscribe="handlePyroResubscribeConfirm"
		/>
		<section
			class="flex flex-col"
			aria-labelledby="subscriptions-heading"
			:aria-busy="isLoadingSubscriptions"
		>
			<h2 id="subscriptions-heading" class="m-0 text-2xl font-semibold">
				{{ formatMessage(messages.subscriptionTitle) }}
			</h2>
			<p class="mb-4 mt-2 leading-tight">{{ formatMessage(messages.subscriptionDescription) }}</p>
			<div v-if="isLoadingSubscriptions" role="status" class="flex flex-col gap-3">
				<span class="sr-only">{{ formatMessage(commonMessages.loadingLabel) }}</span>
				<div
					v-for="i in 2"
					:key="`subscription-skeleton-${i}`"
					aria-hidden="true"
					class="flex flex-wrap justify-between gap-4 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
				>
					<div class="flex flex-col gap-3">
						<div
							class="h-8 w-40 animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>

						<div
							class="h-5 w-32 animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>
						<div
							v-for="j in 3"
							:key="`subscription-skeleton-${i}-detail-${j}`"
							class="flex items-center gap-2"
						>
							<div
								class="size-5 animate-pulse rounded-full bg-surface-4 motion-reduce:animate-none"
							/>
							<div
								class="h-4 w-44 animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
							/>
						</div>
					</div>
					<div class="flex flex-col gap-3 sm:items-end">
						<div
							class="h-7 w-32 animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>
						<div
							class="h-4 w-40 animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>
						<div
							class="mt-auto h-9 w-28 animate-pulse rounded-xl bg-surface-4 motion-reduce:animate-none"
						/>
					</div>
				</div>
			</div>
			<div v-else class="flex flex-col gap-3">
				<div class="rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4">
					<ConfirmModal
						ref="modalCancel"
						:title="formatMessage(cancelModalMessages.title)"
						:description="formatMessage(cancelModalMessages.description)"
						:proceed-label="formatMessage(cancelModalMessages.action)"
						@proceed="cancelSubscription(cancelSubscriptionId, true)"
					/>
					<div class="flex flex-wrap justify-between gap-4">
						<div class="flex flex-col gap-4">
							<template v-if="midasCharge">
								<span v-if="midasCharge.status === 'open'">
									{{ formatMessage(messages.midasStatusOpen) }}
								</span>
								<span v-else-if="midasCharge.status === 'processing'" class="text-orange">
									{{ formatMessage(messages.midasStatusProcessing) }}
								</span>
								<span v-else-if="midasCharge.status === 'cancelled'">
									{{ formatMessage(messages.midasStatusCancelledLine1) }} <br />
									{{ formatMessage(messages.midasStatusCancelledLine2) }}
								</span>
								<span v-else-if="midasCharge.status === 'failed'" class="text-red">
									{{ formatMessage(messages.midasStatusFailed) }}
								</span>
							</template>

							<span v-else>{{ formatMessage(messages.midasUpsell) }}</span>
							<ModrinthPlusIcon class="h-8 w-min text-contrast" />
							<div class="flex flex-col gap-2">
								<span class="font-bold">{{ formatMessage(messages.midasBenefitsTitle) }}</span>
								<div class="flex items-center gap-2">
									<CheckCircleIcon class="h-5 w-5 shrink-0 text-brand" />
									<span>{{ formatMessage(messages.midasBenefitAdFree) }}</span>
								</div>
								<div class="flex items-center gap-2">
									<CheckCircleIcon class="h-5 w-5 shrink-0 text-brand" />
									<span>{{ formatMessage(messages.midasBenefitBadge) }}</span>
								</div>
								<div class="flex items-center gap-2">
									<CheckCircleIcon class="h-5 w-5 shrink-0 text-brand" />
									<span>{{ formatMessage(messages.midasBenefitSupport) }}</span>
								</div>
							</div>
						</div>
						<div class="flex w-full flex-wrap justify-between gap-4 xl:w-auto xl:flex-col">
							<div class="flex flex-col gap-1 xl:ml-auto xl:text-right">
								<span class="text-2xl font-semibold text-contrast">
									<template v-if="midasCharge && midasSubscription && midasSubscriptionPrice">
										{{
											formatMessage(messages.pricePerInterval, {
												price: formatPrice(
													getIntervalPrice(midasSubscriptionPrice, midasSubscription.interval),
													midasSubscriptionPrice.currency_code,
												),
												interval: getIntervalNounLabel(midasSubscription.interval),
											})
										}}
									</template>
									<template v-else-if="!midasSubscription && price && monthlyPrice != null">
										{{
											formatMessage(messages.pricePerInterval, {
												price: formatPrice(monthlyPrice, price.currency_code),
												interval: formatMessage(messages.intervalMonth),
											})
										}}
									</template>
								</span>
								<!-- Next charge preview for Midas when interval is changing -->
								<div
									v-if="
										midasCharge &&
										midasCharge.status === 'open' &&
										midasSubscription &&
										midasSubscription.interval &&
										midasCharge.subscription_interval !== midasSubscription.interval
									"
									class="-mt-1 flex items-baseline gap-2 text-sm text-secondary"
								>
									<span class="opacity-70">{{ formatMessage(messages.nextLabel) }}</span>
									<span class="font-semibold text-contrast">
										{{
											formatMessage(messages.pricePerInterval, {
												price: formatPrice(midasCharge.amount, midasCharge.currency_code),
												interval: getIntervalNounLabel(midasCharge.subscription_interval),
											})
										}}
									</span>
								</div>
								<template v-if="midasCharge">
									<span class="text-sm text-secondary">
										{{
											formatMessage(messages.sinceDate, {
												date: formatDate(midasSubscription?.created),
											})
										}}
									</span>
									<span v-if="midasCharge.status === 'open'" class="text-sm text-secondary">
										{{
											formatMessage(messages.renewsDate, {
												date: formatDate(midasCharge.due),
											})
										}}
									</span>
									<span
										v-else-if="midasCharge.status === 'cancelled'"
										class="text-sm text-secondary"
									>
										{{
											formatMessage(messages.expiresDate, {
												date: formatDate(midasCharge.due),
											})
										}}
									</span>
									<span
										v-if="
											midasCharge.status === 'open' &&
											midasSubscription &&
											midasSubscription.interval &&
											midasCharge.subscription_interval !== midasSubscription.interval
										"
										class="text-sm text-secondary"
									>
										{{
											formatMessage(messages.switchesToBillingOn, {
												interval: midasCharge.subscription_interval,
												date: formatDate(midasCharge.due),
											})
										}}
									</span>
								</template>

								<span
									v-else-if="price && monthlyPrice != null && yearlyPrice != null"
									class="text-sm text-secondary"
								>
									{{
										formatMessage(messages.orYearlySave, {
											price: formatPrice(yearlyPrice, price.currency_code),
											percent: calculateSavings(monthlyPrice, yearlyPrice),
										})
									}}
								</span>
							</div>
							<div
								v-if="midasCharge && midasCharge.status === 'failed'"
								class="ml-auto flex flex-row-reverse items-center gap-2"
							>
								<Button
									v-if="midasCharge && midasCharge.status === 'failed'"
									@click="
										() => {
											midasPurchaseModal?.show()
										}
									"
								>
									<UpdatedIcon />
									{{ formatMessage(messages.updateMethod) }}
								</Button>
								<TeleportOverflowMenu
									type="quiet"
									:label="formatMessage(commonMessages.moreOptionsButton)"
									:options="[
										{
											id: 'cancel',
											label: formatMessage(commonMessages.cancelButton),
											action: () => {
												cancelSubscriptionId = midasSubscription?.id ?? null
												modalCancel?.show()
											},
										},
									]"
								>
									<MoreVerticalIcon />
									<template #cancel
										><XIcon /> {{ formatMessage(commonMessages.cancelButton) }}</template
									>
								</TeleportOverflowMenu>
							</div>
							<div
								v-else-if="midasCharge && midasCharge.status !== 'cancelled'"
								class="ml-auto flex gap-2"
							>
								<Button
									:disabled="updatingSubscription"
									@click="
										() => {
											cancelSubscriptionId = midasSubscription?.id ?? null
											modalCancel?.show()
										}
									"
								>
									<XIcon /> {{ formatMessage(commonMessages.cancelButton) }}
								</Button>
							</div>
							<Button
								v-else-if="midasCharge && midasCharge.status === 'cancelled'"
								type="colored"
								color="purple"
								size="xl"
								class="ml-auto"
								@click="cancelSubscription(midasSubscription?.id, false)"
							>
								{{ formatMessage(messages.resubscribe) }} <RightArrowIcon />
							</Button>
							<Button
								v-else
								type="colored"
								color="purple"
								size="xl"
								class="ml-auto"
								@click="
									() => {
										midasPurchaseModal?.show()
									}
								"
							>
								{{ formatMessage(messages.subscribe) }} <RightArrowIcon />
							</Button>
						</div>
					</div>
				</div>
				<template v-if="pyroSubscriptions.length > 0">
					<div
						v-for="subscription in pyroSubscriptions"
						:key="subscription.id"
						class="overflow-hidden rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
					>
						<div class="flex flex-col justify-between gap-4">
							<div class="flex flex-col gap-4">
								<div class="flex flex-wrap items-center gap-3">
									<ModrinthServersIcon class="flex h-8 w-fit text-contrast" />
									<span
										v-if="subscription.isInactive"
										class="inline-flex shrink-0 items-center rounded-full bg-highlight-red px-2.5 py-0.5 text-sm font-medium text-red"
									>
										{{ formatMessage(messages.inactive) }}
									</span>
								</div>
								<div class="flex flex-col gap-6">
									<ServerListing
										v-if="subscription.serverInfo"
										class="[&>.server-listing-notice]:bg-surface-2 [&>[data-pyro-server-listing]]:bg-surface-2"
										v-bind="subscription.serverInfo"
										:is-provisioning="subscription.isProvisioning"
										:pending-change="getPendingChange(subscription) ?? undefined"
										:cancellation-date="getCancellationDate(subscription)"
										:on-download-world="
											getWorldDownload(subscription.serverInfo.server_id, serverFullList)
										"
									/>
									<div v-else class="w-fit">
										<p>
											{{ formatMessage(messages.pyroLinkedServerNotFound) }}
										</p>
										<div class="flex w-full flex-col gap-2">
											<CopyCode
												class="whitespace-nowrap"
												:text="
													formatMessage(messages.pyroServerIdLabel, {
														id: subscription.metadata.id,
													})
												"
											/>
											<CopyCode
												class="whitespace-nowrap"
												:text="
													formatMessage(messages.pyroStripeIdLabel, {
														id: subscription.id,
													})
												"
											/>
										</div>
									</div>

									<div
										class="flex flex-col justify-between gap-4 border-0 border-t border-solid border-surface-4 pt-4 sm:flex-row"
									>
										<div class="flex flex-col gap-2">
											<h3 class="m-0 mb-1 text-xl font-semibold leading-none">
												{{
													formatMessage(messages.planTitle, {
														size: getProductSize(getPyroProduct(subscription)),
													})
												}}
											</h3>
											<div class="flex items-center gap-2">
												<CheckCircleIcon class="h-5 w-5 text-brand" />
												<span>
													{{
														formatMessage(messages.pyroCpuLine, {
															shared: (getPyroProduct(subscription)?.metadata.cpu ?? 0) / 2,
															bursts: getPyroProduct(subscription)?.metadata?.cpu,
														})
													}}
												</span>
											</div>
											<div class="flex items-center gap-2">
												<CheckCircleIcon class="h-5 w-5 text-brand" />
												<span>
													{{
														getPyroProduct(subscription)?.metadata?.ram
															? formatMessage(messages.pyroRamLine, {
																	gb: (getPyroProduct(subscription)?.metadata.ram ?? 0) / 1024,
																})
															: ''
													}}
												</span>
											</div>
											<div class="flex items-center gap-2">
												<CheckCircleIcon class="h-5 w-5 text-brand" />
												<span>
													{{
														getPyroProduct(subscription)?.metadata?.swap
															? formatMessage(messages.pyroSwapLine, {
																	gb: (getPyroProduct(subscription)?.metadata.swap ?? 0) / 1024,
																})
															: ''
													}}
												</span>
											</div>
											<div class="flex items-center gap-2">
												<CheckCircleIcon class="h-5 w-5 text-brand" />
												<span>
													{{
														getPyroProduct(subscription)?.metadata?.storage
															? formatMessage(messages.pyroStorageLine, {
																	gb: (getPyroProduct(subscription)?.metadata.storage ?? 0) / 1024,
																})
															: ''
													}}
												</span>
											</div>
										</div>
										<div class="flex flex-col items-start justify-between gap-4 sm:items-end">
											<div class="flex flex-col items-start gap-2 sm:items-end">
												<h3 class="m-0 flex text-lg font-semibold text-contrast">
													<span class="leading-none text-contrast">
														{{
															getProductPrice(getPyroProduct(subscription), subscription.interval)
																? formatMessage(messages.pricePerInterval, {
																		price: formatPrice(
																			getPyroSubscriptionTotal(subscription),
																			getPyroSubscriptionCurrency(subscription),
																		),
																		interval: getIntervalNounLabel(subscription.interval),
																	})
																: ''
														}}
													</span>
												</h3>
												<div
													v-if="hasPendingPyroChange(subscription)"
													class="-mt-1 flex items-baseline gap-2 text-sm text-secondary"
												>
													<span class="opacity-70">{{ formatMessage(messages.nextLabel) }}</span>
													<span class="font-semibold text-contrast">
														{{
															formatMessage(messages.pricePerInterval, {
																price: formatPrice(
																	getPyroNextChargeTotal(subscription),
																	getPyroSubscriptionCurrency(subscription),
																),
																interval: getIntervalNounLabel(
																	getPyroCharge(subscription)?.subscription_interval ||
																		subscription.interval,
																),
															})
														}}
													</span>
												</div>
												<span
													v-if="subscription.next_charge_tax_amount != null"
													class="text-sm text-secondary"
												>
													{{
														formatMessage(messages.includesTax, {
															amount: formatPrice(
																subscription.next_charge_tax_amount,
																getPyroSubscriptionCurrency(subscription),
															),
														})
													}}
												</span>
												<div
													v-if="getPyroCharge(subscription)"
													class="flex flex-col items-start sm:items-end"
												>
													<span class="text-sm text-secondary">
														{{
															formatMessage(messages.sinceDate, {
																date: formatDate(subscription.created),
															})
														}}
													</span>
													<span
														v-if="getPyroCharge(subscription)?.status === 'open'"
														class="text-sm text-secondary"
													>
														{{
															formatMessage(messages.renewsDate, {
																date: formatDate(getPyroCharge(subscription)?.due),
															})
														}}
													</span>
													<span
														v-if="
															getPyroCharge(subscription)?.status === 'open' &&
															getPyroCharge(subscription)?.subscription_interval &&
															getPyroCharge(subscription)?.subscription_interval !==
																subscription.interval
														"
														class="text-sm text-secondary"
													>
														{{
															formatMessage(messages.switchesToBillingOn, {
																interval: getPyroCharge(subscription)?.subscription_interval,
																date: formatDate(getPyroCharge(subscription)?.due),
															})
														}}
													</span>
													<span
														v-else-if="getPyroCharge(subscription)?.status === 'processing'"
														class="text-sm text-orange"
													>
														{{ formatMessage(messages.pyroStatusProcessing) }}
													</span>
													<span
														v-else-if="getPyroCharge(subscription)?.status === 'cancelled'"
														class="text-sm text-secondary"
													>
														{{
															formatMessage(messages.expiresDate, {
																date: formatDate(getPyroCharge(subscription)?.due),
															})
														}}
													</span>
													<span
														v-else-if="getPyroCharge(subscription)?.status === 'failed'"
														class="text-sm text-red"
													>
														{{ formatMessage(messages.pyroStatusFailed) }}
													</span>
												</div>
											</div>
											<div class="flex flex-wrap gap-2">
												<Button
													v-if="
														getPyroCharge(subscription) &&
														getPyroCharge(subscription)?.status !== 'cancelled'
													"
													@click="showCancellationSurvey(subscription)"
												>
													<XIcon />
													{{ formatMessage(commonMessages.cancelButton) }}
												</Button>
												<Button
													v-if="
														getPyroCharge(subscription) &&
														getPyroCharge(subscription)?.status !== 'cancelled' &&
														getPyroCharge(subscription)?.status !== 'failed'
													"
													type="quiet"
													color="green"
													class="!text-green [&>svg]:!text-green"
													@click="showPyroUpgradeModal(subscription)"
												>
													<ArrowBigUpDashIcon />
													{{ formatMessage(messages.upgrade) }}
												</Button>
												<Button
													v-else-if="canResubscribe(subscription)"
													type="colored"
													color="green"
													size="xl"
													@click="openPyroResubscribeModal(subscription)"
												>
													{{ formatMessage(messages.resubscribe) }}
													<RightArrowIcon />
												</Button>
											</div>
										</div>
									</div>
								</div>
							</div>
						</div>
					</div>
				</template>
			</div>
		</section>

		<section
			class="flex flex-col"
			aria-labelledby="payment-methods-heading"
			:aria-busy="isLoadingPaymentMethods"
		>
			<ConfirmModal
				ref="modalConfirm"
				:title="formatMessage(deleteModalMessages.title)"
				:description="formatMessage(deleteModalMessages.description)"
				:proceed-label="formatMessage(deleteModalMessages.action)"
				@proceed="removePaymentMethod()"
			/>
			<PurchaseModal
				v-if="customer && midasProduct && price"
				ref="midasPurchaseModal"
				:product="midasProduct"
				:country="country"
				:publishable-key="config.public.stripePublishableKey"
				:send-billing-request="
					(body: Labrinth.Billing.Internal.InitiatePaymentRequest) =>
						client.labrinth.billing_internal.initiatePayment(body)
				"
				:on-error="
					(err: unknown) =>
						addNotification({
							title: formatMessage(commonMessages.errorNotificationTitle),
							type: 'error',
							text: getApiErrorMessage(err),
						})
				"
				:customer="customer"
				:payment-methods="paymentMethods"
				:return-url="`${config.public.siteUrl}/settings/billing`"
			/>
			<AddPaymentMethodModal
				ref="addPaymentMethodModal"
				:publishable-key="config.public.stripePublishableKey"
				:return-url="`${config.public.siteUrl}/settings/billing`"
				:create-setup-intent="createSetupIntent"
				:on-error="handleError"
			/>
			<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
				<h2 id="payment-methods-heading" class="m-0 text-2xl font-semibold">
					{{ formatMessage(messages.paymentMethodTitle) }}
				</h2>
				<Button @click="addPaymentMethod">
					<PlusIcon /> {{ formatMessage(messages.paymentMethodAdd) }}
				</Button>
			</div>
			<div v-if="isLoadingPaymentMethods" role="status" class="flex flex-col gap-3">
				<span class="sr-only">{{ formatMessage(commonMessages.loadingLabel) }}</span>
				<div
					v-for="i in 2"
					:key="`payment-method-skeleton-${i}`"
					aria-hidden="true"
					class="flex items-center gap-3 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
				>
					<div
						class="size-12 shrink-0 animate-pulse rounded-xl bg-surface-4 motion-reduce:animate-none"
					/>
					<div class="flex min-w-0 flex-1 flex-col gap-2">
						<div
							class="h-4 w-40 max-w-full animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>
						<div
							class="h-3 w-28 max-w-full animate-pulse rounded-lg bg-surface-4 motion-reduce:animate-none"
						/>
					</div>
					<div
						class="size-9 shrink-0 animate-pulse rounded-full bg-surface-4 motion-reduce:animate-none"
					/>
				</div>
			</div>
			<div
				v-else-if="paymentMethods.length === 0"
				class="rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4 text-secondary"
			>
				{{ formatMessage(messages.paymentMethodNone) }}
			</div>
			<div v-else class="flex flex-col gap-3">
				<div
					v-for="method in paymentMethods"
					:key="method.id"
					class="flex items-center justify-between gap-3 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4"
				>
					<div class="flex min-w-0 items-center gap-3">
						<div
							class="flex size-12 shrink-0 items-center justify-center rounded-xl border border-solid border-surface-5 bg-surface-4 text-contrast"
						>
							<component :is="getPaymentMethodIcon(method.type)" class="size-6" />
						</div>
						<div class="flex min-w-0 flex-col gap-0.5 break-words">
							<div class="flex flex-wrap items-center gap-2">
								<div class="font-bold text-contrast">
									<template v-if="method.type === 'card' && method.card">
										{{
											formatMessage(paymentMethodMessages.paymentMethodCardDisplay, {
												card_brand: getPaymentMethodLabel(method.card.brand),
												last_four: method.card.last4,
											})
										}}
									</template>
									<template v-else>
										{{ getPaymentMethodLabel(method.type) }}
									</template>
								</div>
								<div
									v-if="primaryPaymentMethodId === method.id"
									class="inline-flex shrink-0 items-center gap-1.5 rounded-full bg-highlight-green px-2.5 py-0.5 text-sm font-medium text-green"
								>
									{{ formatMessage(messages.paymentMethodPrimary) }}
								</div>
							</div>
							<div v-if="method.type === 'card' && method.card" class="text-secondary">
								{{
									formatMessage(messages.paymentMethodCardExpiry, {
										month: method.card.exp_month,
										year: method.card.exp_year,
									})
								}}
							</div>
							<div v-else-if="method.type === 'cashapp'" class="text-secondary">
								{{ typeof method.cashapp?.cashtag === 'string' ? method.cashapp.cashtag : '' }}
							</div>
							<div v-else-if="method.type === 'paypal'" class="text-secondary">
								{{ method.paypal?.payer_email }}
							</div>
						</div>
					</div>
					<TeleportOverflowMenu
						type="outlined"
						:label="formatMessage(commonMessages.moreOptionsButton)"
						:options="
							[
								{
									id: 'primary',
									label: formatMessage(messages.paymentMethodMakePrimary),
									action: () => editPaymentMethod(method.id),
								},
								{
									id: 'remove',
									label: formatMessage(commonMessages.deleteLabel),
									action: () => {
										removePaymentMethodId = method.id
										modalConfirm?.show()
									},
									tone: 'red' as const,
								},
							].slice(primaryPaymentMethodId === method.id ? 1 : 0, 2)
						"
					>
						<MoreVerticalIcon />
						<template #primary>
							<StarIcon />
							{{ formatMessage(messages.paymentMethodMakePrimary) }}
						</template>
						<template #edit>
							<EditIcon />
							{{ formatMessage(commonMessages.editButton) }}
						</template>
						<template #remove>
							<TrashIcon />
							{{ formatMessage(commonMessages.deleteLabel) }}
						</template>
					</TeleportOverflowMenu>
				</div>
			</div>
		</section>
		<section
			class="flex flex-col"
			aria-labelledby="upcoming-charges-heading"
			:aria-busy="isLoadingUpcomingCharges"
		>
			<div class="mb-4 flex flex-wrap items-center justify-between gap-3">
				<h2 id="upcoming-charges-heading" class="m-0 text-2xl font-semibold">
					{{ formatMessage(messages.upcomingChargesTitle) }}
				</h2>
				<NuxtLink
					class="mt-0 font-semibold text-contrast underline underline-offset-2 sm:my-auto"
					to="/settings/billing/charges"
				>
					{{ formatMessage(messages.viewAllCharges) }}
				</NuxtLink>
			</div>
			<div v-if="isLoadingUpcomingCharges" role="status" class="flex flex-col gap-3 md:gap-4">
				<span class="sr-only">{{ formatMessage(commonMessages.loadingLabel) }}</span>
				<div
					v-for="i in 2"
					:key="`upcoming-charge-skeleton-${i}`"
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
			<div v-else-if="hasUpcomingChargesError" class="text-secondary">
				{{ formatMessage(messages.loadError) }}
			</div>
			<div v-else-if="upcomingCharges.length" class="flex flex-col gap-3 md:gap-4">
				<BillingChargeRow v-for="charge in upcomingCharges" :key="charge.id" :charge="charge" />
			</div>
			<div v-else class="text-secondary">
				{{ formatMessage(messages.upcomingChargesNone) }}
			</div>
		</section>
	</div>
</template>

<script setup lang="ts">
import { getApiErrorMessage, type Labrinth } from '@modrinth/api-client'
import {
	ArrowBigUpDashIcon,
	CheckCircleIcon,
	EditIcon,
	ModrinthPlusIcon,
	MoreVerticalIcon,
	PlusIcon,
	RightArrowIcon,
	StarIcon,
	TrashIcon,
	UpdatedIcon,
	XIcon,
} from '@modrinth/assets'
import {
	AddPaymentMethodModal,
	BillingChargeRow,
	Button,
	commonMessages,
	ConfirmModal,
	CopyCode,
	defineMessages,
	getPaymentMethodIcon,
	hasAvailableWorldDownload,
	injectModrinthClient,
	injectNotificationManager,
	isWithinServerResubscribeWindow,
	paymentMethodMessages,
	PurchaseModal,
	ResubscribeModal,
	ServerListing,
	TeleportOverflowMenu,
	useDebugLogger,
	useFormatDateTime,
	useFormatPrice,
	useServerWorldDownload,
	useVIntl,
} from '@modrinth/ui'
import { calculateSavings, getCurrency } from '@modrinth/utils'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { useIntervalFn } from '@vueuse/core'
import { computed, ref, watch } from 'vue'

import ModrinthServersIcon from '~/components/brand/ModrinthServersIcon.vue'
import ServersUpgradeModalWrapper from '~/components/ui/servers/ServersUpgradeModalWrapper.vue'
type Subscription = Labrinth.Billing.Internal.UserSubscription
type Product = Labrinth.Billing.Internal.Product
type Interval = Labrinth.Billing.Internal.PriceDuration
type PyroSubscription = Subscription & {
	metadata: Extract<NonNullable<Subscription['metadata']>, { type: 'pyro' }>
}
type PyroProduct = Product & {
	metadata: Extract<Product['metadata'], { type: 'pyro' }>
}

const { addNotification, handleError } = injectNotificationManager()
const client = injectModrinthClient()
const { getWorldDownload } = useServerWorldDownload()
const debug = useDebugLogger('Billing')
definePageMeta({
	middleware: 'auth',
})

const auth = await useAuth()

useHead({
	script: [
		{
			src: 'https://js.stripe.com/v3/',
			defer: true,
			async: true,
		},
	],
})

const config = useRuntimeConfig()

const { formatMessage } = useVIntl()
const formatPriceValue = useFormatPrice()
const formatDateValue = useFormatDateTime({
	year: 'numeric',
	month: 'long',
	day: 'numeric',
})

function formatPrice(amount: number | null | undefined, currency: string | null | undefined) {
	return amount != null && Number.isFinite(amount) && currency
		? formatPriceValue(amount, currency)
		: ''
}

function formatDate(date: string | null | undefined) {
	return date && !Number.isNaN(new Date(date).getTime()) ? formatDateValue(date) : ''
}

function getPaymentMethodLabel(key: string) {
	const message = Object.hasOwn(paymentMethodMessages, key)
		? paymentMethodMessages[key as keyof typeof paymentMethodMessages]
		: paymentMethodMessages.unknown
	return formatMessage(message)
}

const deleteModalMessages = defineMessages({
	title: {
		id: 'settings.billing.modal.delete.title',
		defaultMessage: 'Are you sure you want to remove this payment method?',
	},
	description: {
		id: 'settings.billing.modal.delete.description',
		defaultMessage: 'This will remove this payment method forever (like really forever).',
	},
	action: {
		id: 'settings.billing.modal.delete.action',
		defaultMessage: 'Remove this payment method',
	},
})

const cancelModalMessages = defineMessages({
	title: {
		id: 'settings.billing.modal.cancel.title',
		defaultMessage: 'Are you sure you want to cancel your subscription?',
	},
	description: {
		id: 'settings.billing.modal.cancel.description',
		defaultMessage:
			'This will cancel your subscription. You will retain your perks until the end of the current billing cycle.',
	},
	action: {
		id: 'settings.billing.modal.cancel.action',
		defaultMessage: 'Cancel subscription',
	},
})

const messages = defineMessages({
	loadError: {
		id: 'settings.billing.load-error',
		defaultMessage: 'Some billing information could not be loaded.',
	},
	retry: { id: 'settings.billing.retry', defaultMessage: 'Try again' },
	subscriptionTitle: {
		id: 'settings.billing.subscription.title',
		defaultMessage: 'Subscriptions',
	},
	subscriptionDescription: {
		id: 'settings.billing.subscription.description',
		defaultMessage: 'Manage your Modrinth subscriptions.',
	},
	paymentMethodTitle: {
		id: 'settings.billing.payment_method.title',
		defaultMessage: 'Payment methods',
	},
	paymentMethodNone: {
		id: 'settings.billing.payment_method.none',
		defaultMessage: 'You have not added any payment methods.',
	},
	upcomingChargesTitle: {
		id: 'settings.billing.upcoming-charges.title',
		defaultMessage: 'Upcoming charges',
	},
	upcomingChargesNone: {
		id: 'settings.billing.upcoming-charges.none',
		defaultMessage: 'You have no upcoming charges.',
	},
	viewAllCharges: {
		id: 'settings.billing.charges.view-all',
		defaultMessage: 'View all charges',
	},
	paymentMethodAdd: {
		id: 'settings.billing.payment_method.action.add',
		defaultMessage: 'Add payment method',
	},
	paymentMethodPrimary: {
		id: 'settings.billing.payment_method.primary',
		defaultMessage: 'Primary',
	},
	paymentMethodMakePrimary: {
		id: 'settings.billing.payment_method.action.primary',
		defaultMessage: 'Make primary',
	},
	paymentMethodCardExpiry: {
		id: 'settings.billing.payment_method.card_expiry',
		defaultMessage: 'Expires {month}/{year}',
	},
	pyroSubscriptionTitle: {
		id: 'settings.billing.pyro_subscription.title',
		defaultMessage: 'Modrinth Server Subscriptions',
	},
	pyroSubscriptionDescription: {
		id: 'settings.billing.pyro_subscription.description',
		defaultMessage: 'Manage your Modrinth Server subscriptions.',
	},
	intervalMonth: {
		id: 'settings.billing.interval.month',
		defaultMessage: 'month',
	},
	intervalYear: {
		id: 'settings.billing.interval.year',
		defaultMessage: 'year',
	},
	intervalQuarter: {
		id: 'settings.billing.interval.quarter',
		defaultMessage: 'quarter',
	},
	pricePerInterval: {
		id: 'settings.billing.price.per-interval',
		defaultMessage: '{price} / {interval}',
	},
	includesTax: {
		id: 'settings.billing.price.includes-tax',
		defaultMessage: 'Includes {amount} tax',
	},
	nextLabel: {
		id: 'settings.billing.next',
		defaultMessage: 'Next:',
	},
	midasStatusOpen: {
		id: 'settings.billing.midas.status.open',
		defaultMessage: "You're currently subscribed to:",
	},
	midasStatusProcessing: {
		id: 'settings.billing.midas.status.processing',
		defaultMessage:
			'Your payment is being processed. Perks will activate once payment is complete.',
	},
	midasStatusCancelledLine1: {
		id: 'settings.billing.midas.status.cancelled.line1',
		defaultMessage: "You've cancelled your subscription.",
	},
	midasStatusCancelledLine2: {
		id: 'settings.billing.midas.status.cancelled.line2',
		defaultMessage: 'You will retain your perks until the end of the current billing cycle.',
	},
	midasStatusFailed: {
		id: 'settings.billing.midas.status.failed',
		defaultMessage: 'Your subscription payment failed. Please update your payment method.',
	},
	midasUpsell: {
		id: 'settings.billing.midas.upsell',
		defaultMessage: 'Become a subscriber to Modrinth Plus!',
	},
	midasBenefitsTitle: {
		id: 'settings.billing.midas.benefits.title',
		defaultMessage: 'Benefits',
	},
	midasBenefitAdFree: {
		id: 'settings.billing.midas.benefits.ad-free',
		defaultMessage: 'Ad-free browsing on modrinth.com and Modrinth App',
	},
	midasBenefitBadge: {
		id: 'settings.billing.midas.benefits.badge',
		defaultMessage: 'Modrinth+ badge on your profile',
	},
	midasBenefitSupport: {
		id: 'settings.billing.midas.benefits.support',
		defaultMessage: 'Support Modrinth and creators directly',
	},

	sinceDate: {
		id: 'settings.billing.since',
		defaultMessage: 'Since {date}',
	},
	renewsDate: {
		id: 'settings.billing.renews',
		defaultMessage: 'Renews {date}',
	},
	expiresDate: {
		id: 'settings.billing.expires',
		defaultMessage: 'Expires {date}',
	},
	switchesToBillingOn: {
		id: 'settings.billing.switches-to-billing-on',
		defaultMessage:
			'Switches to {interval, select, monthly {monthly} yearly {yearly} other {{interval}}} billing on {date}',
	},
	orYearlySave: {
		id: 'settings.billing.or-yearly-save',
		defaultMessage: 'Or {price} / year (save {percent}%)!',
	},
	updateMethod: {
		id: 'settings.billing.update-method',
		defaultMessage: 'Update method',
	},

	resubscribe: {
		id: 'settings.billing.resubscribe',
		defaultMessage: 'Resubscribe',
	},
	subscribe: {
		id: 'settings.billing.subscribe',
		defaultMessage: 'Subscribe',
	},
	upgrade: {
		id: 'settings.billing.upgrade',
		defaultMessage: 'Upgrade',
	},
	inactive: {
		id: 'settings.billing.pyro.inactive',
		defaultMessage: 'Inactive',
	},
	pyroLinkedServerNotFound: {
		id: 'settings.billing.pyro.linked-server.not-found',
		defaultMessage:
			"A linked server couldn't be found for this subscription. There are a few possible explanations for this. If you just purchased your server, this is normal. It could take up to an hour for your server to be provisioned. Otherwise, if you purchased this server a while ago, it has likely since been suspended. If this is not what you were expecting, please contact Modrinth Support with the following information:",
	},
	pyroServerIdLabel: {
		id: 'settings.billing.pyro.linked-server.server-id',
		defaultMessage: 'Server ID: {id}',
	},
	pyroStripeIdLabel: {
		id: 'settings.billing.pyro.linked-server.stripe-id',
		defaultMessage: 'Stripe ID: {id}',
	},
	planTitle: {
		id: 'settings.billing.plan.title',
		defaultMessage: '{size} Plan',
	},
	pyroCpuLine: {
		id: 'settings.billing.pyro.cpu',
		defaultMessage: '{shared} Shared CPUs (Bursts up to {bursts} CPUs)',
	},
	pyroRamLine: {
		id: 'settings.billing.pyro.ram',
		defaultMessage: '{gb} GB RAM',
	},
	pyroSwapLine: {
		id: 'settings.billing.pyro.swap',
		defaultMessage: '{gb} GB Swap',
	},
	pyroStorageLine: {
		id: 'settings.billing.pyro.storage',
		defaultMessage: '{gb} GB SSD',
	},
	pyroStatusProcessing: {
		id: 'settings.billing.pyro.status.processing',
		defaultMessage:
			'Your payment is being processed. Your server will activate once payment is complete.',
	},
	pyroStatusFailed: {
		id: 'settings.billing.pyro.status.failed',
		defaultMessage:
			'Your subscription payment failed. Please update your payment method, then resubscribe.',
	},
	pyroResubscribeRequestSubmittedTitle: {
		id: 'settings.billing.pyro.resubscribe.request-submitted.title',
		defaultMessage: 'Resubscription request submitted',
	},
	pyroResubscribeRequestSubmittedText: {
		id: 'settings.billing.pyro.resubscribe.request-submitted.text',
		defaultMessage:
			'If the server is currently cancelled, it may take 10-15 minutes to set up the server.',
	},
	pyroResubscribeSuccessText: {
		id: 'settings.billing.pyro.resubscribe.success.text',
		defaultMessage: 'Server subscription resubscribed successfully',
	},
	pyroResubscribeErrorTitle: {
		id: 'settings.billing.pyro.resubscribe.error.title',
		defaultMessage: 'Error resubscribing',
	},
	pyroResubscribeErrorText: {
		id: 'settings.billing.pyro.resubscribe.error.text',
		defaultMessage: 'An error occurred while resubscribing to your Modrinth server.',
	},
})

function getIntervalNounLabel(interval: Interval | null | undefined) {
	return interval === 'yearly'
		? formatMessage(messages.intervalYear)
		: interval === 'quarterly'
			? formatMessage(messages.intervalQuarter)
			: formatMessage(messages.intervalMonth)
}

const queryClient = useQueryClient()

const paymentMethodsQuery = useQuery({
	queryKey: ['billing', 'payment_methods'],
	queryFn: async () => (await client.labrinth.billing_internal.getPaymentMethods()) ?? [],
})
const paymentMethods = computed(() => paymentMethodsQuery.data.value ?? [])
const chargesQuery = useQuery({
	queryKey: ['billing', 'payments'],
	queryFn: () => client.labrinth.billing_internal.getPayments(),
})
const charges = chargesQuery.data
const customerQuery = useQuery({
	queryKey: ['billing', 'customer'],
	queryFn: () => client.labrinth.billing_internal.getCustomer(),
})
const customer = customerQuery.data
const subscriptionsQuery = useQuery({
	queryKey: ['billing', 'subscriptions'],
	queryFn: () => client.labrinth.billing_internal.getSubscriptions(),
})
const subscriptions = subscriptionsQuery.data
const productsQuery = useQuery({
	queryKey: ['billing', 'products'],
	queryFn: () => client.labrinth.billing_internal.getProducts(),
})
const productsData = productsQuery.data
const upcomingChargesQueries = [chargesQuery, subscriptionsQuery, productsQuery]
const isLoadingUpcomingCharges = computed(() =>
	upcomingChargesQueries.some((query) => query.isPending.value),
)
const hasUpcomingChargesError = computed(() =>
	upcomingChargesQueries.some((query) => query.isError.value),
)
const upcomingCharges = computed(() => {
	const subscriptionsById = new Map(
		subscriptions.value?.map((subscription) => [subscription.id, subscription]),
	)
	return (charges.value ?? [])
		.filter((charge) => charge.status === 'open')
		.map((charge) => {
			const product = productsData.value?.find((product) =>
				product.prices.some((price) => price.id === charge.price_id),
			)
			const subscription = charge.subscription_id
				? subscriptionsById.get(charge.subscription_id)
				: undefined
			const productType = product?.metadata.type ?? subscription?.metadata?.type
			return { ...charge, productType }
		})
		.sort((a, b) => new Date(a.due).getTime() - new Date(b.due).getTime())
})
const serversQuery = useQuery({
	queryKey: ['servers'],
	queryFn: () => client.archon.servers_v0.list(),
})
const serversData = serversQuery.data

const serverFullListQuery = useQuery({
	queryKey: ['servers', 'v1'],
	queryFn: () => client.archon.servers_v1.list(),
})
const serverFullList = serverFullListQuery.data

const regionsQuery = useQuery({
	queryKey: ['servers', 'regions'],
	queryFn: () => client.archon.servers_v1.getRegions(),
})
const regions = regionsQuery.data
const isLoadingSubscriptions = computed(() =>
	[subscriptionsQuery, chargesQuery, productsQuery, serversQuery].some(
		(query) => query.isPending.value,
	),
)
const isLoadingPaymentMethods = computed(
	() => paymentMethodsQuery.isPending.value || customerQuery.isPending.value,
)
const queries = [
	paymentMethodsQuery,
	chargesQuery,
	customerQuery,
	subscriptionsQuery,
	productsQuery,
	serversQuery,
	serverFullListQuery,
	regionsQuery,
]
const queryErrors = computed(() =>
	queries.flatMap((query) => (query.error.value ? [query.error.value] : [])),
)
const isFetching = computed(() => queries.some((query) => query.isFetching.value))

async function retryFailedQueries() {
	await Promise.all(queries.filter((query) => query.isError.value).map((query) => query.refetch()))
}

const midasProduct = computed(() => productsData.value?.find((x) => x.metadata.type === 'midas'))
const midasSubscription = computed(() =>
	subscriptions.value?.find(
		(x) =>
			x.status === 'provisioned' && midasProduct.value?.prices?.find((y) => y.id === x.price_id),
	),
)
const midasSubscriptionPrice = computed(() =>
	midasSubscription.value
		? midasProduct.value?.prices?.find((x) => x.id === midasSubscription.value?.price_id)
		: null,
)
const midasCharge = computed(() =>
	midasSubscription.value
		? charges.value?.find((x) => x.subscription_id === midasSubscription.value?.id)
		: null,
)

const pyroSubscriptions = computed(() => {
	const pyroSubs =
		subscriptions.value?.filter((s): s is PyroSubscription => s.metadata?.type === 'pyro') ?? []
	const servers = serversData.value?.servers || []

	return pyroSubs
		.map((subscription) => {
			const server = servers.find((s) => s.server_id === subscription.metadata.id)
			const charge = getPyroCharge(subscription)

			return {
				...subscription,
				isInactive:
					(server?.status === 'suspended' && server.suspension_reason !== 'upgrading') ||
					(chargesQuery.isSuccess.value &&
						subscription.status === 'unprovisioned' &&
						charge?.status !== 'open' &&
						charge?.status !== 'processing'),
				isProvisioning:
					subscription.status === 'unprovisioned' &&
					(charge?.status === 'processing' || charge?.status === 'open'),
				serverInfo: server ?? null,
			}
		})
		.filter((subscription) => {
			if (
				subscription.serverInfo?.status !== 'suspended' ||
				subscription.serverInfo?.suspension_reason !== 'cancelled'
			)
				return true
			const cancellationDate = getCancellationDate(subscription)
			if (!cancellationDate || !serverFullList.value) return true
			return (
				isWithinServerResubscribeWindow(cancellationDate) ||
				hasAvailableWorldDownload(subscription.serverInfo.server_id, serverFullList.value)
			)
		})
})

const midasPurchaseModal = ref<InstanceType<typeof PurchaseModal> | null>(null)
const pyroResubscribeModal = ref<InstanceType<typeof ResubscribeModal> | null>(null)
const country = useUserCountry()
const price = computed(() => getProductPrice(midasProduct.value, 'monthly'))
const monthlyPrice = computed(() => getIntervalPrice(price.value, 'monthly'))
const yearlyPrice = computed(() => getIntervalPrice(price.value, 'yearly'))

const primaryPaymentMethodId = computed(() => {
	if (customer.value?.invoice_settings?.default_payment_method) {
		const method = customer.value.invoice_settings.default_payment_method
		return typeof method === 'string' ? method : method.id
	} else if (paymentMethods.value?.length === 1) {
		return paymentMethods.value[0].id
	} else {
		return null
	}
})

const addPaymentMethodModal = ref<InstanceType<typeof AddPaymentMethodModal> | null>(null)

function addPaymentMethod() {
	void addPaymentMethodModal.value?.show(paymentMethods.value)
}

async function createSetupIntent() {
	return await client.labrinth.billing_internal.addPaymentMethodFlow()
}

const removePaymentMethodId = ref<string | null>(null)
const modalConfirm = ref<InstanceType<typeof ConfirmModal> | null>(null)

const { mutate: editSubscription, isPending: updatingSubscription } = useMutation({
	mutationFn: ({
		id,
		...edit
	}: Labrinth.Billing.Internal.EditSubscriptionRequest & { id: string }) =>
		client.labrinth.billing_internal.editSubscription(id, edit),
	onSuccess: () => refresh(),
	onError: handleError,
})

const { mutate: editPaymentMethod } = useMutation({
	mutationFn: (id: string) =>
		client.labrinth.billing_internal.editPaymentMethod(id, { primary: true }),
	onSuccess: () => refresh(),
	onError: handleError,
})

const { mutate: removePaymentMethod } = useMutation({
	mutationFn: () => {
		if (!removePaymentMethodId.value) throw new Error('No payment method selected')
		return client.labrinth.billing_internal.removePaymentMethod(removePaymentMethodId.value)
	},
	onSuccess: () => refresh(),
	onError: handleError,
})

const cancelSubscriptionId = ref<string | null>(null)
function cancelSubscription(id: string | null | undefined, cancelled: boolean) {
	if (id) editSubscription({ id, cancelled })
}

function getPyroProduct(subscription: Subscription): PyroProduct | undefined {
	return productsData.value?.find(
		(p): p is PyroProduct =>
			p.metadata.type === 'pyro' && p.prices.some((x) => x.id === subscription.price_id),
	)
}

const getProductFromPriceId = (priceId: string): PyroProduct | undefined => {
	return productsData.value?.find(
		(p): p is PyroProduct => p.metadata.type === 'pyro' && p.prices.some((x) => x.id === priceId),
	)
}

function getPyroCharge(subscription: Subscription) {
	if (!subscription || !charges.value) return null
	return charges.value.find(
		(charge) => charge.subscription_id === subscription.id && charge.status !== 'succeeded',
	)
}

function hasPendingPyroChange(subscription: Subscription) {
	const charge = getPyroCharge(subscription)
	return (
		charge?.status === 'open' &&
		((charge.price_id && charge.price_id !== subscription.price_id) ||
			(charge.subscription_interval && charge.subscription_interval !== subscription.interval))
	)
}

function getPyroSubscriptionTotal(subscription: Subscription) {
	const productPrice = getProductPrice(getPyroProduct(subscription), subscription.interval)
	const subtotal = getIntervalPrice(productPrice, subscription.interval)
	if (subtotal == null) return subtotal

	return (
		subtotal + (hasPendingPyroChange(subscription) ? 0 : (subscription.next_charge_tax_amount ?? 0))
	)
}

function getPyroSubscriptionCurrency(subscription: Subscription) {
	return (
		getPyroCharge(subscription)?.currency_code ??
		getProductPrice(getPyroProduct(subscription), subscription.interval)?.currency_code
	)
}

function getPyroNextChargeTotal(subscription: Subscription) {
	const charge = getPyroCharge(subscription)
	if (!charge) return 0

	return charge.amount + (subscription.next_charge_tax_amount ?? 0)
}

function getCancellationDate(subscription: Subscription) {
	const charge = getPyroCharge(subscription)
	if (!charge) return null
	if (charge.status === 'cancelled') return charge.due
	return null
}

function canResubscribe(subscription: Subscription) {
	const charge = getPyroCharge(subscription)
	if (!charge) return false
	if (charge.status === 'failed') return true
	return charge.status === 'cancelled' && isWithinServerResubscribeWindow(charge.due)
}

const getProductSize = (product: PyroProduct | null | undefined) => {
	if (!product || !product.metadata) return formatMessage(commonMessages.planUnknownLabel)
	const ramSize = product.metadata.ram
	if (ramSize === 4096) return formatMessage(commonMessages.planSmallLabel)
	if (ramSize === 6144) return formatMessage(commonMessages.planMediumLabel)
	if (ramSize === 8192) return formatMessage(commonMessages.planLargeLabel)
	return formatMessage(commonMessages.planCustomLabel)
}

function getIntervalPrice(
	price: Labrinth.Billing.Internal.ProductPrice | null | undefined,
	interval: Interval,
) {
	return price?.prices.type === 'recurring' ? price.prices.intervals[interval] : undefined
}

function getProductPrice(product: Product | null | undefined, interval: Interval) {
	const prices = product?.prices.filter((p) => getIntervalPrice(p, interval) != null) ?? []
	return (
		prices.find((p) => p.currency_code === getCurrency(country.value)) ??
		prices.find((p) => p.currency_code === 'USD') ??
		prices[0]
	)
}

const getPlanChangeVerb = (currentProduct: PyroProduct | undefined, nextProduct: PyroProduct) => {
	const curRam = currentProduct?.metadata?.ram ?? 0
	const nextRam = nextProduct?.metadata?.ram ?? 0

	return nextRam < curRam ? 'downgrade' : 'upgrade'
}

const modalCancel = ref<InstanceType<typeof ConfirmModal> | null>(null)

const upgradeModal = ref<InstanceType<typeof ServersUpgradeModalWrapper> | null>(null)
const showPyroUpgradeModal = (subscription: PyroSubscription) => {
	upgradeModal.value?.open(subscription?.metadata?.id)
}

const CHARGE_POLL_INTERVAL_MS = 20_000

const hasProvisioningSubscription = computed(() =>
	pyroSubscriptions.value.some((s) => s.isProvisioning),
)

const { pause: pauseChargePoll, resume: resumeChargePoll } = useIntervalFn(
	() => {
		queryClient.invalidateQueries({ queryKey: ['billing', 'payments'] })
		queryClient.invalidateQueries({ queryKey: ['billing', 'subscriptions'] })
	},
	CHARGE_POLL_INTERVAL_MS,
	{ immediate: false },
)

watch(
	hasProvisioningSubscription,
	(isProvisioning) => {
		if (isProvisioning) {
			resumeChargePoll()
		} else {
			pauseChargePoll()
		}
	},
	{ immediate: true },
)

const { mutate: resubscribePyro } = useMutation({
	mutationFn: ({ subscriptionId }: { subscriptionId: string; wasSuspended: boolean }) =>
		client.labrinth.billing_internal.editSubscription(subscriptionId, {
			cancelled: false,
		}),
	onSuccess: async (_data, { wasSuspended }) => {
		await refresh()
		if (wasSuspended) {
			addNotification({
				title: formatMessage(messages.pyroResubscribeRequestSubmittedTitle),
				text: formatMessage(messages.pyroResubscribeRequestSubmittedText),
				type: 'success',
			})
		} else {
			addNotification({
				title: formatMessage(commonMessages.successLabel),
				text: formatMessage(messages.pyroResubscribeSuccessText),
				type: 'success',
			})
		}
	},
	onError: () => {
		addNotification({
			title: formatMessage(messages.pyroResubscribeErrorTitle),
			text: formatMessage(messages.pyroResubscribeErrorText),
			type: 'error',
		})
	},
})

function openPyroResubscribeModal(subscription: (typeof pyroSubscriptions.value)[number]) {
	const charge = getPyroCharge(subscription)

	pyroResubscribeModal.value?.show({
		subscriptionId: subscription?.id ?? '',
		wasSuspended: charge?.due ? new Date(charge.due).getTime() < Date.now() : false,
		serverName: subscription?.serverInfo?.name ?? 'this server',
		plan: getPyroProduct(subscription),
		regionShortcode: subscription.metadata.region ?? undefined,
	})
}

function handlePyroResubscribeConfirm(payload: { subscriptionId: string; wasSuspended: boolean }) {
	resubscribePyro(payload)
}

const refresh = async () => {
	await Promise.all([
		queryClient.invalidateQueries({ queryKey: ['billing'] }),
		queryClient.invalidateQueries({ queryKey: ['servers'] }),
	])
}

function showCancellationSurvey(subscription: PyroSubscription) {
	if (!subscription) {
		console.warn('No survey notice to open')
		return
	}

	const product = getPyroProduct(subscription)
	const priceObj = product?.prices?.find((x) => x.id === subscription.price_id)
	const price = getIntervalPrice(priceObj, subscription.interval)
	const currency = priceObj?.currency_code

	const popupOptions = {
		layout: 'modal',
		width: 700,
		autoClose: 2000,
		hideTitle: true,
		hiddenFields: {
			username: auth.value?.user?.username,
			user_id: auth.value?.user?.id,
			user_email: auth.value?.user?.email,
			subscription_id: subscription.id,
			price_id: subscription.price_id,
			interval: subscription.interval,
			started: subscription.created,
			plan_ram: product ? product.metadata.ram / 1024 : undefined,
			plan_cpu: product?.metadata.cpu,
			price: price ? `${price / 100}` : 'unknown',
			currency: currency ?? 'unknown',
		},
		onOpen: () => debug(`Opened cancellation survey for: ${subscription.id}`),
		onClose: () => debug(`Closed cancellation survey for: ${subscription.id}`),
		onSubmit: (payload: unknown) => {
			debug('Form submitted, cancelling server.', payload)
			cancelSubscription(subscription.id, true)
		},
	}

	const formId = 'mOr7lM'

	const tally = (
		window as Window & {
			Tally?: { openPopup: (id: string, options: typeof popupOptions) => void }
		}
	).Tally
	try {
		if (tally?.openPopup) {
			debug(`Opening Tally popup for servers subscription ${subscription.id} (form ID: ${formId})`)
			tally.openPopup(formId, popupOptions)
		} else {
			console.warn('Tally script not yet loaded')
			cancelSubscription(subscription.id, true)
		}
	} catch (e) {
		console.error('Error opening Tally popup:', e)
	}
}

useHead({
	script: [
		{
			src: 'https://tally.so/widgets/embed.js',
			defer: true,
		},
	],
})

const getPendingChange = (subscription: Subscription) => {
	const charge = getPyroCharge(subscription)
	if (!charge || charge.status !== 'open') return null

	const nextProduct = getProductFromPriceId(charge.price_id)
	if (!nextProduct || charge.price_id === subscription.price_id) {
		// Not a plan change, but interval could change
		if (charge.subscription_interval && charge.subscription_interval !== subscription.interval) {
			return {
				planSize: getProductSize(getPyroProduct(subscription)),
				cpu: (getPyroProduct(subscription)?.metadata.cpu ?? 0) / 2,
				cpuBurst: getPyroProduct(subscription)?.metadata.cpu ?? 0,
				ramGb: (getPyroProduct(subscription)?.metadata?.ram || 0) / 1024,
				swapGb: (getPyroProduct(subscription)?.metadata?.swap || 0) / 1024 || undefined,
				storageGb: (getPyroProduct(subscription)?.metadata?.storage || 0) / 1024 || undefined,
				date: charge.due,
				intervalChange: charge.subscription_interval,
				verb: 'Switches',
			}
		}
		return null
	}

	const curProduct = getPyroProduct(subscription)
	const verb = getPlanChangeVerb(curProduct, nextProduct)
	const cpu = nextProduct?.metadata?.cpu ?? 0
	const ram = nextProduct?.metadata?.ram ?? 0
	const swap = nextProduct?.metadata?.swap ?? 0
	const storage = nextProduct?.metadata?.storage ?? 0

	return {
		planSize: getProductSize(nextProduct),
		cpu: cpu / 2,
		cpuBurst: cpu,
		ramGb: ram / 1024,
		swapGb: swap ? swap / 1024 : undefined,
		storageGb: storage ? storage / 1024 : undefined,
		date: charge.due,
		intervalChange:
			charge.subscription_interval && charge.subscription_interval !== subscription.interval
				? charge.subscription_interval
				: null,
		verb,
	}
}
</script>
