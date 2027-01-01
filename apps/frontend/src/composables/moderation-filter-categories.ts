import { type DropdownFilterBarCategory, injectModrinthClient } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, type MaybeRefOrGetter, toValue } from 'vue'

import { projectFlagKeysQueryOptions } from '~/composables/queries/project-flag'
import {
	moderationFlagOptions,
	moderationProjectTypes,
	moderationSubmissionKinds,
} from '~/helpers/moderation-queue'

/**
 * Filter bar categories for the multi-select project filters every moderation view shares. Category keys match
 * the fields of `ModerationQueueFilters`, so the bar's values parse straight back into them.
 */
export function useModerationFilterCategories(selectedFlags: MaybeRefOrGetter<string[]>) {
	const client = injectModrinthClient()
	const {
		data: flagKeys,
		isPending: flagKeysPending,
		isError: flagKeysError,
	} = useQuery(projectFlagKeysQueryOptions(client))

	return computed<DropdownFilterBarCategory[]>(() => [
		{ key: 'project_types', label: 'Project type', options: moderationProjectTypes },
		{ key: 'submission_kinds', label: 'Submission', options: [...moderationSubmissionKinds] },
		{
			key: 'project_flags',
			label: 'Review flags',
			searchable: true,
			searchPlaceholder: 'Search flags',
			submenuClass: 'w-[500px]',
			emptyOptionsLabel: flagKeysError.value
				? 'Couldn’t load flags.'
				: flagKeysPending.value
					? 'Loading flags…'
					: 'No flags yet.',
			options: moderationFlagOptions(flagKeys.value ?? [], toValue(selectedFlags)),
		},
	])
}
