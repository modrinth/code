<script setup lang="ts">
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import type { ExclusionScope } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'
import FilterChip from './FilterChip.vue'

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()

const messages = defineMessages({
	title: {
		id: 'browse.filters.exclusion-scope',
		defaultMessage: 'Exclusion scope',
	},
	version: {
		id: 'browse.filters.exclusion-scope.version',
		defaultMessage: 'Matching versions',
	},
	project: {
		id: 'browse.filters.exclusion-scope.project',
		defaultMessage: 'Entire projects',
	},
	versionDescription: {
		id: 'browse.filters.exclusion-scope.version-description',
		defaultMessage: 'Exclusions apply to versions that match your other filters.',
	},
	projectDescription: {
		id: 'browse.filters.exclusion-scope.project-description',
		defaultMessage:
			'Hide projects that support any excluded loader or category, even if other versions match your search.',
	},
})

const options: { id: ExclusionScope; label: typeof messages.version }[] = [
	{ id: 'version', label: messages.version },
	{ id: 'project', label: messages.project },
]

function selectScope(scope: ExclusionScope) {
	if (filters.exclusionScope.value === scope) return
	filters.exclusionScope.value = scope
	filters.notifyChange()
}
</script>

<template>
	<section class="px-4 py-2">
		<div class="mb-2 flex h-6 items-center gap-2">
			<h3 class="m-0 min-w-0 flex-1 truncate text-base font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
			</h3>
		</div>
		<div
			role="radiogroup"
			:aria-label="formatMessage(messages.title)"
			class="flex flex-wrap gap-1.5"
		>
			<FilterChip
				v-for="option in options"
				:key="option.id"
				role="radio"
				:aria-checked="filters.exclusionScope.value === option.id"
				:label="formatMessage(option.label)"
				:state="filters.exclusionScope.value === option.id ? 'included' : 'off'"
				@toggle="selectScope(option.id)"
			/>
		</div>
		<p class="m-0 mt-2 text-sm text-secondary">
			{{
				formatMessage(
					filters.exclusionScope.value === 'project'
						? messages.projectDescription
						: messages.versionDescription,
				)
			}}
		</p>
	</section>
</template>
