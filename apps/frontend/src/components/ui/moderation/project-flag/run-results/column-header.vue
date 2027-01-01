<template>
	<span
		class="inline-flex items-center gap-1 font-semibold"
		:class="{ 'text-contrast': sortColumn === column.key }"
	>
		<span>{{ column.label }}</span>
		<template v-if="column.enableSorting && sortColumn === column.key">
			<ChevronUpIcon v-if="sortDirection === 'asc'" class="size-4 shrink-0" aria-hidden="true" />
			<ChevronDownIcon v-else class="size-4 shrink-0" aria-hidden="true" />
		</template>
	</span>
</template>

<script setup lang="ts">
import { ChevronDownIcon, ChevronUpIcon } from '@modrinth/assets'
import type { SortDirection, TableColumn } from '@modrinth/ui'

/** A table header label that wraps instead of truncating, so columns stay as narrow as their content. */
defineProps<{
	column: TableColumn
	sortColumn: string | undefined
	sortDirection: SortDirection
}>()
</script>
