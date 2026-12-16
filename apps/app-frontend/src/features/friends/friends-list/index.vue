<script setup lang="ts">
import { SearchIcon, SendIcon, UserIcon, UserPlusIcon, XIcon } from '@modrinth/assets'
import {
	Button,
	Collapsible,
	commonMessages,
	defineMessages,
	injectNotificationManager,
	Input,
	IntlFormatted,
	Tooltip,
	useVIntl,
} from '@modrinth/ui'
import { computed, h, nextTick, ref, shallowRef, watch } from 'vue'

import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import {
	type FriendCacheUser,
	type FriendWithUserData,
	normalizeFriendKey,
} from '@/helpers/friends.ts'
import type { ModrinthCredentials } from '@/helpers/mr_auth'
import { get as getSettings, set as setSettings } from '@/helpers/settings.ts'

import { useFriends } from '../use-friends'
import AddFriendsRow from './add-friends-row.vue'
import ProfileCard from './profile-card.vue'
import { setupFriendProfileCard } from './profile-card-context'
import FriendsSection from './section.vue'

const { formatMessage } = useVIntl()
const profileCard = setupFriendProfileCard()

const { handleError } = injectNotificationManager()
const appSettings = useAppSettings()

const props = defineProps<{
	credentials: ModrinthCredentials | null
	signIn: () => void
}>()

type FriendsSectionCollapsedSetting =
	| 'friends_active_collapsed'
	| 'friends_online_collapsed'
	| 'friends_offline_collapsed'
	| 'friends_pending_collapsed'
	| 'friends_requests_collapsed'

const friendsSectionSettings = {
	friends_active_collapsed: 'friendsActiveCollapsed',
	friends_online_collapsed: 'friendsOnlineCollapsed',
	friends_offline_collapsed: 'friendsOfflineCollapsed',
	friends_pending_collapsed: 'friendsPendingCollapsed',
	friends_requests_collapsed: 'friendsRequestsCollapsed',
} as const

function isFriendsSectionCollapsed(setting: FriendsSectionCollapsedSetting) {
	return appSettings[friendsSectionSettings[setting]]
}

function setFriendsSectionCollapsed(setting: FriendsSectionCollapsedSetting, collapsed: boolean) {
	appSettings[friendsSectionSettings[setting]] = collapsed
	getSettings()
		.then((settings) => {
			settings[setting] = collapsed
			return setSettings(settings)
		})
		.catch(handleError)
}

const userCredentials = computed(() => props.credentials)
const {
	friends: userFriends,
	loading,
	requestFriend,
	acceptFriend,
	removeFriend: removeFriendRecord,
	findFriend,
} = useFriends({
	currentUserId: () => userCredentials.value?.user_id,
	getCredentials: () => userCredentials.value,
	onError: handleError,
})

const search = ref('')
const username = ref('')
const addFriendModal = ref()
const inlineAddOpen = ref(false)
const inlineAdd = ref<InstanceType<typeof AddFriendsRow> | null>(null)

const sortedFriends = computed<FriendWithUserData[]>(() =>
	userFriends.value.slice().sort((a, b) => {
		if (a.last_updated === null && b.last_updated === null) {
			return 0 // Both are null, equal in sorting
		}
		if (a.last_updated === null) {
			return 1 // `a` is null, move it after `b`
		}
		if (b.last_updated === null) {
			return -1 // `b` is null, move it after `a`
		}
		// Both are non-null, sort by date
		return b.last_updated.diff(a.last_updated)
	}),
)
const filteredFriends = computed<FriendWithUserData[]>(() =>
	sortedFriends.value.filter((x) =>
		x.username.trim().toLowerCase().includes(search.value.trim().toLowerCase()),
	),
)

watch(filteredFriends, (friends) => {
	const activeKey = profileCard.activeKey.value
	if (activeKey && !friends.some((friend) => normalizeFriendKey(friend.username) === activeKey)) {
		profileCard.close()
	}
})

const activeFriends = computed<FriendWithUserData[]>(() =>
	filteredFriends.value.filter((x) => !!x.status && x.online && x.accepted),
)
const onlineFriends = computed<FriendWithUserData[]>(() =>
	filteredFriends.value.filter((x) => x.online && !x.status && x.accepted),
)
const offlineFriends = computed<FriendWithUserData[]>(() =>
	filteredFriends.value.filter((x) => !x.online && x.accepted),
)
const pendingFriends = computed(() =>
	filteredFriends.value
		.filter((x) => !x.accepted && x.id !== userCredentials.value?.user_id)
		.slice()
		.sort((a, b) => b.created.diff(a.created)),
)
const incomingRequests = computed(() =>
	filteredFriends.value
		.filter((x) => !x.accepted && x.id === userCredentials.value?.user_id)
		.slice()
		.sort((a, b) => b.created.diff(a.created)),
)

function addFriendFromModal() {
	const target = username.value.trim()
	if (!target) return

	addFriendModal.value.hide()
	requestFriend({ id: target, username: target })
	username.value = ''
}

function showAddFriendModal() {
	username.value = ''
	addFriendModal.value?.show()
}

