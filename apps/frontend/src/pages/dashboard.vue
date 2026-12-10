<template>
	<div class="normal-page no-sidebar !mt-8">
		<SidebarPageLayout class="normal-page__content">
			<template #sidebar>
				<NavStack
					:items="[
						{ type: 'heading', label: formatMessage(messages.dashboard) },
						{ link: '/dashboard', label: formatMessage(messages.overview), icon: DashboardIcon },
						{
							link: '/dashboard/notifications',
							label: formatMessage(messages.notifications),
							icon: NotificationsIcon,
						},
						{
							link: '/dashboard/reports',
							label: formatMessage(messages.activeReports),
							icon: ReportIcon,
						},
						{
							link: '/dashboard/collections',
							label: formatMessage(commonMessages.collectionsLabel),
							icon: LibraryIcon,
						},
						{ type: 'heading', label: formatMessage(messages.creators) },
						{
							link: '/dashboard/projects',
							label: formatMessage(messages.projects),
							icon: ListIcon,
						},
						{
							link: '/dashboard/organizations',
							label: formatMessage(messages.organizations),
							icon: OrganizationIcon,
						},
						{
							link: '/dashboard/analytics',
							label: formatMessage(messages.analytics),
							icon: ChartIcon,
						},
						{
							link: '/dashboard/revenue',
							label: formatMessage(messages.revenue),
							icon: CurrencyIcon,
							matchNested: true,
						},
					]"
				/>
			</template>
			<Admonition
				v-if="showDiscordRoleBanner"
				class="mb-3"
				type="info"
				:header="formatMessage(messages.discordRoleBannerTitle)"
				show-actions-underneath
				dismissible
				@dismiss="dismissDiscordRoleBanner"
			>
				<div class="text-primary">
					{{
						formatMessage(messages.discordRoleBannerBody, {
							roles: eligibleDiscordRolesLabel,
							count: eligibleDiscordRoles.length,
						})
					}}
				</div>
				<template #actions>
					<ButtonLink type="colored" color="blue" to="/discord/link" class="w-fit !px-4">
						<ExternalIcon />
						{{ formatMessage(messages.discordRoleBannerCta) }}
					</ButtonLink>
				</template>
			</Admonition>
			<NuxtPage :route="route" />
		</SidebarPageLayout>
	</div>
