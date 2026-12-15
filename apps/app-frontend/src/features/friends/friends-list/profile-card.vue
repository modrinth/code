<script setup lang="ts">
import { arrow, autoUpdate, flip, offset, shift, useFloating } from '@floating-ui/vue'
import {
	CalendarIcon,
	CheckIcon,
	UserIcon,
	UserMinusIcon,
	UsersIcon,
	XIcon,
} from '@modrinth/assets'
import {
	ButtonLink,
	commonMessages,
	defineMessages,
	IconButton,
	useFormatDateTime,
	UserAvatar,
	useVIntl,
} from '@modrinth/ui'
import { computed, onBeforeUnmount, onMounted, shallowRef, useTemplateRef } from 'vue'

import type { FriendWithUserData } from '@/helpers/friends.ts'

import FriendStatus from './friend-status.vue'
import { injectFriendProfileCard } from './profile-card-context'

const props = defineProps<{
	friend: FriendWithUserData
	friendKey: string
	incoming: boolean
}>()

const emit = defineEmits<{
	accept: []
	remove: []
}>()

const { formatMessage } = useVIntl()
const formatDate = useFormatDateTime({ dateStyle: 'medium' })
const card = injectFriendProfileCard()

const floating = useTemplateRef<HTMLElement>('floating')
const arrowEl = useTemplateRef<HTMLElement>('arrowEl')
const reference = shallowRef<HTMLElement | null>(null)

const { floatingStyles, middlewareData, placement, isPositioned } = useFloating(
	reference,
	floating,
	{
		placement: 'left',
		strategy: 'fixed',
		whileElementsMounted: autoUpdate,
		middleware: [
			offset(12),
			flip({ fallbackPlacements: ['bottom', 'top'] }),
			shift({ padding: 8 }),
			arrow({ element: arrowEl, padding: 12 }),
		],
	},
)

const ARROW_SIDES = {
	left: { edge: 'right', rotate: 315 },
	right: { edge: 'left', rotate: 135 },
	top: { edge: 'bottom', rotate: 45 },
	bottom: { edge: 'top', rotate: 225 },
} as const

const arrowStyles = computed(() => {
	const side = (placement.value.split('-')[0] ?? 'left') as keyof typeof ARROW_SIDES
	const { edge, rotate } = ARROW_SIDES[side]
	const { x, y } = middlewareData.value.arrow ?? {}
	return {
		left: x != null ? `${x}px` : undefined,
		top: y != null ? `${y}px` : undefined,
		[edge]: '-5px',
		transform: `rotate(${rotate}deg)`,
	}
})

const profileLink = computed(() => `/user/${encodeURIComponent(props.friend.username)}`)
const isOnline = computed(() => props.friend.online && props.friend.accepted)

function onKeyDown(event: KeyboardEvent) {
	if (event.key === 'Escape') card.close()
}

onMounted(() => {
	reference.value = document.querySelector<HTMLElement>(
		`[data-friend-row="${CSS.escape(props.friendKey)}"]`,
	)
	document.addEventListener('keydown', onKeyDown)
})

onBeforeUnmount(() => {
	document.removeEventListener('keydown', onKeyDown)
})

const messages = defineMessages({
	viewProfile: {
		id: 'friends.friend.view-profile',
		defaultMessage: 'View profile',
	},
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
	friendsSince: {
		id: 'friends.profile-card.friends-since',
		defaultMessage: 'Friends since {date}',
	},
	joined: {
		id: 'friends.profile-card.joined',
		defaultMessage: 'Joined Modrinth {date}',
	},
	cardLabel: {
		id: 'friends.profile-card.label',
		defaultMessage: "{username}'s profile",
	},
})
</script>

<template>
	<Teleport to="body">
		<div
			ref="floating"
			role="dialog"
			:aria-label="formatMessage(messages.cardLabel, { username: friend.username })"
			class="z-[100] w-72 rounded-xl border border-solid border-surface-5 bg-surface-3 p-4 text-sm card-shadow"
			:class="{ invisible: !isPositioned }"
			:style="floatingStyles"
			@mouseenter="card.cardEnter"
			@mouseleave="card.cardLeave"
		>
			<div class="flex items-center gap-3">
				<UserAvatar :src="friend.avatar" :alt="friend.username" size="44px" :badge="isOnline" />
				<div class="flex min-w-0 flex-col gap-0.5">
					<span class="truncate text-lg font-bold text-contrast">{{ friend.username }}</span>
					<FriendStatus
						class="text-secondary"
						:friend="friend"
						:incoming="incoming"
						show-last-seen
					/>
				</div>
			</div>
			<p v-if="friend.bio" class="m-0 mt-3 whitespace-pre-line break-words text-primary">
				{{ friend.bio }}
			</p>
			<div
				v-if="friend.accepted || friend.joined"
				class="mt-3 flex flex-col gap-1.5 border-0 border-t border-solid border-surface-5 pt-3 text-secondary"
			>
				<span v-if="friend.accepted" class="flex items-center gap-2">
					<UsersIcon class="size-4 shrink-0" aria-hidden="true" />
					{{ formatMessage(messages.friendsSince, { date: formatDate(friend.created.toDate()) }) }}
				</span>
				<span v-if="friend.joined" class="flex items-center gap-2">
					<CalendarIcon class="size-4 shrink-0" aria-hidden="true" />
					{{ formatMessage(messages.joined, { date: formatDate(friend.joined.toDate()) }) }}
				</span>
			</div>
			<div class="mt-4 flex items-center gap-2">
				<ButtonLink
					:to="profileLink"
					type="colored"
					color="brand"
					class="flex-1"
					@click="card.close()"
				>
					<UserIcon />
					{{ formatMessage(messages.viewProfile) }}
				</ButtonLink>
				<template v-if="incoming">
					<IconButton
						v-tooltip="formatMessage(commonMessages.acceptButton)"
						:label="formatMessage(commonMessages.acceptButton)"
						color="brand"
						type="outlined"
						@click="emit('accept')"
					>
						<CheckIcon />
					</IconButton>
					<IconButton
						v-tooltip="formatMessage(messages.ignoreRequest)"
						:label="formatMessage(messages.ignoreRequest)"
						@click="emit('remove')"
					>
						<XIcon />
					</IconButton>
				</template>
				<IconButton
					v-else-if="friend.accepted"
					v-tooltip="formatMessage(messages.removeFriend)"
					:label="formatMessage(messages.removeFriend)"
					color="red"
					type="outlined"
					@click="emit('remove')"
				>
					<UserMinusIcon />
				</IconButton>
				<IconButton
					v-else
					v-tooltip="formatMessage(messages.cancelRequest)"
					:label="formatMessage(messages.cancelRequest)"
					@click="emit('remove')"
				>
					<XIcon />
				</IconButton>
			</div>
			<div
				ref="arrowEl"
				class="absolute size-2 border-0 border-b border-r border-solid border-surface-5 bg-surface-3"
				:style="arrowStyles"
			/>
		</div>
	</Teleport>
</template>
