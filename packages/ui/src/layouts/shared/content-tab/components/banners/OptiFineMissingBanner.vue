<template>
	<Admonition type="warning" :header="formatMessage(messages.header)" inline-actions>
		{{ formatMessage(messages.body, { gameVersion }) }}
		<template #actions>
			<Button type="colored" color="orange" @click="emit('add')">
				<PlusIcon aria-hidden="true" />
				{{ formatMessage(messages.addButton) }}
			</Button>
		</template>
	</Admonition>
</template>

<script setup lang="ts">
import { PlusIcon } from '@modrinth/assets'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button } from '#ui/components/base/buttons'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

defineProps<{
	gameVersion: string
}>()

const emit = defineEmits<{
	(e: 'add'): void
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'content.optifine-missing-banner.header',
		defaultMessage: 'OptiFine isn’t installed',
	},
	body: {
		id: 'content.optifine-missing-banner.body',
		defaultMessage: 'Your shaders won’t load until you add OptiFine for Minecraft {gameVersion}.',
	},
	addButton: {
		id: 'content.optifine-missing-banner.add-button',
		defaultMessage: 'Add OptiFine',
	},
})
</script>
