<script setup lang="ts">
import { renderHighlightedString, renderString } from '@modrinth/utils'
import { computed } from 'vue'

defineOptions({ inheritAttrs: false })

const props = withDefaults(
	defineProps<{
		html?: string
		markdown?: string
		highlight?: boolean
		as?: string
	}>(),
	{
		html: undefined,
		markdown: undefined,
		highlight: true,
		as: 'div',
	},
)

const renderedHtml = computed(() => {
	if (props.html !== undefined) return props.html
	if (props.markdown !== undefined) {
		return props.highlight ? renderHighlightedString(props.markdown) : renderString(props.markdown)
	}
	return undefined
})
</script>

<template>
	<div
		v-if="renderedHtml !== undefined"
		class="markdown-body"
		v-bind="$attrs"
		v-html="renderedHtml"
	/>
	<component :is="as" v-else class="markdown-body" v-bind="$attrs">
		<slot />
	</component>
</template>

<style scoped>
/* Use flat `.markdown-body :deep(...)` selectors — nesting `:deep()` inside
   `.markdown-body { }` is rewritten incorrectly by the Vue scoped compiler. */
.markdown-body :deep(h1:first-child) {
	@apply mt-0 pt-0;
}

.markdown-body :deep(:is(blockquote, details, dl, ol, p, code, pre, table, ul)) {
	@apply mt-0 mb-4;
}

.markdown-body :deep(:is(li, p)) {
	@apply p-0 leading-normal;
}

.markdown-body :deep(h1) {
	@apply block;
}

.markdown-body :deep(:is(h1, h2, h3, h4)) {
	@apply text-contrast;
}

.markdown-body :deep(:is(h1, h2)) {
	@apply border-b border-surface-5 px-0 pt-2.5 pb-[5px];
}

.markdown-body :deep(h4) {
	@apply mt-5 mb-3;
}

.markdown-body :deep(:is(h1, h2, h3, h4, h5, h6, li, p)) {
	@apply break-words;
	overflow-wrap: anywhere;
}

.markdown-body :deep(:is(h1, h2, h3, h4, h5, h6)) {
	@apply font-semibold;
}

.markdown-body :deep(blockquote) {
	@apply text-primary mx-0 border-l-[0.25em] border-surface-5 px-[1em] py-0;
}

.markdown-body :deep(a) {
	@apply cursor-pointer text-blue;
}

.markdown-body :deep(a:focus-visible),
.markdown-body :deep(a:hover) {
	@apply brightness-[1.2] no-underline;
}

.markdown-body :deep(a:active) {
	@apply brightness-110 no-underline;
}

.markdown-body :deep(a:active > img) {
	@apply scale-[0.98];
}

.markdown-body :deep(img) {
	@apply inline-block max-w-full;
}

.markdown-body :deep(img:not([height])) {
	@apply h-auto;
}

.markdown-body :deep(pre) {
	@apply mt-4 overflow-x-auto rounded-xl border border-surface-5 bg-surface-2 p-4;
}

.markdown-body :deep(pre code) {
	@apply rounded-none border-0 bg-transparent p-0;
}

.markdown-body :deep(code) {
	@apply rounded-lg border border-surface-5 bg-surface-2 px-1.5 py-1 text-xs text-contrast;
}

.markdown-body :deep(hr) {
	@apply my-5 border-0 border-t border-surface-5;
}

.markdown-body :deep(table) {
	@apply block w-max max-w-full overflow-auto border-separate border-spacing-0 rounded-xl border border-surface-5 leading-normal;
}

.markdown-body :deep(table th) {
	@apply bg-surface-3 font-semibold;
}

.markdown-body :deep(table tr) {
	@apply bg-surface-1.5;
}

.markdown-body :deep(table tr:nth-child(2n)) {
	@apply bg-surface-1;
}

.markdown-body :deep(table :is(td, th)) {
	@apply px-3.5 py-1.5;
}

.markdown-body :deep(table :is(td, th):not(:last-of-type)) {
	@apply border-r border-surface-5;
}

.markdown-body :deep(table tr:not(:last-of-type) td),
.markdown-body :deep(table th) {
	@apply border-b border-surface-5;
}

.markdown-body :deep(details) {
	@apply grid overflow-clip rounded-xl border border-surface-5 bg-surface-3 p-2;
	grid-template-rows: min-content 0fr;
	transition: grid-template-rows 0.3s var(--ease-out-expo);
}

.markdown-body :deep(details summary) {
	@apply -m-2 flex cursor-pointer list-none items-center gap-1 border border-transparent bg-surface-4 p-2 font-semibold text-contrast hover:bg-surface-5;
}

.markdown-body :deep(details summary::-webkit-details-marker) {
	@apply hidden;
}

.markdown-body :deep(details summary::marker) {
	content: none;
}

.markdown-body :deep(details summary::before) {
	@apply size-5 shrink-0 bg-current text-primary;
	content: '';
	mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none'%3E%3Cpath d='M19 9L12 16L5 9' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E")
		center/contain no-repeat;
	-webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none'%3E%3Cpath d='M19 9L12 16L5 9' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E")
		center/contain no-repeat;
	transition: transform 0.3s ease-in-out;
}

.markdown-body :deep(details > :nth-child(n + 2)) {
	@apply mx-1;
}

.markdown-body :deep(details > :last-child:not(summary)) {
	@apply mb-1;
}

.markdown-body :deep(details::details-content) {
	@apply min-h-0 overflow-hidden;
	transition: content-visibility 0.3s allow-discrete;
}

.markdown-body :deep(details[open]) {
	@apply p-2;
	grid-template-rows: min-content 1fr;
}

.markdown-body :deep(details[open] > summary) {
	@apply mb-3 border-b-surface-5;
}

.markdown-body :deep(details[open] > summary::before) {
	@apply rotate-180;
}

@media (prefers-reduced-motion: reduce) {
	.markdown-body :deep(details),
	.markdown-body :deep(details summary),
	.markdown-body :deep(details summary::before),
	.markdown-body :deep(details::details-content) {
		transition: none;
	}
}

.markdown-body :deep(> :last-child) {
	@apply !mb-0;
}

.markdown-body :deep(:is(iframe, video)) {
	@apply aspect-video h-auto w-[850px] max-w-full;
}

@media screen and (max-width: 1280px) {
	.markdown-body :deep(:is(iframe, video)) {
		width: 100%;
	}
}

/* Keep these fully :global — :global(html) + :deep(img) collapses to `html { display: none }`. */
:global(html:not(.dark-mode, .oled-mode) .markdown-body img[src$='#gh-dark-mode-only']) {
	display: none;
}

:global(html:is(.dark-mode, .oled-mode) .markdown-body img[src$='#gh-light-mode-only']) {
	display: none;
}
</style>
