<template>
	<span v-if="inline" class="flex flex-wrap items-center gap-x-2 gap-y-1 py-2 text-sm">
		<span class="inline-flex min-w-0 items-center gap-1.5">
			<span>By</span>
			<NuxtLink
				v-if="user"
				:to="profilePath"
				class="inline-flex min-w-0 items-center gap-1.5 text-contrast hover:underline"
			>
				<Avatar
					:src="user.avatar_url"
					size="1.25rem"
					class="shrink-0"
					circle
					no-shadow
					aria-hidden="true"
				/>
				<span class="[overflow-wrap:anywhere]">{{ user.username }}</span>
			</NuxtLink>
			<span v-else-if="isFetching">…</span>
			<span v-else>Unknown user</span>
		</span>
		<time v-tooltip="exactTimestamp" :datetime="timestamp" class="whitespace-nowrap">
			{{ formatRelativeTime(timestamp) }}
		</time>
	</span>
	<Tooltip v-else placement="bottom" :interactive="Boolean(user)">
		<time :datetime="timestamp">
			<NuxtLink
				v-if="user"
				:to="profilePath"
				:aria-label="`${label} by ${user.username}, ${exactTimestamp}`"
				class="text-inherit hover:underline"
			>
				{{ label }} {{ shortDate }}
			</NuxtLink>
			<template v-else>{{ label }} {{ shortDate }}</template>
		</time>
		<template #popper>
			<div v-if="user" class="flex flex-col gap-1">
				<div class="flex items-center gap-2">
					<span>{{ label }} by</span>
					<NuxtLink
						:to="profilePath"
						tabindex="-1"
						class="inline-flex items-center gap-2 text-contrast hover:underline"
					>
						<Avatar :src="user.avatar_url" size="1.25rem" circle no-shadow aria-hidden="true" />
						{{ user.username }}
					</NuxtLink>
				</div>
				<span>{{ exactTimestamp }}</span>
			</div>
			<template v-else>{{ label }} {{ exactTimestamp }}</template>
		</template>
	</Tooltip>
</template>

<script setup lang="ts">
import {
	Avatar,
	injectModrinthClient,
	Tooltip,
	useFormatDateTime,
	useRelativeTime,
} from '@modrinth/ui'
import { BASE62_CHARS } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

const props = defineProps<{
	label: string
	timestamp: string
	userId: number | null
	inline?: boolean
}>()

const client = injectModrinthClient()
const formatRelativeTime = useRelativeTime({ numeric: 'always' })
const formatDate = useFormatDateTime({ dateStyle: 'medium', timeZone: 'UTC' })
const formatDateTime = useFormatDateTime({
	dateStyle: 'medium',
	timeStyle: 'long',
	timeZone: 'UTC',
})
const publicUserId = computed(() => {
	let id = props.userId
	if (id == null) return ''
	let encoded = ''
	do {
		encoded = BASE62_CHARS[id % 62] + encoded
		id = Math.floor(id / 62)
	} while (id > 0)
	return encoded
})
const { data: user, isFetching } = useQuery({
	queryKey: computed(() => ['user', publicUserId.value] as const),
	queryFn: ({ queryKey: [, id] }) => client.labrinth.users_v3.get(id),
	enabled: computed(() => Boolean(publicUserId.value)),
	staleTime: 5 * 60_000,
})

const profilePath = computed(() =>
	user.value ? `/user/${encodeURIComponent(user.value.username)}` : undefined,
)
const shortDate = computed(() => formatDate(props.timestamp))
const exactTimestamp = computed(() => formatDateTime(props.timestamp))
</script>
