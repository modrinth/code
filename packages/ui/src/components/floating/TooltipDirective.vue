<script setup lang="ts">
import { activeTooltip, nestedTooltip } from '../../providers/tooltip'
import Tooltip from './Tooltip.vue'
</script>
<template>
	<Tooltip
		:reference="activeTooltip.reference"
		:text="activeTooltip.text"
		:content="activeTooltip.content"
		:placement="activeTooltip.placement"
		:theme="activeTooltip.theme"
		:panel-class="activeTooltip.panelClass"
		:interactive="activeTooltip.interactive"
	/>
	<Tooltip
		:reference="nestedTooltip.reference"
		:text="nestedTooltip.text"
		:placement="nestedTooltip.placement"
	/>
</template>
