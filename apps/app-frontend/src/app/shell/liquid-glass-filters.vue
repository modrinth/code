<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'

import {
	getLiquidGlassDisplacementMaps,
	type LiquidGlassDisplacementMaps,
	supportsBackdropUrlDisplacement,
} from './liquid-glass-displacement'

const maps = ref<LiquidGlassDisplacementMaps | null>(null)
let cleanupMediaListeners: (() => void) | undefined

const filterSpecs = computed(() => {
	if (!maps.value) return []
	return [
		{ id: 'lg-refract-pill', href: maps.value.pill, scaleR: 16, scaleG: 13.5, scaleB: 11 },
		{ id: 'lg-refract-panel', href: maps.value.panel, scaleR: 18, scaleG: 15.5, scaleB: 13 },
		{ id: 'lg-refract-chip', href: maps.value.chip, scaleR: 12, scaleG: 10, scaleB: 8 },
	]
})

function syncRefractionAttribute() {
	if (typeof document === 'undefined') return
	document.documentElement.dataset.lgRefraction =
		maps.value && supportsBackdropUrlDisplacement() ? 'on' : 'off'
}

onMounted(() => {
	if (!/Chrome\/|Edg\//.test(navigator.userAgent)) {
		document.documentElement.dataset.lgRefraction = 'off'
		return
	}

	maps.value = getLiquidGlassDisplacementMaps()
	syncRefractionAttribute()

	const queries = [
		window.matchMedia('(prefers-reduced-transparency: reduce)'),
		window.matchMedia('(prefers-contrast: more)'),
		window.matchMedia('(prefers-reduced-motion: reduce)'),
	]
	for (const query of queries) {
		query.addEventListener('change', syncRefractionAttribute)
	}
	cleanupMediaListeners = () => {
		for (const query of queries) {
			query.removeEventListener('change', syncRefractionAttribute)
		}
	}
})

onUnmounted(() => {
	cleanupMediaListeners?.()
	if (typeof document !== 'undefined') {
		delete document.documentElement.dataset.lgRefraction
	}
})
</script>

<template>
	<svg
		v-if="filterSpecs.length > 0"
		class="lg-svg-defs"
		width="0"
		height="0"
		aria-hidden="true"
		focusable="false"
	>
		<defs>
			<filter
				v-for="spec in filterSpecs"
				:id="spec.id"
				:key="spec.id"
				x="0%"
				y="0%"
				width="100%"
				height="100%"
				color-interpolation-filters="sRGB"
			>
				<feImage
					:href="spec.href"
					x="0%"
					y="0%"
					width="100%"
					height="100%"
					preserveAspectRatio="none"
					result="dispMap"
				/>
				<feDisplacementMap
					in="SourceGraphic"
					in2="dispMap"
					:scale="spec.scaleR"
					xChannelSelector="R"
					yChannelSelector="G"
					result="dispR"
				/>
				<feColorMatrix
					in="dispR"
					type="matrix"
					values="1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0"
					result="rOnly"
				/>
				<feDisplacementMap
					in="SourceGraphic"
					in2="dispMap"
					:scale="spec.scaleG"
					xChannelSelector="R"
					yChannelSelector="G"
					result="dispG"
				/>
				<feColorMatrix
					in="dispG"
					type="matrix"
					values="0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0"
					result="gOnly"
				/>
				<feDisplacementMap
					in="SourceGraphic"
					in2="dispMap"
					:scale="spec.scaleB"
					xChannelSelector="R"
					yChannelSelector="G"
					result="dispB"
				/>
				<feColorMatrix
					in="dispB"
					type="matrix"
					values="0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0"
					result="bOnly"
				/>
				<feBlend in="rOnly" in2="gOnly" mode="screen" result="rg" />
				<feBlend in="rg" in2="bOnly" mode="screen" />
			</filter>
		</defs>
	</svg>
</template>

<style scoped>
.lg-svg-defs {
	position: fixed;
	pointer-events: none;
	opacity: 0;
	overflow: hidden;
}
</style>
