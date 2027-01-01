<script setup lang="ts">
import { ServerInviteFriendsIllustration } from '@modrinth/assets'
import { defineMessages, NewModal, useVIntl } from '@modrinth/ui'
import { nextTick, ref } from 'vue'

import type { FriendCacheUser } from '@/helpers/friends.ts'

import AddFriendsRow from './add-friends-row.vue'

defineProps<{
	currentUserId?: string | null
	isFriend: (user: FriendCacheUser) => boolean
}>()

const emit = defineEmits<{
	send: [users: FriendCacheUser[]]
}>()

const { formatMessage } = useVIntl()

const modal = ref<InstanceType<typeof NewModal> | null>(null)
const row = ref<InstanceType<typeof AddFriendsRow> | null>(null)

function show(event?: MouseEvent) {
	row.value?.reset()
	modal.value?.show(event)
	void nextTick(() => row.value?.focus())
}

function hide() {
	modal.value?.hide()
}

function sendRequests(users: FriendCacheUser[]) {
	emit('send', users)
	hide()
}

defineExpose({ show, hide })

const messages = defineMessages({
	header: {
		id: 'friends.add-friend.title',
		defaultMessage: 'Add a friend',
	},
	title: {
		id: 'friends.add-friend.heading',
		defaultMessage: 'Keep up with your friends',
	},
	description: {
		id: 'friends.add-friend.description',
		defaultMessage: "See when your friends are online and what they're playing.",
	},
	helper: {
		id: 'friends.add-friend.helper',
		defaultMessage:
			'Search for their Modrinth username, which may be different from their Minecraft one.',
	},
})
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		width="min(32rem, calc(100vw - 2rem))"
		max-width="32rem"
	>
		<div class="flex flex-col gap-4">
			<img
				:src="ServerInviteFriendsIllustration"
				alt=""
				class="mx-auto -mt-2 h-[172px] w-[250px] object-contain"
			/>
			<div class="flex flex-col gap-1.5">
				<h2 class="m-0 text-2xl font-semibold text-contrast">
					{{ formatMessage(messages.title) }}
				</h2>
				<p class="m-0 text-base text-primary">
					{{ formatMessage(messages.description) }}
				</p>
			</div>
			<div class="flex flex-col gap-2">
				<AddFriendsRow
					ref="row"
					large
					:current-user-id="currentUserId"
					:is-friend="isFriend"
					@send="sendRequests"
				/>
				<p class="m-0 text-sm text-secondary">
					{{ formatMessage(messages.helper) }}
				</p>
			</div>
		</div>
	</NewModal>
</template>
