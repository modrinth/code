<script setup lang="ts">
import {
	defineMessages,
	IntlFormatted,
	truncatedTooltip,
	useRelativeTime,
	useVIntl,
} from '@modrinth/ui'
import { useResizeObserver } from '@vueuse/core'
import { nextTick, ref, useTemplateRef, watch } from 'vue'

import type { FriendWithUserData } from '@/helpers/friends.ts'

const props = withDefaults(
	defineProps<{
		friend: FriendWithUserData
		incoming?: boolean
		showLastSeen?: boolean
	}>(),
	{
		incoming: false,
		showLastSeen: false,
	},
)

const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()

const element = useTemplateRef<HTMLElement>('element')
const tooltip = ref<string>()

function measure() {
	const showsInstance = !props.incoming && props.friend.accepted && !!props.friend.status
	const text = showsInstance ? props.friend.status : element.value?.textContent?.trim()
	tooltip.value = truncatedTooltip(element.value, text ?? '')
}

useResizeObserver(element, measure)
watch(
	() => [props.friend, props.incoming, props.showLastSeen],
	() => nextTick(measure),
	{ immediate: true, flush: 'post' },
)

const messages = defineMessages({
	friendRequestSent: {
		id: 'friends.friend.request-sent',
		defaultMessage: 'Friend request sent',
	},
	friendRequestReceived: {
		id: 'friends.friend.request-received',
		defaultMessage: 'Wants to be friends',
	},
	playing: {
		id: 'friends.friend.status.playing',
		defaultMessage: 'Playing {instance}',
	},
	online: {
		id: 'friends.friend.status.online',
		defaultMessage: 'Online',
	},
	offline: {
		id: 'friends.friend.status.offline',
		defaultMessage: 'Offline',
	},
	lastOnline: {
		id: 'friends.friend.status.last-online',
		defaultMessage: 'Last online {time}',
	},
})
</script>

<template>
	<span ref="element" v-tooltip="tooltip" class="block truncate">
		<template v-if="props.incoming">
			{{ formatMessage(messages.friendRequestReceived) }}
		</template>
		<template v-else-if="!friend.accepted">
			{{ formatMessage(messages.friendRequestSent) }}
		</template>
		<IntlFormatted v-else-if="friend.status" :message-id="messages.playing">
			<template #instance>
				<span class="text-contrast">{{ friend.status }}</span>
			</template>
		</IntlFormatted>
		<template v-else-if="friend.online">
			{{ formatMessage(messages.online) }}
		</template>
		<template v-else-if="showLastSeen && friend.last_seen">
			{{
				formatMessage(messages.lastOnline, {
					time: formatRelativeTime(friend.last_seen.toISOString()),
				})
			}}
		</template>
		<template v-else>
			{{ formatMessage(messages.offline) }}
		</template>
	</span>
</template>
