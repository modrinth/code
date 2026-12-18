<script setup lang="ts">
import { computed, ref } from 'vue'

import { useScrollIndicator } from '#ui/composables/scroll-indicator'

const FADE_SIZE = '1.5rem'

const container = ref<HTMLElement | null>(null)
const { showTopFade, showBottomFade } = useScrollIndicator(container)

const maskStyle = computed(() => {
	const top = showTopFade.value ? FADE_SIZE : '0px'
	const bottom = showBottomFade.value ? FADE_SIZE : '0px'
	const mask = `linear-gradient(to bottom, transparent, #000 ${top}, #000 calc(100% - ${bottom}), transparent)`
	return { maskImage: mask, WebkitMaskImage: mask }
})
</script>

<template>
	<div ref="container" class="overflow-y-auto" :style="maskStyle">
		<slot />
	</div>
</template>
