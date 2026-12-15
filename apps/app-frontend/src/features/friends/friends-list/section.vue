<script setup lang="ts">
import {
	CheckIcon,
	ChevronRightIcon,
	MoreVerticalIcon,
	UserIcon,
	UserMinusIcon,
	XIcon,
} from '@modrinth/assets'
import type { ButtonMenuOption } from '@modrinth/ui'
import {
	Accordion,
	commonMessages,
	ContextMenu,
	defineMessages,
	IconButton,
	ScrollFade,
	TeleportOverflowMenu,
	UserAvatar,
	useVIntl,
} from '@modrinth/ui'
import { computed, useTemplateRef } from 'vue'
import { useRouter } from 'vue-router'

import { type FriendWithUserData, normalizeFriendKey } from '@/helpers/friends.ts'

import FriendStatus from './friend-status.vue'
import ProfileCard from './profile-card.vue'
import { injectFriendProfileCard } from './profile-card-context'

const { formatMessage } = useVIntl()
const router = useRouter()

const props = withDefaults(
	defineProps<{
		friends: FriendWithUserData[]
		heading: string
		removeFriend: (friend: FriendWithUserData) => Promise<void>
		acceptFriend?: (friend: FriendWithUserData) => void
		isSearching?: boolean
		openByDefault?: boolean
	}>(),
	{
		isSearching: false,
		openByDefault: false,
	},
)

const emit = defineEmits<{
	onOpen: []
	onClose: []
}>()

function createContextMenuOptions(friend: FriendWithUserData): ButtonMenuOption[] {
	const viewProfile: ButtonMenuOption = {
		id: 'view-profile',
		label: formatMessage(messages.viewProfile),
		icon: UserIcon,
		action: () => openProfile(friend.username),
	}

	if (props.acceptFriend) {
		return [
			viewProfile,
			{
				id: 'accept-request',
				label: formatMessage(commonMessages.acceptButton),
				icon: CheckIcon,
				action: () => props.acceptFriend?.(friend),
			},
			{
				id: 'ignore-request',
				label: formatMessage(messages.ignoreRequest),
				icon: XIcon,
				action: () => void props.removeFriend(friend),
			},
		]
	}

	return [
		viewProfile,
		friend.accepted
			? {
					id: 'remove-friend',
					label: formatMessage(messages.removeFriend),
					icon: UserMinusIcon,
					tone: 'red',
					hoverFilledOnly: true,
					action: () => void props.removeFriend(friend),
				}
			: {
					id: 'cancel-request',
					label: formatMessage(messages.cancelRequest),
					icon: XIcon,
					action: () => void props.removeFriend(friend),
				},
	]
}

function openProfile(username: string) {
	void router.push(`/user/${encodeURIComponent(username)}`)
}

const friendOptions = useTemplateRef('friendOptions')
const profileCard = injectFriendProfileCard()

const activeFriend = computed(() =>
	props.friends.find((friend) => friendKey(friend) === profileCard.activeKey.value),
)

function friendKey(friend: FriendWithUserData) {
	return normalizeFriendKey(friend.username)
}

function acceptActiveFriend(friend: FriendWithUserData) {
	profileCard.close()
	props.acceptFriend?.(friend)
}

function removeActiveFriend(friend: FriendWithUserData) {
	profileCard.close()
	void props.removeFriend(friend)
}

const messages = defineMessages({
	removeFriend: {
		id: 'friends.friend.remove-friend',
		defaultMessage: 'Remove friend',
	},
	ignoreRequest: {
		id: 'friends.friend.ignore-request',
		defaultMessage: 'Ignore',
	},
	cancelRequest: {
		id: 'friends.friend.cancel-request',
		defaultMessage: 'Cancel request',
	},
	viewProfile: {
		id: 'friends.friend.view-profile',
		defaultMessage: 'View profile',
	},
	friendActionsLabel: {
		id: 'friends.friend.actions.label',
		defaultMessage: 'Friend actions',
	},
})
</script>