function toggleInlineAdd() {
	inlineAddOpen.value = !inlineAddOpen.value
	inlineAdd.value?.reset()
	if (inlineAddOpen.value) void nextTick(() => inlineAdd.value?.focus())
}

function isExistingFriend(user: FriendCacheUser) {
	return !!findFriend(user.id, user.username)
}

function sendFriendRequests(users: FriendCacheUser[]) {
	for (const user of users) requestFriend(user)
	inlineAddOpen.value = false
}

function addFriend(friend: FriendWithUserData) {
	acceptFriend(friend)
}

function removeFriend(friend: FriendWithUserData) {
	removeFriendRecord(friend)
}

const profileCardFriend = computed(() => {
	const key = profileCard.activeKey.value
	return key
		? filteredFriends.value.find((friend) => normalizeFriendKey(friend.username) === key)
		: undefined
})

const profileCardReference = shallowRef<HTMLElement | null>(null)

watch(
	() => profileCard.activeKey.value,
	(key) => {
		profileCardReference.value = key
			? document.querySelector<HTMLElement>(`[data-friend-row="${CSS.escape(key)}"]`)
			: null
	},
	{ flush: 'post' },
)

const profileCardContent = computed(() => {
	const friend = profileCardFriend.value
	if (!friend) return null
	return () =>
		h(ProfileCard, {
			friend,
			incoming: incomingRequests.value.includes(friend),
			onAccept: () => {
				profileCard.close()
				addFriend(friend)
			},
			onRemove: () => {
				profileCard.close()
				removeFriend(friend)
			},
		})
})

defineExpose({ showAddFriendModal })

const messages = defineMessages({
	addFriend: {
		id: 'friends.action.add-friend',
		defaultMessage: 'Add a friend',
	},
	add: {
		id: 'friends.action.add',
		defaultMessage: 'Add',
	},
	addingAFriend: {
		id: 'friends.add-friend.title',
		defaultMessage: 'Adding a friend',
	},
	usernameTitle: {
		id: 'friends.add-friend.username.title',
		defaultMessage: "What's your friend's Modrinth username?",
	},
	usernameDescription: {
		id: 'friends.add-friend.username.description',
		defaultMessage: 'It may be different from their Minecraft username!',
	},
	usernamePlaceholder: {
		id: 'friends.add-friend.username.placeholder',
		defaultMessage: 'Enter Modrinth username...',
	},
	sendFriendRequest: {
		id: 'friends.add-friend.submit',
		defaultMessage: 'Send friend request',
	},
	searchFriends: {
		id: 'friends.search-friends-placeholder',
		defaultMessage: 'Search friends...',
	},
	friends: {
		id: 'friends.heading',
		defaultMessage: 'Friends',
	},
	requests: {
		id: 'friends.heading.requests',
		defaultMessage: 'Requests',
	},
	pending: {
		id: 'friends.heading.pending',
		defaultMessage: 'Sent',
	},
	active: {
		id: 'friends.heading.active',
		defaultMessage: 'Playing',
	},
	online: {
		id: 'friends.heading.online',
		defaultMessage: 'Online',
	},
	offline: {
		id: 'friends.heading.offline',
		defaultMessage: 'Offline',
	},
	noFriendsMatch: {
		id: 'friends.no-friends-match',
		defaultMessage: `No friends matching ''{query}''`,
	},
	signInToAddFriends: {
		id: 'friends.sign-in-to-add-friends',
		defaultMessage:
			"<link>Sign in to a Modrinth account</link> to add friends and see what they're playing!",
	},
	addFriendsToShare: {
		id: 'friends.add-friends-to-share',
		defaultMessage: "<link>Add friends</link> to see what they're playing!",
	},
})
</script>

