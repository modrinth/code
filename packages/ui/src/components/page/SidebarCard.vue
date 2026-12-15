<script setup lang="ts">
import { injectPageContext } from '../../providers'

const { hierarchicalSidebarAvailable } = injectPageContext()

defineProps<{
	title: string
}>()
</script>
<template>
	<div
		class="flex flex-col gap-3 p-4"
		:class="{
			'card-surface mb-4 last:mb-0': !hierarchicalSidebarAvailable,
		}"
	>
		<h2 class="m-0 text-lg font-semibold leading-none text-contrast">{{ title }}</h2>
		<slot />
	</div>
</template>
