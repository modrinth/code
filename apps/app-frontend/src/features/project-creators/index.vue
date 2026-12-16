<script setup lang="ts">
import { injectAuth, injectNotificationManager, ProjectSidebarCreators } from '@modrinth/ui'
import { computed } from 'vue'

import { useFriends } from '@/features/friends/use-friends'
import type { FriendWithUserData } from '@/helpers/friends.ts'
import { get as getCredentials } from '@/helpers/mr_auth'

import MemberCard from './member-card.vue'
import OrganizationCard from './organization-card.vue'
import type { ProjectCreatorMember, ProjectCreatorOrganization } from './types'

const props = defineProps<{
	organization?: ProjectCreatorOrganization | null
	members: ProjectCreatorMember[]
	orgLink: (slug: string) => string
	userLink: (username: string) => string
}>()

const auth = injectAuth()
const { handleError } = injectNotificationManager()
const currentUserId = computed(() => auth.user.value?.id ?? null)

const { findFriend, requestFriend, acceptFriend, removeFriend } = useFriends({
	currentUserId,
	getCredentials,
	onError: handleError,
})

function friendFor(member: ProjectCreatorMember) {
	return findFriend(member.user.id, member.user.username)
}

function isIncoming(friend: FriendWithUserData | undefined) {
	return !!friend && !friend.accepted && friend.id === currentUserId.value
}

function addFriend(member: ProjectCreatorMember) {
	requestFriend({
		id: member.user.id,
		username: member.user.username,
		avatarUrl: member.user.avatar_url,
	})
}

function removeMemberFriend(member: ProjectCreatorMember) {
	const friend = friendFor(member)
	if (friend) removeFriend(friend)
}

function acceptMemberFriend(member: ProjectCreatorMember) {
	const friend = friendFor(member)
	if (friend) acceptFriend(friend)
}
</script>

<template>
	<ProjectSidebarCreators
		:organization="props.organization"
		:members="props.members"
		:org-link="props.orgLink"
		:user-link="props.userLink"
	>
		<template #organization-card="{ organization: org }">
			<OrganizationCard :organization="org" :link="props.orgLink(org.slug)" />
		</template>
		<template #member-card="{ member }">
			<MemberCard
				:member="member"
				:profile-link="props.userLink(member.user.username)"
				:friend="friendFor(member)"
				:incoming="isIncoming(friendFor(member))"
				:can-friend="!!currentUserId && member.user.id !== currentUserId"
				@add="addFriend(member)"
				@accept="acceptMemberFriend(member)"
				@remove="removeMemberFriend(member)"
			/>
		</template>
	</ProjectSidebarCreators>
</template>
