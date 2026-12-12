import type { CreateProjectFlagRuleRequest, ProjectFlagRule } from '@modrinth/api-client'
import { injectModrinthClient, injectNotificationManager } from '@modrinth/ui'
import { useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'

import {
	projectFlagProjectContextQueryKey,
	projectFlagRuleQueryOptions,
} from '~/composables/queries/project-flag'

const FETCH_PAGE_SIZE = 100
const queryKey = ['moderation', 'project-flag', 'rules'] as const
const deleteRuleKey = [...queryKey, 'delete'] as const
type RuleToDelete = Pick<ProjectFlagRule, 'id' | 'name'>

export function getRuleNameError(name: string) {
	if (!name.trim()) return 'Enter a rule name.'
	if (Array.from(name).length > 1023) return 'The name must be at most 1,023 characters.'
	return ''
}

export function useRuleList(active: () => boolean) {
	const api = injectModrinthClient().labrinth.project_flags_internal
	const { data, isPending, isError, error, isFetching, refetch } = useQuery({
		queryKey,
		queryFn: async ({ signal }) => {
			const rules: ProjectFlagRule[] = []
			for (let offset = 0; ; offset += FETCH_PAGE_SIZE) {
				signal.throwIfAborted()
				const page = await api.list({ limit: FETCH_PAGE_SIZE, offset })
				rules.push(...page)
				if (page.length < FETCH_PAGE_SIZE) return rules
			}
		},
		enabled: computed(() => active()),
	})
	const pendingRuleIds = useMutationState({
		filters: { mutationKey: deleteRuleKey, exact: true, status: 'pending' },
		select: (mutation) => (mutation.state.variables as RuleToDelete).id,
	})
	const rules = computed(() =>
		(data.value ?? []).filter((rule) => !pendingRuleIds.value.includes(rule.id)),
	)
	return { data, isPending, isError, error, isFetching, refetch, rules }
}

export function useRules(active: () => boolean) {
	const client = injectModrinthClient()
	const api = client.labrinth.project_flags_internal
	const queryClient = useQueryClient()
	const notificationManager = injectNotificationManager()
	const ruleList = useRuleList(active)

	const { mutate: deleteRule } = useMutation({
		mutationKey: deleteRuleKey,
		networkMode: 'always',
		retry: false,
		mutationFn: ({ id }: RuleToDelete) => api.delete(id),
		onSuccess: async (_, { id, name }) => {
			await queryClient.cancelQueries({ queryKey })
			queryClient.removeQueries({ queryKey: projectFlagRuleQueryOptions(client, id).queryKey })
			queryClient.setQueryData<ProjectFlagRule[]>(queryKey, (rules) =>
				rules?.filter((rule) => rule.id !== id),
			)
			notificationManager.addNotification({
				type: 'success',
				title: 'Rule deleted',
				text: `“${name}” was deleted.`,
			})
			void queryClient.invalidateQueries({ queryKey })
		},
		onError: (error) => {
			notificationManager.addNotification({
				type: 'error',
				title: 'Could not delete the rule',
				text: error.message,
			})
			void queryClient.invalidateQueries({ queryKey })
		},
	})

	return { ...ruleList, deleteRule }
}

export function useSaveRule() {
	const client = injectModrinthClient()
	const api = client.labrinth.project_flags_internal
	const queryClient = useQueryClient()
	return useMutation({
		mutationFn: ({ id, body }: { id: string | undefined; body: CreateProjectFlagRuleRequest }) =>
			id === undefined ? api.create(body) : api.update(id, body),
		onSuccess: async (rule, { id }) => {
			await queryClient.cancelQueries({ queryKey })
			queryClient.setQueryData<ProjectFlagRule[]>(queryKey, (previous) =>
				id === undefined
					? previous && [rule, ...previous.filter((entry) => entry.id !== rule.id)]
					: previous?.map((entry) => (entry.id === rule.id ? rule : entry)),
			)
			queryClient.setQueryData(projectFlagRuleQueryOptions(client, rule.id).queryKey, rule)
			await Promise.all([
				queryClient.invalidateQueries({ queryKey }),
				queryClient.resetQueries({ queryKey: projectFlagProjectContextQueryKey }),
			])
		},
	})
}
