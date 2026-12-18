<script setup lang="ts">
import { useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

defineProps<{
	label: string
	clearable?: boolean
}>()

const emit = defineEmits<{
	clear: []
}>()

const { formatMessage } = useVIntl()
</script>

<template>
	<section class="px-4 py-2">
		<div class="mb-2 flex h-6 items-center gap-2">
			<h3 class="m-0 min-w-0 flex-1 truncate text-base font-semibold text-contrast">
				{{ label }}
			</h3>
			<slot name="action" />
			<button
				v-if="clearable"
				type="button"
				class="cursor-pointer rounded border-none bg-transparent px-1 text-sm font-medium text-secondary transition-colors hover:text-contrast"
				@click="emit('clear')"
			>
				{{ formatMessage(commonMessages.clearButton) }}
			</button>
		</div>
		<slot />
	</section>
</template>
