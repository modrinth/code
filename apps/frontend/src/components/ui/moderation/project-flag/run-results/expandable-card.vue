<template>
	<li class="list-none rounded-xl border border-solid border-surface-5 bg-surface-2">
		<button
			type="button"
			class="flex !w-full flex-wrap items-center justify-between gap-x-6 gap-y-2 px-3 py-2.5 text-left"
			:aria-expanded="open"
			@click="emit('toggle')"
		>
			<span class="flex min-w-0 grow basis-64 items-center gap-2">
				<ChevronRightIcon
					class="size-4 shrink-0 text-secondary transition-transform"
					:class="{ 'rotate-90': open }"
					aria-hidden="true"
				/>
				<slot name="title" />
			</span>
			<span class="flex flex-wrap items-center gap-x-5 gap-y-1 text-sm text-secondary">
				<slot name="stats" />
			</span>
		</button>
		<div
			v-if="open"
			class="flex flex-col gap-4 border-0 border-t border-solid border-surface-5 p-3"
		>
			<slot />
		</div>
	</li>
</template>

<script setup lang="ts">
import { ChevronRightIcon } from '@modrinth/assets'

defineProps<{ open: boolean }>()
const emit = defineEmits<{ toggle: [] }>()
</script>
