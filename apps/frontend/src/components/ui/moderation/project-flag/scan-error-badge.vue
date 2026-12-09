<template>
	<TagItem v-tooltip="'Projects with scan errors'" style="--_color: var(--color-red)">
		<XCircleIcon aria-hidden="true" />
		<span
			>{{ count.toLocaleString('en-US') }} scan {{ count === 1 ? 'error' : 'errors' }} ({{
				percentage
			}})</span
		>
	</TagItem>
</template>

<script setup lang="ts">
import { XCircleIcon } from '@modrinth/assets'
import { TagItem } from '@modrinth/ui'

const props = defineProps<{ count: number; scanned: number }>()
const formatter = new Intl.NumberFormat('en-US', { style: 'percent' })
const percentage = computed(() => formatter.format(props.scanned ? props.count / props.scanned : 0))
</script>
