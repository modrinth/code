<template>
	<TagItem
		v-if="count > 0"
		v-tooltip="'Projects with scan errors'"
		style="--_color: var(--color-red)"
	>
		<XCircleIcon aria-hidden="true" />
		<span>{{ label }}</span>
	</TagItem>
</template>

<script setup lang="ts">
import { XCircleIcon } from '@modrinth/assets'
import { TagItem } from '@modrinth/ui'

const props = defineProps<{ count: number; scanned?: number }>()
const formatter = new Intl.NumberFormat('en-US', { style: 'percent' })
const label = computed(() => {
	const { count, scanned } = props
	const errors = `${count.toLocaleString('en-US')} scan ${count === 1 ? 'error' : 'errors'}`
	if (scanned === undefined) return errors
	return `${errors} (${formatter.format(scanned ? count / scanned : 0)})`
})
</script>
