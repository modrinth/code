<template>
	<slot :run-options="runOptions" :busy="isDeleting || isDeploying" />

	<NewModal
		ref="deployModal"
		header="Deploy tested rules"
		:disable-close="isDeploying"
		:on-hide="closeDeploy"
	>
		<div v-if="runToDeploy" class="flex w-[32rem] max-w-full flex-col gap-4">
			<p class="m-0 break-words">
				Deploy revision <code>{{ runToDeploy.ruleset_id }}</code> for live project reviews? This
				revision contains the rules and modules tested by this run. The run results are a preview.
				During live review, projects can be automatically approved or withheld when those actions
				are enabled.
			</p>
			<p v-if="deploymentPending" class="m-0 text-secondary">Loading deployment status…</p>
			<p v-else-if="deploymentError" role="alert" class="m-0 text-red">
				Could not load deployment status.
			</p>
			<p v-else-if="deployRunPending" class="m-0 text-secondary">Checking run history…</p>
			<p v-else-if="deployRunError || !deployableRun" role="alert" class="m-0 text-red">
				The tested revision could not be verified against Temporal history.
			</p>
			<p v-else-if="deployResultsPending" class="m-0 text-secondary">
				Checking the tested results…
			</p>
			<p v-else-if="deployResultsError" role="alert" class="m-0 text-red">
				Could not check the tested results.
			</p>
			<p v-else-if="deployTuningRun" role="alert" class="m-0 text-red">
				Tuning is on in this revision. Live reviews will flag every candidate these rules emit,
				including candidates that fail a threshold. Flags configured to withhold can still trigger
				automatic withholding when enabled.
			</p>
			<div class="flex justify-end gap-2">
				<Button :disabled="isDeploying" @click="deployModal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="brand"
					:loading="isDeploying"
					:disabled="!canDeploy"
					@click="deployRules(runToDeploy.id)"
				>
					{{ deployTuningRun ? 'Deploy with tuning on' : 'Deploy rules' }}
				</Button>
			</div>
		</div>
	</NewModal>

	<NewModal
		ref="deleteModal"
		header="Delete run"
		:disable-close="isDeleting && runToDelete !== null"
		:on-hide="closeDelete"
	>
		<div v-if="runToDelete" class="flex w-[32rem] max-w-full flex-col gap-4">
			<p class="m-0 break-words">
				Delete run <span class="font-mono">{{ runToDelete.id }}</span
				>?
			</p>
			<p class="m-0 text-secondary">
				This terminates any running execution and permanently deletes its Temporal history, results,
				and unretained inactive flags. Active and retained flags are detached and preserved.
			</p>
			<div class="flex justify-end gap-2">
				<Button :disabled="isDeleting" @click="deleteModal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="red"
					:disabled="isDeleting"
					@click="deleteRun(runToDelete.id)"
				>
					<LoaderCircleIcon v-if="isDeleting" class="animate-spin" />
					<TrashIcon v-else />
					{{ isDeleting ? 'Deleting…' : 'Delete run' }}
				</Button>
			</div>
		</div>
	</NewModal>
</template>

