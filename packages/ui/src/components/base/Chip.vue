<script setup lang="ts">
import type { Component } from 'vue'

import { CHIP_CLASS } from './chip'

defineProps<{
	icon?: Component
	iconColor?: string
}>()
</script>

<template>
	<span :class="[CHIP_CLASS, 'border-surface-5 bg-transparent text-primary']">
		<component
			:is="icon"
			v-if="icon"
			class="size-4 shrink-0"
			:class="!iconColor && 'text-secondary'"
			:style="iconColor ? { color: iconColor } : undefined"
			aria-hidden="true"
		/>
		<span class="truncate"><slot /></span>
	</span>
</template>
