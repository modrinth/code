<script setup lang="ts">
import {
	CalendarIcon,
	CheckIcon,
	UserIcon,
	UserMinusIcon,
	UserPlusIcon,
	UsersIcon,
	XIcon,
} from '@modrinth/assets'
import {
	ButtonLink,
	commonMessages,
	IconButton,
	useFormatDateTime,
	UserAvatar,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import {
	friendActionMessages,
	friendProfileCardMessages,
} from '@/features/friends/friends-list/messages'
import type { FriendWithUserData } from '@/helpers/friends.ts'

import { projectCreatorMessages } from './messages'
import type { ProjectCreatorMember } from './types'

const props = defineProps<{
	member: ProjectCreatorMember
	profileLink: string
	friend?: FriendWithUserData
	incoming: boolean
	canFriend: boolean
}>()

const emit = defineEmits<{
	add: []
	accept: []
	remove: []
}>()

const { formatMessage } = useVIntl()
const formatDate = useFormatDateTime({ dateStyle: 'medium' })

const isOnline = computed(() => !!props.friend?.online && !!props.friend?.accepted)
const joined = computed(() =>
	props.member.user.created ? new Date(props.member.user.created) : null,
)
</script>

<template>
	<div
		role="dialog"
		:aria-label="
			formatMessage(friendProfileCardMessages.cardLabel, { username: member.user.username })
		"
		class="p-4"
	>
		<div class="flex items-center gap-3">
			<UserAvatar
				:src="member.user.avatar_url"
				:alt="member.user.username"
				size="44px"
				:badge="isOnline"
			/>
			<div class="flex min-w-0 flex-col">
				<span class="truncate text-lg font-bold leading-tight text-contrast">
					{{ member.user.username }}
				</span>
				<span class="truncate text-secondary">{{ member.role }}</span>
			</div>
		</div>
		<p v-if="member.user.bio" class="m-0 mt-3 whitespace-pre-line break-words text-primary">
			{{ member.user.bio }}
		</p>
		<div
			v-if="friend?.accepted || joined"
			class="mt-3 flex flex-col gap-1.5 border-0 border-t border-solid border-surface-5 pt-3 text-secondary"
		>
			<span v-if="friend?.accepted" class="flex items-center gap-2">
				<UsersIcon class="size-4 shrink-0" aria-hidden="true" />
				{{
					formatMessage(friendProfileCardMessages.friendsSince, {
						date: formatDate(friend.created.toDate()),
					})
				}}
			</span>
			<span v-if="joined" class="flex items-center gap-2">
				<CalendarIcon class="size-4 shrink-0" aria-hidden="true" />
				{{ formatMessage(friendProfileCardMessages.joined, { date: formatDate(joined) }) }}
			</span>
		</div>
		<div class="mt-4 flex items-center gap-2">
			<ButtonLink :to="profileLink" type="colored" color="brand" class="flex-1">
				<UserIcon />
				{{ formatMessage(friendActionMessages.viewProfile) }}
			</ButtonLink>
			<template v-if="canFriend">
				<IconButton
					v-if="!friend"
					v-tooltip="formatMessage(projectCreatorMessages.addFriend)"
					:label="formatMessage(projectCreatorMessages.addFriend)"
					type="outlined"
					@click="emit('add')"
				>
					<UserPlusIcon />
				</IconButton>
				<IconButton
					v-else-if="friend.accepted"
					v-tooltip="formatMessage(friendActionMessages.removeFriend)"
					:label="formatMessage(friendActionMessages.removeFriend)"
					color="red"
					type="outlined"
					interaction="filled"
					@click="emit('remove')"
				>
					<UserMinusIcon />
				</IconButton>
				<IconButton
					v-else-if="incoming"
					v-tooltip="formatMessage(commonMessages.acceptButton)"
					:label="formatMessage(commonMessages.acceptButton)"
					color="brand"
					type="outlined"
					@click="emit('accept')"
				>
					<CheckIcon />
				</IconButton>
				<IconButton
					v-else
					v-tooltip="formatMessage(friendActionMessages.cancelRequest)"
					:label="formatMessage(friendActionMessages.cancelRequest)"
					@click="emit('remove')"
				>
					<XIcon />
				</IconButton>
			</template>
		</div>
	</div>
</template>