<script setup lang="ts">
import type { ProjectFlagRun } from '@modrinth/api-client'
import { CheckIcon, CopyIcon, LoaderCircleIcon, TrashIcon } from '@modrinth/assets'
import {
	Button,
	type ButtonMenuOption,
	injectModrinthClient,
	injectNotificationManager,
	NewModal,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'

import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import { projectFlagDeploymentQueryOptions } from '~/composables/queries/project-flag'
import {
	projectFlagHiddenRunIdsKey,
	projectFlagRunActivityKey,
	projectFlagRunDetailOptions,
	projectFlagRunHistoryKey,
	projectFlagRunResultsOptions,
	projectFlagRunTuningOptions,
} from '~/composables/queries/project-flag-run'
import { deleteCachedRunResults } from '~/composables/queries/project-flag-run-results-cache'

import { useRunDataOptions } from './run-data-option'

const emit = defineEmits<{ deleted: [id: string] }>()
defineSlots<{
	default(props: {
		runOptions: (run: ProjectFlagRun, tuningRun?: boolean) => ButtonMenuOption[]
		busy: boolean
	}): unknown
}>()

const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const { addNotification } = injectNotificationManager()
const queryClient = useQueryClient()
const { runDataOption, runProjectIdsOption } = useRunDataOptions()

const deployModal = useTemplateRef<InstanceType<typeof NewModal>>('deployModal')
const runToDeploy = ref<ProjectFlagRun | null>(null)
const deploymentOptions = projectFlagDeploymentQueryOptions(client)
const {
	data: deployment,
	isPending: deploymentPending,
	error: deploymentError,
} = useQuery(deploymentOptions)
const {
	data: deployRun,
	isPending: deployRunPending,
	error: deployRunError,
} = useQuery(
	computed(() => ({
		...projectFlagRunDetailOptions(client, runToDeploy.value?.id ?? ''),
		enabled: runToDeploy.value !== null,
	})),
)
const deployableRun = computed(
	() =>
		deployRun.value?.status === 'completed' &&
		deployRun.value.ruleset_id === runToDeploy.value?.ruleset_id,
)
const {
	data: deployTuningRun,
	isPending: deployResultsPending,
	error: deployResultsError,
} = useQuery(
	computed(() => ({
		...projectFlagRunTuningOptions(client, runToDeploy.value ?? { id: '', status: 'unknown' }),
		enabled: deployableRun.value,
	})),
)
const {
	mutate: deployRules,
	isPending: isDeploying,
	isSuccess: deploySuccess,
	error: deployError,
	reset: resetDeploy,
} = useMutation({
	mutationFn: (id: string) => api.deployRun(id),
	retry: false,
	onSuccess: async (live) => {
		queryClient.setQueryData(deploymentOptions.queryKey, live)
		addNotification({ type: 'success', title: 'Tested rules deployed' })
		await queryClient.invalidateQueries({ queryKey: ['moderation', 'project-flag'] })
	},
})
const canDeploy = computed(
	() =>
		deployableRun.value &&
		!deployRunError.value &&
		!deployResultsPending.value &&
		!deployResultsError.value &&
		!deploymentPending.value &&
		!deploymentError.value &&
		!isDeploying.value &&
		deployment.value?.ruleset_id !== runToDeploy.value?.ruleset_id,
)
watch(
	deploySuccess,
	(success) => {
		if (success) deployModal.value?.hide()
	},
	{ flush: 'post' },
)

function closeDeploy() {
	runToDeploy.value = null
	resetDeploy()
}
const deleteModal = useTemplateRef<InstanceType<typeof NewModal>>('deleteModal')
const runToDelete = ref<ProjectFlagRun | null>(null)
const { mutate: deleteRun, isPending: isDeleting } = useMutation({
	mutationFn: (id: string) => api.deleteRun(id),
	retry: false,
	onMutate: async (id) => {
		await queryClient.cancelQueries({ queryKey: projectFlagRunHistoryKey })
		queryClient.setQueryData<string[]>(projectFlagHiddenRunIdsKey, (ids) => [...(ids ?? []), id])
		const previousRun = queryClient
			.getQueryData<ProjectFlagRun[]>(projectFlagRunHistoryKey)
			?.find((run) => run.id === id)
		queryClient.setQueryData<ProjectFlagRun[]>(projectFlagRunHistoryKey, (runs) =>
			runs?.filter((run) => run.id !== id),
		)
		return previousRun
	},
	onSuccess: async (_, id) => {
		addNotification({ type: 'success', title: 'Flag rule run deleted' })
		runToDelete.value = null
		await nextTick()
		deleteModal.value?.hide()
		queryClient.removeQueries({ queryKey: ['moderation', 'project-flag', 'runs', id] })
		void deleteCachedRunResults(id)
		emit('deleted', id)
		await Promise.all([
			queryClient.invalidateQueries({ queryKey: projectFlagRunHistoryKey }),
			queryClient.invalidateQueries({ queryKey: projectFlagRunActivityKey }),
		])
	},
	onError: (error, id, previousRun) => {
		queryClient.setQueryData<string[]>(projectFlagHiddenRunIdsKey, (ids) =>
			ids?.filter((hiddenId) => hiddenId !== id),
		)
		if (previousRun) {
			queryClient.setQueryData<ProjectFlagRun[]>(projectFlagRunHistoryKey, (runs) =>
				[previousRun, ...(runs ?? []).filter((run) => run.id !== id)].sort(
					(a, b) => Date.parse(b.started_at) - Date.parse(a.started_at),
				),
			)
		}
		addNotification({ type: 'error', title: 'Could not delete the run', text: error.message })
		void queryClient.invalidateQueries({ queryKey: projectFlagRunHistoryKey })
	},
})

// TODO: Use the dedicated export endpoint when available.
function runOptions(run: ProjectFlagRun, tuningRun = false): ButtonMenuOption[] {
	const alreadyDeployed = !!run.ruleset_id && deployment.value?.ruleset_id === run.ruleset_id
	const runJson = async () => {
		const { results } = await queryClient.fetchQuery(projectFlagRunResultsOptions(client, run))
		const chunks: Blob[] = []
		let chunk = [JSON.stringify({ ...run }).slice(0, -1), ',"results":[']
		let chunkLength = 0
		for (const [index, result] of results.entries()) {
			const json = JSON.stringify(result)
			chunk.push(index === 0 ? '\n' : ',\n', json)
			chunkLength += json.length + 2
			if (chunkLength >= 1024 * 1024) {
				chunks.push(new Blob(chunk))
				chunk = []
				chunkLength = 0
			}
		}
		chunk.push('\n]}')
		chunks.push(new Blob(chunk))
		return new Blob(chunks, { type: 'application/json' })
	}
	return [
		{
			id: 'copy-run-id',
			label: 'Copy run ID',
			icon: CopyIcon,
			action: async () => {
				try {
					await navigator.clipboard.writeText(run.id)
					addNotification({ title: 'Run ID copied', type: 'success' })
				} catch {
					addNotification({ title: 'Could not copy run ID', type: 'error' })
				}
			},
		},
		runProjectIdsOption(() =>
			queryClient
				.fetchQuery(projectFlagRunResultsOptions(client, run))
				.then(({ results }) => results.map(({ project }) => project.id).join(', ')),
		),
		runDataOption(`project-flag-run-${run.id}.json`, runJson),
		{
			id: 'deploy-run',
			label: alreadyDeployed
				? 'Rules already deployed'
				: tuningRun
					? 'Deploy with tuning on'
					: 'Deploy tested rules',
			icon: CheckIcon,
			disabled: run.status !== 'completed' || !run.ruleset_id || alreadyDeployed,
			action: () => {
				runToDeploy.value = run
				deployModal.value?.show()
			},
		},
		{
			id: 'delete-run',
			label: 'Delete run',
			icon: TrashIcon,
			tone: 'red',
			action: () => confirmDelete(run),
		},
	]
}

function confirmDelete(run: ProjectFlagRun) {
	runToDelete.value = run
	deleteModal.value?.show()
}

function closeDelete() {
	runToDelete.value = null
}

useFlagErrorNotification(deployError, 'Could not deploy tested rules')
</script>