<template>
	<ContextMenu ref="friendOptions" :label="formatMessage(messages.friendActionsLabel)" />
	<Accordion
		:open-by-default="openByDefault"
		:force-open="isSearching"
		overflow-visible
		:button-class="
			'-mx-1 flex h-7 items-center gap-1 rounded border-0 bg-transparent px-1 text-sm font-semibold text-secondary transition-colors' +
			(isSearching ? '' : ' cursor-pointer hover:text-contrast')
		"
		@on-open="emit('onOpen')"
		@on-close="emit('onClose')"
	>
		<template #button="{ open }">
			<ChevronRightIcon
				class="size-4 shrink-0 transition-transform duration-150"
				:class="{ 'rotate-90': open }"
				aria-hidden="true"
			/>
			{{ heading }}
			<span class="font-medium tabular-nums opacity-70">– {{ friends.length }}</span>
		</template>
		<template #default>
			<ScrollFade class="-mr-1 max-h-[14.625rem] pr-1">
				<div
					v-for="friend in friends"
					:key="friend.username"
					class="group/friend flex select-none items-center gap-2.5 py-1"
					@contextmenu.prevent.stop="
						(event) => friendOptions?.open(event, createContextMenuOptions(friend))
					"
				>
					<RouterLink
						:to="`/user/${encodeURIComponent(friend.username)}`"
						class="group/link no-click-animation flex min-w-0 flex-1 items-center gap-2.5 text-inherit no-underline"
						:data-friend-row="friendKey(friend)"
						@mouseenter="profileCard.rowEnter(friendKey(friend))"
						@mouseleave="profileCard.rowLeave()"
						@click="profileCard.close()"
					>
						<UserAvatar
							:src="friend.avatar"
							size="28px"
							:badge="friend.online"
							:grayscale="!friend.online && friend.accepted"
							:class="{ 'opacity-60': !friend.online && !acceptFriend }"
						/>
						<span class="flex min-w-0 flex-col">
							<span
								class="truncate text-sm font-medium group-hover/link:underline"
								:class="friend.online || acceptFriend ? 'text-contrast' : 'text-secondary'"
							>
								{{ friend.username }}
							</span>
							<FriendStatus
								class="text-xs text-secondary"
								:friend="friend"
								:incoming="!!acceptFriend"
							/>
						</span>
					</RouterLink>
					<div class="-mr-1 flex shrink-0 items-center">
						<template v-if="acceptFriend">
							<IconButton
								v-tooltip="formatMessage(commonMessages.acceptButton)"
								type="quiet"
								color="brand"
								size="xs"
								:label="formatMessage(commonMessages.acceptButton)"
								@click="acceptFriend?.(friend)"
							>
								<CheckIcon />
							</IconButton>
							<IconButton
								v-tooltip="formatMessage(messages.ignoreRequest)"
								type="quiet"
								size="xs"
								:label="formatMessage(messages.ignoreRequest)"
								@click="removeFriend(friend)"
							>
								<XIcon />
							</IconButton>
						</template>
						<TeleportOverflowMenu
							v-else-if="friend.accepted"
							type="quiet"
							size="xs"
							label="More options"
							class="opacity-0 transition-opacity focus-visible:opacity-100 group-hover/friend:opacity-100 aria-expanded:opacity-100"
							:options="[
								{
									id: 'remove-friend',
									label: formatMessage(messages.removeFriend),
									action: () => removeFriend(friend),
									tone: 'red',
								},
							]"
						>
							<MoreVerticalIcon />
							<template #remove-friend>
								<UserMinusIcon />
								{{ formatMessage(messages.removeFriend) }}
							</template>
						</TeleportOverflowMenu>
						<IconButton
							v-else
							v-tooltip="formatMessage(messages.cancelRequest)"
							type="quiet"
							size="xs"
							:label="formatMessage(messages.cancelRequest)"
							@click="removeFriend(friend)"
						>
							<XIcon />
						</IconButton>
					</div>
				</div>
			</ScrollFade>
		</template>
	</Accordion>
	<ProfileCard
		v-if="activeFriend"
		:key="friendKey(activeFriend)"
		:friend="activeFriend"
		:friend-key="friendKey(activeFriend)"
		:incoming="!!acceptFriend"
		@accept="acceptActiveFriend(activeFriend)"
		@remove="removeActiveFriend(activeFriend)"
	/>
</template>
