<script setup lang="ts">
import { LockIcon, LockOpenIcon } from '@modrinth/assets'

import { defineMessages, useVIntl } from '#ui/composables/i18n'

defineProps<{
	labels: string[]
	lockedText: string
}>()

const emit = defineEmits<{
	unlock: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	unlock: {
		id: 'browse.filters.unlock',
		defaultMessage: 'Unlock',
	},
})
</script>

<template>
	<div class="flex flex-wrap items-center gap-1.5">
		<span
			v-for="label in labels"
			:key="label"
			v-tooltip="lockedText"
			class="inline-flex h-7 max-w-full items-center gap-1.5 rounded-lg border border-solid border-brand bg-brand-highlight px-2 text-sm font-semibold text-brand"
		>
			<LockIcon class="size-4 shrink-0" aria-hidden="true" />
			<span class="truncate">{{ label }}</span>
		</span>
		<button
			type="button"
			class="inline-flex h-7 cursor-pointer items-center gap-1 whitespace-nowrap rounded-lg border-none bg-transparent px-2 text-sm font-semibold text-secondary transition-colors hover:bg-surface-4 hover:text-contrast"
			@click="emit('unlock')"
		>
			<LockOpenIcon class="size-4" aria-hidden="true" />
			{{ formatMessage(messages.unlock) }}
		</button>
	</div>
</template>
