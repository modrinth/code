<template>
	<span class="oauth-provider-last-sign-in-badge">{{ formatMessage(lastSignInLabel) }}</span>
</template>

<script setup lang="ts">
import { defineMessage, useVIntl } from '#ui/composables/i18n.ts'

const { formatMessage } = useVIntl()
const lastSignInLabel = defineMessage({
	id: 'auth.sign-in.last-sign-in',
	defaultMessage: 'Last used',
})
</script>

<style scoped lang="scss">
.oauth-provider-last-sign-in-badge {
	position: absolute;
	top: -0.75rem;
	right: 0.25rem;
	z-index: 1;
	border-radius: 9999px;
	background-color: var(--surface-3);
	color: var(--color-green);
	border: 1px solid var(--color-green);
	padding: 0.125rem 0.375rem;
	font-size: 0.75rem;
	font-weight: 600;
	line-height: 1;
	pointer-events: none;
}
.oauth-provider-last-sign-in-badge::before {
	content: '';
	inset: 0;
	border-radius: inherit;
	background-color: var(--color-green-highlight);
	position: absolute;
	z-index: 0;
}
</style>
