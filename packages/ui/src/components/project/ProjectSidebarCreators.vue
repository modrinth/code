<template>
	<div class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">{{ formatMessage(messages.title) }}</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
			{{ formatMessage(messages.title) }}
		</h2>
		<div class="flex flex-col gap-3 font-semibold" :class="browse && 'text-sm'">
			<template v-if="loading">
				<div v-for="i in 2" :key="`creator-skeleton-${i}`" class="flex gap-2 items-center">
					<div class="size-[32px] rounded-full bg-surface-4 animate-pulse"></div>
					<div class="flex flex-col gap-1.5">
						<div class="w-24 h-4 rounded-full bg-surface-4 animate-pulse"></div>
						<div class="w-16 h-3 rounded-full bg-surface-4 animate-pulse"></div>
					</div>
				</div>
			</template>
			<template v-else-if="isEmpty">
				<span class="text-red"> Error: Project has no members. This shouldn't happen. </span>
			</template>
			<template v-else>
				<template v-if="organization">
					<component
						:is="$slots['organization-card'] ? Tooltip : 'div'"
						class="w-fit"
						v-bind="$slots['organization-card'] ? hoverCardProps : {}"
					>
						<template v-if="$slots['organization-card']" #popper>
							<slot name="organization-card" :organization="organization" />
						</template>
						<AutoLink
							class="flex gap-2 items-center w-fit text-primary leading-[1.2] group"
							:to="orgLink(organization.slug)"
							:target="linkTarget ?? null"
						>
							<Avatar :src="organization.icon_url" :alt="organization.name" size="32px" />
							<div class="flex flex-col flex-nowrap justify-center">
								<span
									class="group-hover:underline"
									:class="browse ? 'font-semibold' : 'font-medium'"
								>
									{{ organization.name }}
								</span>
								<span class="text-sm font-normal text-secondary flex items-center gap-1"
									><OrganizationIcon /> {{ formatMessage(messages.organization) }}</span
								>
								<slot name="organization-details" :organization="organization" />
							</div>
						</AutoLink>
					</component>
					<hr
						v-if="sortedMembers.length > 0"
						class="w-full my-0.5"
						:class="browse ? 'border-surface-5' : 'border-button-border'"
					/>
				</template>
				<component
					:is="$slots['member-card'] ? Tooltip : 'div'"
					v-for="member in sortedMembers"
					:key="`member-${member.id}`"
					class="w-fit"
					v-bind="$slots['member-card'] ? hoverCardProps : {}"
				>
					<template v-if="$slots['member-card']" #popper>
						<slot name="member-card" :member="member" />
					</template>
					<AutoLink
						class="flex gap-2 items-center w-fit text-primary leading-[1.2] group"
						:to="userLink(member.user.username)"
						:target="resolveLinkTarget(userLinkTarget)"
					>
						<Avatar :src="member.user.avatar_url" :alt="member.user.username" size="32px" circle />
						<div class="flex flex-col">
							<span class="flex w-full flex-nowrap items-center gap-1 group-hover:underline">
								<span class="min-w-0 overflow-hidden truncate">{{ member.user.username }}</span>
								<CrownIcon
									v-if="member.is_owner"
									v-tooltip="formatMessage(messages.owner)"
									class="text-brand-orange"
								/>
								<ExternalIcon v-if="resolveLinkTarget(userLinkTarget) === '_blank'" />
							</span>
							<span class="text-sm font-normal text-secondary">{{ member.role }}</span>
							<slot name="member-details" :member="member" />
						</div>
					</AutoLink>
				</component>
			</template>
		</div>
	</div>
</template>
<script setup lang="ts">
import { CrownIcon, ExternalIcon, OrganizationIcon } from '@modrinth/assets'
import { computed } from 'vue'

import { defineMessages, useVIntl } from '../../composables/i18n'
import AutoLink from '../base/AutoLink.vue'
import Avatar from '../base/Avatar.vue'
import Tooltip from '../floating/Tooltip.vue'
import { type ProjectSidebarVariant, SIDEBAR_HEADING_CLASS } from './sidebar-variant'

const { formatMessage } = useVIntl()

type TeamMember = {
	id: string
	role: string
	is_owner: boolean
	accepted: boolean
	user: {
		id: string
		username: string
		avatar_url: string
	}
}

const props = defineProps<{
	organization?: {
		id: string
		slug: string
		name: string
		icon_url: string
		avatar_url: string
		members: TeamMember[]
	} | null
	members: TeamMember[]
	orgLink: (slug: string) => string
	userLink: (username: string) => string
	linkTarget?: string
	userLinkTarget?: string | null
	loading?: boolean
	variant?: ProjectSidebarVariant
}>()

const browse = computed(() => props.variant === 'browse')

const hoverCardProps = {
	interactive: true,
	placement: 'left',
	theme: 'profile-card',
	panelClass: 'w-72 !rounded-xl !p-0 ![color:inherit] ![font-weight:inherit] !z-[100]',
} as const

function resolveLinkTarget(target: string | null | undefined): string | null {
	return target === undefined ? (props.linkTarget ?? null) : target
}

// Members should be an array of all members, without the accepted ones, and with the user with the Owner role at the start
// The rest of the members should be sorted by role, then by name
const sortedMembers = computed(() => {
	const acceptedMembers = (props.members ?? []).filter(
		(x) => x.accepted === undefined || x.accepted,
	)
	const owner = acceptedMembers.find((x) =>
		props.organization
			? props.organization.members.some(
					(orgMember) => orgMember.user.id === x.user.id && orgMember.is_owner,
				)
			: x.is_owner,
	)

	const rest = acceptedMembers.filter((x) => !owner || x.user.id !== owner.user.id) || []

	rest.sort((a, b) => {
		if (a.role === b.role) {
			return a.user.username.localeCompare(b.user.username)
		} else {
			return a.role.localeCompare(b.role)
		}
	})

	return owner ? [owner, ...rest] : rest
})

const isEmpty = computed(() => !props.organization && sortedMembers.value.length === 0)

const messages = defineMessages({
	title: {
		id: 'project.about.creators.title',
		defaultMessage: 'Creators',
	},
	owner: {
		id: 'project.about.creators.owner',
		defaultMessage: 'Project owner',
	},
	organization: {
		id: 'project.about.creators.organization',
		defaultMessage: 'Organization',
	},
})
</script>
