<template>
	<li
		class="shadow-card flex min-w-0 cursor-pointer flex-wrap items-center gap-x-4 gap-y-2 rounded-2xl border border-solid border-surface-4 bg-surface-3 p-4 transition-[border-color,filter] hover:brightness-125"
		@click="emit('open')"
	>
		<div class="flex min-w-0 flex-wrap items-center gap-2">
			<slot name="heading" />
		</div>
		<div class="flex flex-wrap items-center gap-2 sm:ml-auto">
			<slot name="counts" />
			<div v-if="$slots.actions" class="shrink-0" @click.stop>
				<slot name="actions" />
			</div>
		</div>
		<div
			class="flex w-full min-w-0 flex-wrap items-center gap-x-1.5 gap-y-1 text-sm text-secondary"
		>
			<slot />
		</div>
	</li>
</template>

<script setup lang="ts">
const emit = defineEmits<{ open: [] }>()
</script>
