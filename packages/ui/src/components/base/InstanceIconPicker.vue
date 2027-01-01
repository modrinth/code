<script setup lang="ts">
import { PaletteIcon, RefreshCwIcon, SpinnerIcon, UploadIcon, XIcon } from '@modrinth/assets'

import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

import Avatar from './Avatar.vue'
import { Button } from './buttons'

withDefaults(
	defineProps<{
		src?: string | null
		randomizing?: boolean
	}>(),
	{
		src: null,
		randomizing: false,
	},
)

const emit = defineEmits<{
	upload: []
	remove: []
	randomize: []
	customize: []
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	upload: {
		id: 'instance-icon-picker.upload',
		defaultMessage: 'Upload',
	},
	randomize: {
		id: 'instance-icon-picker.randomize',
		defaultMessage: 'Randomize',
	},
	customize: {
		id: 'instance-icon-picker.customize',
		defaultMessage: 'Customize',
	},
})
</script>

<template>
	<div class="flex items-center gap-2.5">
		<div class="group relative size-[7.75rem] shrink-0">
			<Avatar :src="src ?? undefined" size="100%" no-shadow pad-transparent-corners />
			<div
				v-if="src"
				class="pointer-events-none absolute right-1.5 top-1.5 opacity-0 transition-opacity group-focus-within:pointer-events-auto group-focus-within:opacity-100 group-hover:pointer-events-auto group-hover:opacity-100"
			>
				<Button
					size="sm"
					class="!p-2"
					:aria-label="formatMessage(commonMessages.removeImageButton)"
					@click="emit('remove')"
				>
					<XIcon />
				</Button>
			</div>
		</div>
		<div class="flex flex-col gap-1.5">
			<Button type="outlined" @click="emit('upload')">
				<UploadIcon />
				{{ formatMessage(messages.upload) }}
			</Button>
			<Button
				type="outlined"
				:disabled="randomizing"
				class="disabled:!cursor-default"
				@click="emit('randomize')"
			>
				<SpinnerIcon v-if="randomizing" class="animate-spin" />
				<RefreshCwIcon v-else />
				{{ formatMessage(messages.randomize) }}
			</Button>
			<Button type="outlined" @click="emit('customize')">
				<PaletteIcon />
				{{ formatMessage(messages.customize) }}
			</Button>
		</div>
	</div>
</template>