<template>
	<ModalWrapper ref="addFriendModal" :header="formatMessage(messages.addingAFriend)">
		<div class="min-w-[30rem]">
			<h2 class="m-0 text-base font-medium text-primary">
				{{ formatMessage(messages.usernameTitle) }}
			</h2>
			<p class="m-0 mt-1 text-sm text-secondary leading-tight">
				{{ formatMessage(messages.usernameDescription) }}
			</p>
			<div class="flex items-center gap-2 mt-4">
				<Input
					v-model="username"
					:icon="UserIcon"
					type="text"
					:placeholder="formatMessage(messages.usernamePlaceholder)"
					wrapper-class="flex-1"
					@keyup.enter="addFriendFromModal"
				/>
				<Button
					type="colored"
					color="brand"
					:disabled="username.length === 0"
					@click="addFriendFromModal"
				>
					<SendIcon />
					{{ formatMessage(messages.sendFriendRequest) }}
				</Button>
			</div>
		</div>
	</ModalWrapper>
	<div class="mb-2 flex h-6 items-center gap-2">
		<h3 class="m-0 min-w-0 flex-1 truncate text-base font-semibold text-contrast">
			{{ formatMessage(messages.friends) }}
		</h3>
		<Button
			v-if="userCredentials && !loading"
			v-tooltip="inlineAddOpen ? undefined : formatMessage(messages.addFriend)"
			type="quiet"
			size="xs"
			class="-mr-1.5"
			:aria-expanded="inlineAddOpen"
			@click="toggleInlineAdd"
		>
			<template v-if="inlineAddOpen">
				<XIcon />
				{{ formatMessage(commonMessages.cancelButton) }}
			</template>
			<template v-else>
				<UserPlusIcon />
				{{ formatMessage(messages.add) }}
			</template>
		</Button>
	</div>
	<Collapsible :collapsed="!inlineAddOpen" :duration-ms="200" fade overflow-visible>
		<AddFriendsRow
			ref="inlineAdd"
			class="pb-2"
			:current-user-id="userCredentials?.user_id"
			:is-friend="isExistingFriend"
			@send="sendFriendRequests"
		/>
	</Collapsible>
	<div class="flex flex-col gap-2">
		<template v-if="loading">
			<div v-for="n in 5" :key="n" class="flex animate-pulse items-center gap-2.5 py-1">
				<div class="size-7 shrink-0 rounded-full bg-button-bg"></div>
				<div class="flex w-full flex-col gap-1.5">
					<div class="h-3 w-1/2 rounded-full bg-button-bg"></div>
					<div class="h-2.5 w-3/4 rounded-full bg-button-bg"></div>
				</div>
			</div>
		</template>
		<template v-else-if="sortedFriends.length === 0">
			<div class="text-sm">
				<div v-if="!userCredentials">
					<IntlFormatted :message-id="messages.signInToAddFriends">
						<template #link="{ children }">
							<span class="font-semibold text-brand cursor-pointer" @click="signIn">
								<component :is="() => children" />
							</span>
						</template>
					</IntlFormatted>
				</div>
				<div v-else>
					<IntlFormatted :message-id="messages.addFriendsToShare">
						<template #link="{ children }">
							<span class="font-semibold text-brand cursor-pointer" @click="toggleInlineAdd">
								<component :is="() => children" />
							</span>
						</template>
					</IntlFormatted>
				</div>
			</div>
		</template>
		<template v-else>
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="text"
				size="small"
				appearance="transparent"
				:placeholder="formatMessage(messages.searchFriends)"
				clearable
				wrapper-class="!border-surface-5"
				@keyup.esc="search = ''"
			/>
			<FriendsSection
				v-if="incomingRequests.length > 0"
				:is-searching="!!search"
				:open-by-default="!isFriendsSectionCollapsed('friends_requests_collapsed')"
				:friends="incomingRequests"
				:heading="formatMessage(messages.requests)"
				:accept-friend="addFriend"
				:remove-friend="removeFriend"
				@on-open="setFriendsSectionCollapsed('friends_requests_collapsed', false)"
				@on-close="setFriendsSectionCollapsed('friends_requests_collapsed', true)"
			/>
			<FriendsSection
				v-if="activeFriends.length > 0"
				:is-searching="!!search"
				:open-by-default="!isFriendsSectionCollapsed('friends_active_collapsed')"
				:friends="activeFriends"
				:heading="formatMessage(messages.active)"
				:remove-friend="removeFriend"
				@on-open="setFriendsSectionCollapsed('friends_active_collapsed', false)"
				@on-close="setFriendsSectionCollapsed('friends_active_collapsed', true)"
			/>
			<FriendsSection
				v-if="onlineFriends.length > 0"
				:is-searching="!!search"
				:open-by-default="!isFriendsSectionCollapsed('friends_online_collapsed')"
				:friends="onlineFriends"
				:heading="formatMessage(messages.online)"
				:remove-friend="removeFriend"
				@on-open="setFriendsSectionCollapsed('friends_online_collapsed', false)"
				@on-close="setFriendsSectionCollapsed('friends_online_collapsed', true)"
			/>
			<FriendsSection
				v-if="offlineFriends.length > 0"
				:is-searching="!!search"
				:open-by-default="!isFriendsSectionCollapsed('friends_offline_collapsed')"
				:friends="offlineFriends"
				:heading="formatMessage(messages.offline)"
				:remove-friend="removeFriend"
				@on-open="setFriendsSectionCollapsed('friends_offline_collapsed', false)"
				@on-close="setFriendsSectionCollapsed('friends_offline_collapsed', true)"
			/>
			<FriendsSection
				v-if="pendingFriends.length > 0"
				:is-searching="!!search"
				:open-by-default="!isFriendsSectionCollapsed('friends_pending_collapsed')"
				:friends="pendingFriends"
				:heading="formatMessage(messages.pending)"
				:remove-friend="removeFriend"
				@on-open="setFriendsSectionCollapsed('friends_pending_collapsed', false)"
				@on-close="setFriendsSectionCollapsed('friends_pending_collapsed', true)"
			/>
			<p v-if="filteredFriends.length === 0 && search" class="m-0 text-sm text-secondary">
				{{ formatMessage(messages.noFriendsMatch, { query: search }) }}
			</p>
		</template>
	</div>
	<Tooltip
		:reference="profileCardReference"
		:content="profileCardContent"
		placement="left"
		theme="profile-card"
		interactive
		panel-class="w-72 !rounded-xl !p-0 ![color:inherit] ![font-weight:inherit] !z-[100]"
	/>
</template>
