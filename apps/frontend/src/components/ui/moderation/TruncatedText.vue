<template>
	<span
		ref="element"
		v-tooltip="tooltip"
		class="block min-w-0"
		:class="multiline ? 'line-clamp-3 break-words' : 'truncate'"
		@mouseenter="measure"
	>
		<slot>{{ text }}</slot>
	</span>
</template>

<script setup lang="ts">
import { truncatedTooltip } from '@modrinth/ui'

/** Text that shows its full content in a tooltip when it is cut off. */
const props = defineProps<{
	text: string
	/** Wraps up to three lines before cutting off, instead of one. */
	multiline?: boolean
}>()

const element = useTemplateRef<HTMLElement>('element')
const tooltip = ref<string>()

function measure() {
	tooltip.value = truncatedTooltip(element.value, props.text)
}
</script>
