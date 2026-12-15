<template>
	<span
		v-tooltip="tooltip ?? severityLabels[severity]"
		role="img"
		:aria-label="severityLabels[severity]"
		class="inline-flex shrink-0"
		:class="presentation.class"
	>
		<component :is="presentation.icon" class="size-4" aria-hidden="true" />
	</span>
</template>

<script setup lang="ts">
import {
	CircleAlertIcon,
	CircleDashedIcon,
	OctagonAlertIcon,
	ShieldAlertIcon,
} from '@modrinth/assets'
import type { Component } from 'vue'

import { type Severity, severityLabels } from './issue-severity'

const props = defineProps<{
	severity: Severity
	/** Shown on hover instead of the severity's name. */
	tooltip?: string
}>()

const severityPresentation: Record<Severity, { icon: Component; class: string }> = {
	critical: { icon: ShieldAlertIcon, class: 'text-red' },
	high: { icon: OctagonAlertIcon, class: 'text-orange' },
	low: { icon: CircleAlertIcon, class: 'text-primary' },
	unrated: { icon: CircleDashedIcon, class: 'text-secondary' },
}

const presentation = computed(() => severityPresentation[props.severity])
</script>
