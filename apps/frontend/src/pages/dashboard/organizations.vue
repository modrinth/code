<template>
	<div>
		<OrganizationCreateModal ref="createOrgModal" />
		<section class="universal-card">
			<div class="mb-3 flex flex-row flex-wrap items-center gap-2 [&>*]:shrink-0">
				<h2 class="m-0 grow text-2xl">{{ formatMessage(messages.organizationsTitle) }}</h2>
				<div class="input-group">
					<Button type="colored" color="brand" @click="openCreateOrgModal">
						<PlusIcon aria-hidden="true" />
						{{ formatMessage(messages.createOrganization) }}
					</Button>
				</div>
			</div>
			<template v-if="orgs?.length > 0">
				<div class="orgs-grid">
					<ButtonLink
						v-for="org in sortedOrgs"
						:key="org.id"
						type="quiet"
						interaction="none"
						:to="`/organization/${org.slug}`"
						class="universal-card recessed org !h-auto !w-full !shrink !items-stretch !justify-start !whitespace-normal !p-[var(--spacing-card-bg)]"
						:class="{ 'is-disabled': onlyAcceptedMembers(org.members).length === 0 }"
					>
						<Avatar :src="org.icon_url" :alt="org.name" class="icon" />
						<div class="details">
							<div class="title">
								{{ org.name }}
							</div>
							<div class="description">
								{{ org.description }}
							</div>
							<span class="stat-bar">
								<div class="stats">
									<UsersIcon aria-hidden="true" />
									<span>
										{{
											formatMessage(messages.memberCount, {
												count: onlyAcceptedMembers(org.members).length,
											})
										}}
									</span>
								</div>
							</span>
						</div>
					</ButtonLink>
				</div>
			</template>
			<template v-else> {{ formatMessage(messages.makeOrganization) }} </template>
		</section>
	</div>
</template>

<script setup>
import { PlusIcon, UsersIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	ButtonLink,
	defineMessages,
	injectModrinthClient,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import OrganizationCreateModal from '~/components/ui/create/OrganizationCreateModal.vue'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	organizationsTitle: {
		id: 'dashboard.organizations.title',
		defaultMessage: 'Organizations',
	},
	createOrganization: {
		id: 'dashboard.organizations.button.create',
		defaultMessage: 'Create organization',
	},
	memberCount: {
		id: 'dashboard.organizations.member-count',
		defaultMessage: '{count} {count, plural, one {member} other {members}}',
	},
	makeOrganization: {
		id: 'dashboard.organizations.empty.cta',
		defaultMessage: 'Make an organization!',
	},
	fetchOrganizationsFailed: {
		id: 'dashboard.organizations.error.fetch',
		defaultMessage: 'Failed to fetch organizations',
	},
})

const createOrgModal = ref(null)

const auth = await useAuth()
const client = injectModrinthClient()
const uid = computed(() => auth.value.user?.id || null)

const { data: orgs, error } = useQuery({
	queryKey: computed(() => ['user', uid.value, 'organizations']),
	queryFn: () => client.labrinth.users_v2.getOrganizations(uid.value),
	enabled: computed(() => !!uid.value),
})

const sortedOrgs = computed(() =>
	orgs.value ? [...orgs.value].sort((a, b) => a.name.localeCompare(b.name)) : [],
)

const onlyAcceptedMembers = (members) => members.filter((member) => member?.accepted)

if (error.value) {
	createError({
		statusCode: 500,
		message: formatMessage(messages.fetchOrganizationsFailed),
	})
}

const openCreateOrgModal = (event) => {
	createOrgModal.value?.show(event)
}
</script>

<style scoped>
.project-meta-item {
	display: flex;
	flex-direction: column;
	justify-content: flex-start;
	padding: var(--spacing-card-sm);

	.project-title {
		margin-bottom: var(--spacing-card-sm);
	}
}

.orgs-grid {
	display: grid;
	grid-template-columns: repeat(2, 1fr);

	@media screen and (max-width: 750px) {
		grid-template-columns: repeat(1, 1fr);
	}

	gap: var(--gap-md);

	.org {
		display: grid;
		grid-template-columns: max-content 1fr;
		gap: var(--gap-md);
		margin-bottom: 0;

		.icon {
			width: 100% !important;
			height: min(6rem, 20vw) !important;
			max-width: unset !important;
			max-height: unset !important;
			aspect-ratio: 1 / 1;
			object-fit: cover;
		}

		.details {
			display: flex;
			flex-direction: column;
			gap: var(--gap-sm);

			.title {
				color: var(--color-contrast);
				font-weight: 600;
				font-size: var(--font-size-md);
			}

			.description {
				color: var(--color-secondary);
				font-size: var(--font-size-sm);
			}

			.stat-bar {
				display: flex;
				align-items: center;
				gap: var(--gap-md);
				margin-top: auto;
			}

			.stats {
				display: flex;
				align-items: center;
				gap: var(--gap-xs);

				svg {
					color: var(--color-secondary);
				}
			}
		}
	}
}

.grid-table {
	display: grid;
	grid-template-columns:
		min-content min-content minmax(min-content, 2fr)
		minmax(min-content, 1fr) minmax(min-content, 1fr) min-content;
	border-radius: var(--size-rounded-sm);
	overflow: hidden;
	margin-top: var(--spacing-card-md);

	.grid-table__row {
		display: contents;

		> div {
			display: flex;
			flex-direction: column;
			justify-content: center;
			height: 100%;
			padding: var(--spacing-card-sm);

			/* Left edge of table */
			&:first-child {
				padding-left: var(--spacing-card-bg);
			}

			/* Right edge of table */
			&:last-child {
				padding-right: var(--spacing-card-bg);
			}
		}

		&:nth-child(2n + 1) > div {
			background-color: var(--color-table-alternate-row);
		}

		&.grid-table__header > div {
			background-color: var(--color-bg);
			font-weight: bold;
			color: var(--color-text-dark);
			padding-top: var(--spacing-card-bg);
			padding-bottom: var(--spacing-card-bg);
		}
	}
}

.hover-link:hover {
	text-decoration: underline;
}
</style>
