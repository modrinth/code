<script setup lang="ts">
import { AtSignIcon, SendIcon, XIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	type ComboboxOption,
	commonMessages,
	defineMessages,
	IconButton,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { refDebounced } from '@vueuse/core'
import { computed, ref } from 'vue'

import type { FriendCacheUser } from '@/helpers/friends.ts'

import { userSearchQueryOptions } from '../queries'

const SEARCH_DEBOUNCE_MS = 250

const props = defineProps<{
	currentUserId?: string | null
	isFriend: (user: FriendCacheUser) => boolean
	large?: boolean
}>()

const emit = defineEmits<{
	send: [users: FriendCacheUser[]]
}>()

const { formatMessage } = useVIntl()

const root = ref<HTMLElement | null>(null)
const query = ref('')
const debouncedQuery = refDebounced(query, SEARCH_DEBOUNCE_MS)
const selectedUsers = ref<FriendCacheUser[]>([])
const comboboxKey = ref(0)

const { data: searchResults, isFetching } = useQuery(
	computed(() => userSearchQueryOptions(debouncedQuery.value)),
)

const searchSettled = computed(() => query.value === debouncedQuery.value && !isFetching.value)

const foundUsers = computed<FriendCacheUser[]>(() => {
	if (!query.value || query.value !== debouncedQuery.value) return []
	const selectedIds = new Set(selectedUsers.value.map((user) => user.id))
	return (searchResults.value ?? [])
		.filter((user) => user.id !== props.currentUserId && !selectedIds.has(user.id))
		.map((user) => ({ id: user.id, username: user.username, avatarUrl: user.avatar_url }))
		.filter((user) => !props.isFriend(user))
})

const options = computed<ComboboxOption<string>[]>(() =>
	foundUsers.value.map((user) => ({ value: user.id, label: user.username })),
)

function findUser(id: string) {
	return foundUsers.value.find((user) => user.id === id)
}

function selectUser(option: ComboboxOption<string>) {
	const user = findUser(option.value)
	if (user) selectedUsers.value = [...selectedUsers.value, user]
}

function removeUser(id: string) {
	selectedUsers.value = selectedUsers.value.filter((user) => user.id !== id)
}

function send() {
	if (selectedUsers.value.length === 0) return
	emit('send', selectedUsers.value)
	reset()
}

function reset() {
	selectedUsers.value = []
	query.value = ''
	comboboxKey.value++
}

function focus() {
	root.value?.querySelector('input')?.focus()
}

defineExpose({ focus, reset })

const messages = defineMessages({
	placeholder: {
		id: 'friends.add-friend.inline.placeholder',
		defaultMessage: 'Modrinth username',
	},
	noResults: {
		id: 'friends.add-friend.inline.no-results',
		defaultMessage: 'No users found',
	},
	removeUser: {
		id: 'friends.add-friend.inline.remove-user',
		defaultMessage: 'Remove {username}',
	},
	sendShort: {
		id: 'friends.add-friend.inline.send-short',
		defaultMessage: 'Send',
	},
	send: {
		id: 'friends.add-friend.inline.send',
		defaultMessage: 'Send friend {count, plural, one {request} other {requests}}',
	},
})
</script>

<template>
	<div ref="root" class="flex flex-col" :class="large ? 'gap-2' : 'gap-1.5'">
		<div class="flex items-center" :class="large ? 'gap-2' : 'gap-1.5'">
			<Combobox
				:key="comboboxKey"
				class="min-w-0 flex-1"
				:model-value="undefined"
				:options="options"
				:search-icon="AtSignIcon"
				:listbox="false"
				:sync-with-selection="false"
				:show-chevron="false"
				:close-on-select="false"
				clearable
				:min-search-length-to-open="1"
				:placeholder="formatMessage(messages.placeholder)"
				:search-placeholder="formatMessage(messages.placeholder)"
				:no-options-message="
					formatMessage(searchSettled ? messages.noResults : commonMessages.searchingLabel)
				"
				:search-spellcheck="false"
				:search-input-size="large ? 'standard' : 'small'"
				:search-input-variant="large ? 'surface' : 'transparent'"
				:search-wrapper-class="large ? undefined : '!border-surface-5'"
				search-autocomplete="off"
				search-autocorrect="off"
				search-autocapitalize="none"
				dropdown-variant="menu"
				searchable
				disable-search-filter
				@search-input="query = $event.trim()"
				@select="selectUser"
			>
				<template #option="{ item }">
					<Avatar
						:src="findUser(item.value)?.avatarUrl"
						:tint-by="item.label"
						:size="large ? '2rem' : '1.5rem'"
						circle
						no-shadow
					/>
					<span
						class="min-w-0 truncate font-semibold text-contrast"
						:class="large ? 'text-base' : 'text-sm'"
					>
						{{ item.label }}
					</span>
				</template>
			</Combobox>
			<Button
				v-if="large"
				type="colored"
				color="brand"
				:disabled="selectedUsers.length === 0"
				@click="send"
			>
				<SendIcon />
				{{ formatMessage(messages.sendShort) }}
			</Button>
			<IconButton
				v-else
				v-tooltip="formatMessage(messages.send, { count: selectedUsers.length })"
				type="colored"
				color="brand"
				size="sm"
				:label="formatMessage(messages.send, { count: selectedUsers.length })"
				:disabled="selectedUsers.length === 0"
				@click="send"
			>
				<SendIcon />
			</IconButton>
		</div>
		<ul
			v-if="selectedUsers.length > 0"
			class="m-0 flex list-none flex-wrap p-0"
			:class="large ? 'gap-2' : 'gap-1.5'"
		>
			<li v-for="user in selectedUsers" :key="user.id" class="min-w-0">
				<button
					type="button"
					class="group inline-flex max-w-full cursor-pointer items-center rounded-full border border-surface-5 bg-surface-4 font-semibold text-contrast transition-colors duration-150 hover:bg-surface-5"
					:class="
						large ? 'h-9 gap-2 pl-1.5 pr-2.5 text-base' : 'h-7 gap-1.5 pl-1 pr-1.5 text-sm'
					"
					:aria-label="formatMessage(messages.removeUser, { username: user.username })"
					@click="removeUser(user.id)"
				>
					<Avatar
						:src="user.avatarUrl"
						:tint-by="user.username"
						:size="large ? '1.5rem' : '1.25rem'"
						circle
						no-shadow
					/>
					<span class="min-w-0 truncate">{{ user.username }}</span>
					<XIcon
						class="shrink-0 text-secondary transition-colors duration-150 group-hover:text-contrast"
						:class="large ? 'size-5' : 'size-4'"
						aria-hidden="true"
					/>
				</button>
			</li>
		</ul>
	</div>
</template>
