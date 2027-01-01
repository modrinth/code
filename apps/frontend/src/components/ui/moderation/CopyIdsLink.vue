<template>
	<button
		type="button"
		class="m-0 cursor-pointer border-none bg-transparent p-0 text-sm text-secondary hover:underline disabled:cursor-not-allowed disabled:opacity-50"
		:disabled="disabled || copying"
		@click="copyIds"
	>
		{{ copying ? 'Copying IDs…' : 'Copy IDs' }}
	</button>
</template>

<script setup lang="ts">
import { injectNotificationManager } from '@modrinth/ui'
import { ref } from 'vue'

const props = defineProps<{
	/** Loads every project ID to copy, as a comma-separated list. */
	fetchIds: () => Promise<string[]>
	disabled?: boolean
}>()

const { addNotification } = injectNotificationManager()
const copying = ref(false)

async function copyIds() {
	copying.value = true
	try {
		const ids = await props.fetchIds()
		await navigator.clipboard.writeText(ids.join(', '))
		addNotification({
			title: `Copied ${ids.length.toLocaleString('en-US')} project ${ids.length === 1 ? 'ID' : 'IDs'}`,
			type: 'success',
		})
	} catch {
		addNotification({ title: 'Could not copy project IDs', type: 'error' })
	} finally {
		copying.value = false
	}
}
</script>
