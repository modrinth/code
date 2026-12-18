<template>
	<NewModal ref="modal" header="Save thresholds to rules" :disable-close="save.isPending.value">
		<div class="flex w-[40rem] max-w-full flex-col gap-3">
			<p v-if="prepare.isPending.value" class="m-0 flex items-center gap-2 text-secondary">
				<LoaderCircleIcon class="size-4 animate-spin" aria-hidden="true" /> Loading the saved rules…
			</p>
			<p v-else-if="prepare.error.value" role="alert" class="m-0 text-sm text-red">
				Could not prepare the changes. {{ prepare.error.value.message }}
			</p>
			<template v-else-if="prepare.data.value">
				<p class="m-0 text-sm text-secondary">
					These values replace the thresholds in each rule's
					<code>const thresholds</code> map. Turn tuning off in FlagBuilder and start a new run
					before deploying.
				</p>
				<div v-if="diff.length" class="flex max-h-[50vh] flex-col gap-3 overflow-auto">
					<section v-for="change in diff" :key="change.id" class="min-w-0">
						<h3 class="m-0 mb-1 text-sm font-medium">{{ change.name }}</h3>
						<pre
							class="m-0 overflow-auto rounded-lg bg-surface-2 p-3 font-mono text-xs"
						><template v-for="line in change.lines" :key="line.number"><span class="block text-secondary">@@ {{ line.number }} @@</span><span class="block text-red">- {{ line.before }}</span><span class="block text-green">+ {{ line.after }}</span></template></pre>
					</section>
				</div>
				<p v-else class="m-0 text-sm text-secondary">The saved rules already use these values.</p>
			</template>
			<p v-if="save.error.value" role="alert" class="m-0 text-sm text-red">
				Could not save thresholds. {{ save.error.value.message }}
			</p>
			<div class="flex justify-end gap-2">
				<Button :disabled="save.isPending.value" @click="modal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="!diff.length || prepare.isPending.value"
					:loading="save.isPending.value"
					@click="prepare.data.value && save.mutate(prepare.data.value)"
				>
					Save thresholds
				</Button>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import { LoaderCircleIcon } from '@modrinth/assets'
import { Button, injectModrinthClient, injectNotificationManager, NewModal } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'

import {
	projectFlagProjectContextQueryKey,
	projectFlagRuleQueryOptions,
} from '~/composables/queries/project-flag'

import type { RuleThresholds } from '../../resolve-checks'
import { updateThresholdSource } from './threshold-source'

type RuleChange = { id: string; name: string; before: string; after: string; updatedAt: string }

const modal = useTemplateRef<InstanceType<typeof NewModal>>('modal')
const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const queryClient = useQueryClient()
const { addNotification } = injectNotificationManager()

const prepare = useMutation({
	mutationFn: async (values: RuleThresholds) => {
		const changes = await Promise.all(
			Object.entries(values).map(async ([id, thresholds]): Promise<RuleChange> => {
				const rule = await queryClient.fetchQuery({
					...projectFlagRuleQueryOptions(client, id),
					staleTime: 0,
				})
				const before = rule.params.expression
				try {
					return {
						id,
						name: rule.name,
						updatedAt: rule.updated_at,
						before,
						after: updateThresholdSource(before, thresholds ?? {}),
					}
				} catch (error) {
					throw new Error(`${rule.name}: ${error instanceof Error ? error.message : String(error)}`)
				}
			}),
		)
		return changes.filter(({ before, after }) => before !== after)
	},
})

const save = useMutation({
	mutationFn: async (changes: RuleChange[]) => {
		for (const change of changes) {
			const current = await api.get(change.id)
			if (current.params.expression === change.after) continue
			if (current.updated_at !== change.updatedAt || current.params.expression !== change.before) {
				throw new Error(`${current.name} changed while you were reviewing. Open this again.`)
			}
			try {
				const saved = await api.update(current.id, {
					name: current.name,
					params: { ...current.params, expression: change.after },
				})
				queryClient.setQueryData(projectFlagRuleQueryOptions(client, saved.id).queryKey, saved)
			} catch (error) {
				throw new Error(
					`${current.name}: ${error instanceof Error ? error.message : String(error)}`,
				)
			}
		}
	},
	onSettled: () =>
		Promise.all([
			queryClient.invalidateQueries({ queryKey: ['moderation', 'project-flag', 'rules'] }),
			queryClient.invalidateQueries({ queryKey: projectFlagProjectContextQueryKey }),
		]),
})

watch(
	save.isSuccess,
	(success) => {
		if (!success) return
		modal.value?.hide()
		addNotification({ type: 'success', title: 'Rule thresholds saved' })
	},
	{ flush: 'post' },
)

const diff = computed(() =>
	(prepare.data.value ?? []).map(({ id, name, before, after }) => {
		const newLines = after.split('\n')
		return {
			id,
			name,
			lines: before
				.split('\n')
				.flatMap((line, index) =>
					line === newLines[index]
						? []
						: [{ number: index + 1, before: line, after: newLines[index] }],
				),
		}
	}),
)

function show(thresholds: RuleThresholds, event?: MouseEvent) {
	save.reset()
	prepare.reset()
	prepare.mutate(thresholds)
	modal.value?.show(event)
}

defineExpose({ show })
</script>