</template>
<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	BellIcon as NotificationsIcon,
	ChartIcon,
	CurrencyIcon,
	DashboardIcon,
	ExternalIcon,
	LibraryIcon,
	ListIcon,
	OrganizationIcon,
	ReportIcon,
} from '@modrinth/assets'
import {
	Admonition,
	ButtonLink,
	commonMessages,
	defineMessages,
	injectModrinthClient,
	injectUserPreferences,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { useLocalStorage } from '@vueuse/core'

import NavStack from '~/components/ui/NavStack.vue'
import SidebarPageLayout from '~/components/ui/SidebarPageLayout.vue'

const auth = (await useAuth()) as Ref<{ user: Labrinth.Users.v3.User | null }>
const client = injectModrinthClient()
const { preferences, updatePreferences } = injectUserPreferences()
const legacyDismissedDiscordRoleBannerUsers = useLocalStorage<string[]>(
	'dashboard-discord-role-banner-dismissed-users',
	[],
)

const { formatMessage } = useVIntl()

const messages = defineMessages({
	dashboard: {
		id: 'dashboard.sidebar.label.dashboard',
		defaultMessage: 'Dashboard',
	},
	overview: {
		id: 'dashboard.sidebar.label.overview',
		defaultMessage: 'Overview',
	},
	notifications: {
		id: 'dashboard.sidebar.label.notifications',
		defaultMessage: 'Notifications',
	},
	activeReports: {
		id: 'dashboard.sidebar.label.activeReports',
		defaultMessage: 'Active reports',
	},
	creators: {
		id: 'dashboard.sidebar.label.creators',
		defaultMessage: 'Creators',
	},
	projects: {
		id: 'dashboard.sidebar.label.projects',
		defaultMessage: 'Projects',
	},
	organizations: {
		id: 'dashboard.sidebar.label.organizations',
		defaultMessage: 'Organizations',
	},
	analytics: {
		id: 'dashboard.sidebar.label.analytics',
		defaultMessage: 'Analytics',
	},
	revenue: {
		id: 'dashboard.sidebar.label.revenue',
		defaultMessage: 'Revenue',
	},
	discordRoleBannerTitle: {
		id: 'dashboard.discord-roles.banner.title',
		defaultMessage: 'Claim your Discord roles',
	},
	discordRoleBannerBody: {
		id: 'dashboard.discord-roles.banner.body',
		defaultMessage:
			"You're eligible for the {roles} {count, plural, one {role} other {roles}} on Discord. Link your Discord account through Modrinth and we'll sync {count, plural, one {it} other {them}} automatically.",
	},
	discordRoleBannerCta: {
		id: 'dashboard.discord-roles.banner.cta',
		defaultMessage: 'Link Discord',
	},
	discordRolePride: {
		id: 'dashboard.discord-roles.role.pride',
		defaultMessage: 'Pride 2026',
	},
	discordRoleCreator: {
		id: 'dashboard.discord-roles.role.creator',
		defaultMessage: 'Creator',
	},
	discordRoleBigCreator: {
		id: 'dashboard.discord-roles.role.big-creator',
		defaultMessage: '1M+ Downloads',
	},
})

definePageMeta({
	middleware: 'auth',
})

useSeoMeta({
	robots: 'noindex',
})

const route = useNativeRoute()

const hasDismissedDiscordRoleBanner = computed(
	() => preferences.value?.dismissals?.discord_role_banner,
)
const hasLegacyDiscordRoleBannerDismissal = computed(() =>
	legacyDismissedDiscordRoleBannerUsers.value.includes(auth.value.user?.id ?? ''),
)
const canShowDiscordRoleBanner = computed(
	() => hasDismissedDiscordRoleBanner.value === false && !hasLegacyDiscordRoleBannerDismissal.value,
)

const { data: projects } = useQuery({
	queryKey: computed(() => ['dashboard-discord-role-eligibility', auth.value.user?.id, 'projects']),
	queryFn: () => {
		const userId = auth.value.user?.id
		if (!userId) return []

		return client.labrinth.users_v3.getProjects(userId)
	},
	enabled: computed(() => !!auth.value.user?.id && canShowDiscordRoleBanner.value),
})

const totalPublicProjectDownloads = computed(() =>
	(projects.value ?? [])
		.filter((project) => project.visibility === 'public' && project.review_outcome === 'approved')
		.reduce((total, project) => total + (project.downloads ?? 0), 0),
)

const eligibleDiscordRoles = computed(() => {
	const roles = []

	if (auth.value.user?.campaigns?.pride_26?.has_badge === true) {
		roles.push(formatMessage(messages.discordRolePride))
	}

	if (totalPublicProjectDownloads.value > 20_000) {
		roles.push(formatMessage(messages.discordRoleCreator))
	}

	if (totalPublicProjectDownloads.value >= 1_000_000) {
		roles.push(formatMessage(messages.discordRoleBigCreator))
	}

	return roles
})

const roleListFormatter = new Intl.ListFormat(undefined, {
	style: 'long',
	type: 'conjunction',
})

const eligibleDiscordRolesLabel = computed(() =>
	roleListFormatter.format(eligibleDiscordRoles.value),
)

const showDiscordRoleBanner = computed(
	() => canShowDiscordRoleBanner.value && eligibleDiscordRoles.value.length > 0,
)

function dismissDiscordRoleBanner() {
	void updatePreferences({ dismissals: { discord_role_banner: true } }).catch(() => undefined)
}

function forgetLegacyDiscordRoleBannerDismissal(userId: string) {
	legacyDismissedDiscordRoleBannerUsers.value = legacyDismissedDiscordRoleBannerUsers.value.filter(
		(id) => id !== userId,
	)
}

let isMigratingLegacyDiscordRoleBannerDismissal = false

watch(
	[() => auth.value.user?.id, hasDismissedDiscordRoleBanner, hasLegacyDiscordRoleBannerDismissal],
	([userId, dismissed, hasLegacyDismissal]) => {
		if (!userId || dismissed === undefined || !hasLegacyDismissal) return
		if (isMigratingLegacyDiscordRoleBannerDismissal) return

		if (dismissed) {
			forgetLegacyDiscordRoleBannerDismissal(userId)
			return
		}

		isMigratingLegacyDiscordRoleBannerDismissal = true
		void updatePreferences({ dismissals: { discord_role_banner: true } })
			.then(() => forgetLegacyDiscordRoleBannerDismissal(userId))
			.catch(() => undefined)
	},
	{ immediate: true },
)
</script>
