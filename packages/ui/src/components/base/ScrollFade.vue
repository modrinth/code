<script setup lang="ts">
import { computed, ref } from 'vue'

import { useScrollIndicator } from '#ui/composables/scroll-indicator'

const props = withDefaults(
	defineProps<{
		disabled?: boolean
		size?: string
	}>(),
	{ size: '1.5rem' },
)

const container = ref<HTMLElement | null>(null)
const { showTopFade, showBottomFade } = useScrollIndicator(container)

const fadeStyle = computed(() => ({
	'--scroll-fade-top': !props.disabled && showTopFade.value ? props.size : '0px',
	'--scroll-fade-bottom': !props.disabled && showBottomFade.value ? props.size : '0px',
}))
</script>

<template>
	<div ref="container" class="scroll-fade overflow-y-auto" :style="fadeStyle">
		<slot />
	</div>
</template>

<style scoped>
@property --scroll-fade-top {
	syntax: '<length>';
	inherits: false;
	initial-value: 0px;
}

@property --scroll-fade-bottom {
	syntax: '<length>';
	inherits: false;
	initial-value: 0px;
}

.scroll-fade {
	mask-image: linear-gradient(
		to bottom,
		transparent,
		#000 var(--scroll-fade-top),
		#000 calc(100% - var(--scroll-fade-bottom)),
		transparent
	);
	transition:
		max-height 200ms cubic-bezier(0, 0, 0.2, 1),
		--scroll-fade-top 150ms ease-out,
		--scroll-fade-bottom 150ms ease-out;
}

@media (prefers-reduced-motion) {
	.scroll-fade {
		transition: none;
	}
}
</style>
