<script setup lang="ts">
import { XIcon } from '@modrinth/assets'
import { BrowseSidebar, commonMessages, IconButton, useVIntl } from '@modrinth/ui'

defineProps<{
	lockedBy?: string | null
}>()

const menuOpen = defineModel<boolean>('menuOpen', { default: false })

const { formatMessage } = useVIntl()

function closeFiltersMenu(event: MouseEvent) {
	menuOpen.value = false
	const ownerWindow = (event.currentTarget as Element | null)?.ownerDocument.defaultView
	ownerWindow?.scrollTo({ top: 0, behavior: 'instant' as ScrollBehavior })
}
</script>

<template>
	<slot name="prepend" />

	<div v-if="menuOpen" class="fixed inset-0 z-40 bg-surface-1" />

	<div
		class="flex flex-col gap-3"
		:class="{
			'fixed inset-0 z-50 m-4 mb-0 overflow-auto rounded-t-3xl bg-surface-3': menuOpen,
		}"
	>
		<div
			v-if="menuOpen"
			class="sticky top-0 z-10 mx-1 flex items-center justify-between gap-3 border-0 border-b-[1px] border-solid border-divider bg-surface-3 px-6 py-4"
		>
			<h3 class="m-0 text-lg text-contrast">{{ formatMessage(commonMessages.filtersLabel) }}</h3>
			<IconButton :label="formatMessage(commonMessages.closeButton)" @click="closeFiltersMenu">
				<XIcon aria-hidden="true" />
			</IconButton>
		</div>

		<BrowseSidebar :locked-by="lockedBy" :variant="menuOpen ? 'flat' : 'cards'" />
	</div>
</template>
