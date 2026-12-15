<template>
	<div class="smart-clickable" :class="{ 'smart-clickable--has-clickable': !!$slots.clickable }">
		<slot name="clickable" />
		<div
			v-bind="$attrs"
			class="smart-clickable__contents"
			:class="{
				'smart-clickable__contents--disabled': disabled,
				'pointer-events-none': !!$slots.clickable && !disabled,
			}"
		>
			<slot />
		</div>
	</div>
</template>

<script setup lang="ts">
defineProps<{
	disabled?: boolean
}>()

defineOptions({
	inheritAttrs: false,
})
</script>
<style scoped>
/* flattened from former scss so that :deep worked properly */
.smart-clickable {
	display: grid;
}

.smart-clickable > * {
	grid-area: 1 / 1;
}

.smart-clickable .smart-clickable__contents :deep(.smart-clickable\:allow-pointer-events) {
	pointer-events: all;
}

.smart-clickable .smart-clickable__contents :deep(.ease-brightness) {
	opacity: 1;
	transition: opacity 0.125s ease-out;
}

.smart-clickable.smart-clickable--has-clickable .smart-clickable__contents {
	transition: scale 0.125s ease-out;
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:hover
	+ .smart-clickable__contents
	:deep(.smart-clickable\:underline-on-hover),
.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.smart-clickable\:underline-on-hover),
.smart-clickable.smart-clickable--has-clickable
	.smart-clickable__contents:hover:not(:has(:any-link:hover, button:hover))
	:deep(.smart-clickable\:underline-on-hover) {
	text-decoration: underline;
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:hover
	+ .smart-clickable__contents
	:deep(.smart-clickable\:highlight-on-hover),
.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.smart-clickable\:highlight-on-hover),
.smart-clickable.smart-clickable--has-clickable
	.smart-clickable__contents:hover:not(:has(:any-link:hover, button:hover))
	:deep(.smart-clickable\:highlight-on-hover) {
	filter: brightness(var(--hover-brightness, 1.25));
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:hover
	+ .smart-clickable__contents
	:deep(.smart-clickable\:surface-4-on-hover),
.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.smart-clickable\:surface-4-on-hover),
.smart-clickable.smart-clickable--has-clickable
	.smart-clickable__contents:hover:not(:has(:any-link:hover, button:hover))
	:deep(.smart-clickable\:surface-4-on-hover) {
	@apply bg-surface-4;
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:hover
	+ .smart-clickable__contents
	:deep(.smart-clickable\:surface-5-on-hover),
.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.smart-clickable\:surface-5-on-hover),
.smart-clickable.smart-clickable--has-clickable
	.smart-clickable__contents:hover:not(:has(:any-link:hover, button:hover))
	:deep(.smart-clickable\:surface-5-on-hover) {
	@apply bg-surface-5;
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:hover
	+ .smart-clickable__contents
	:deep(.ease-brightness),
.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.ease-brightness),
.smart-clickable.smart-clickable--has-clickable
	.smart-clickable__contents:hover:not(:has(:any-link:hover, button:hover))
	:deep(.ease-brightness) {
	opacity: 0.85;
	transition: opacity 0.125s ease-out;
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:focus-visible
	+ .smart-clickable__contents
	:deep(.smart-clickable\:outline-on-focus) {
	outline: 0.25rem solid var(--color-focus-ring);
}

.smart-clickable.smart-clickable--has-clickable
	:first-child:active
	+ .smart-clickable__contents:not(.smart-clickable__contents--disabled) {
	scale: var(--active-scale, 0.98);
}
</style>
