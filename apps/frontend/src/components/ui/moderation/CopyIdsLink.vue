<template>
	<button
		type="button"
		class="m-0 cursor-pointer border-none bg-transparent p-0 text-sm text-secondary hover:underline disabled:cursor-not-allowed disabled:opacity-50"
		:disabled="!ids.length"
		@click="copyIds"
	>
		Copy IDs
	</button>
</template>

<script setup lang="ts">
import { injectNotificationManager } from '@modrinth/ui'

const props = defineProps<{
	/** Project IDs copied to the clipboard as a comma-separated list. */
	ids: string[]
}>()

const { addNotification } = injectNotificationManager()

async function copyIds() {
	try {
		await navigator.clipboard.writeText(props.ids.join(', '))
		addNotification({
			title: `Copied ${props.ids.length.toLocaleString('en-US')} project ${props.ids.length === 1 ? 'ID' : 'IDs'}`,
			type: 'success',
		})
	} catch {
		addNotification({ title: 'Could not copy project IDs', type: 'error' })
	}
}
</script>
