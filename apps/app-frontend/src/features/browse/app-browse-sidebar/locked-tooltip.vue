<script setup lang="ts">
import { LockOpenIcon } from '@modrinth/assets'
import { Button, defineMessages, Tooltip, useVIntl } from '@modrinth/ui'

defineProps<{
	text: string
}>()

const emit = defineEmits<{
	unlock: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	unlock: {
		id: 'app.browse.filters.unlock',
		defaultMessage: 'Unlock',
	},
})
</script>

<template>
	<Tooltip interactive placement="top" panel-class="!max-w-[15rem]">
		<slot />
		<template #popper>
			<p class="m-0 text-sm font-medium leading-snug [overflow-wrap:anywhere]">{{ text }}</p>
			<div class="mt-2 flex">
				<Button size="xs" @click="emit('unlock')">
					<LockOpenIcon aria-hidden="true" />
					{{ formatMessage(messages.unlock) }}
				</Button>
			</div>
		</template>
	</Tooltip>
</template>
