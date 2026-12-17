<script setup lang="ts">
import { MoreHorizontalIcon } from '@modrinth/assets'

import { Button, ButtonGroup, IconButton } from '#ui/components/base/buttons'

import type { CardAction } from '../../types'

defineProps<{
	actions: CardAction[]
}>()

function buttonType(action: CardAction) {
	if (action.type === 'transparent') return 'quiet'
	if (action.type === 'outlined') return 'outlined'
	return action.color ? 'colored' : 'base'
}

function buttonColor(action: CardAction) {
	return buttonType(action) === 'base' ? undefined : action.color
}
</script>

<template>
	<div class="flex gap-2">
		<template v-for="action in actions" :key="action.key">
			<IconButton
				v-if="action.circular"
				v-tooltip="action.tooltip"
				:type="buttonType(action)"
				:color="buttonColor(action)"
				:label="action.label || action.tooltip || action.key"
				:disabled="action.disabled"
				@click.stop="action.onClick"
			>
				<component :is="action.icon" :class="action.iconClass" aria-hidden="true" />
			</IconButton>
			<ButtonGroup v-else>
				<Button
					v-tooltip="action.tooltip"
					class="split-transition"
					:class="{ '!rounded-r-xl': action.dropdown?.hidden }"
					:type="buttonType(action)"
					:color="buttonColor(action)"
					:disabled="action.disabled"
					animate-width
					@click.stop="action.onClick"
				>
					<component :is="action.icon" :class="action.iconClass" aria-hidden="true" />
					{{ action.label }}
				</Button>
				<IconButton
					v-if="action.dropdown"
					v-tooltip="action.disabled || action.dropdown.hidden ? undefined : action.dropdown.label"
					class="split-transition overflow-hidden"
					:class="{ 'pointer-events-none !ms-0 !w-0 !opacity-0': action.dropdown.hidden }"
					:type="buttonType(action)"
					:color="buttonColor(action)"
					:label="action.dropdown.label"
					:circular="false"
					:disabled="action.disabled || action.dropdown.hidden"
					:aria-hidden="action.dropdown.hidden || undefined"
					:tabindex="action.dropdown.hidden ? -1 : undefined"
					@pointerenter="action.dropdown.onHover?.()"
					@focus="action.dropdown.onHover?.()"
					@click.stop="action.dropdown.onClick"
				>
					<MoreHorizontalIcon aria-hidden="true" />
				</IconButton>
			</ButtonGroup>
		</template>
	</div>
</template>

<style scoped>
.split-transition {
	transition-property:
		background-color, color, box-shadow, filter, opacity, transform, border-radius, width, margin;
	transition-duration: 200ms;
	transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
}
</style>
