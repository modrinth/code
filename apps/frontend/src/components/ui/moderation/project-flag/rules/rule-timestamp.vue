<template>
	<Tooltip
		placement="bottom"
		:interactive="Boolean(user)"
		@mouseenter="hasInteracted = true"
		@focusin="hasInteracted = true"
	>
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
import { Avatar, injectModrinthClient, Tooltip } from '@modrinth/ui'
import { BASE62_CHARS } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

import { formatDate } from '../run-format'

const props = defineProps<{
	label: string
	timestamp: string
	userId: number | null
	lazy?: boolean
}>()

const client = injectModrinthClient()
const hasInteracted = ref(false)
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
const { data: user } = useQuery({
	queryKey: computed(() => ['user', publicUserId.value] as const),
	queryFn: ({ queryKey: [, id] }) => client.labrinth.users_v3.get(id),
	enabled: computed(() => Boolean(publicUserId.value) && (!props.lazy || hasInteracted.value)),
	staleTime: 5 * 60_000,
})

const profilePath = computed(() =>
	user.value ? `/user/${encodeURIComponent(user.value.username)}` : undefined,
)
const shortDate = computed(() => formatDate(props.timestamp))
const exactTimestamp = computed(() => formatDate(props.timestamp, true))
</script>
