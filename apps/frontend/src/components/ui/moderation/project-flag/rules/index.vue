<template>
	<div class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<slot name="tabs" />
		</div>
		<div v-if="active" class="flex flex-wrap items-center gap-2">
			<Input
				v-model="search"
				:icon="SearchIcon"
				type="search"
				input-class="[&::-webkit-search-cancel-button]:hidden"
				aria-label="Search flag rules"
				placeholder="Search rules by name or ID…"
				autocomplete="off"
				wrapper-class="min-w-0 grow basis-full sm:max-w-md sm:basis-48"
				clearable
			/>
			<div class="ml-auto flex flex-wrap items-center justify-end gap-2">
				<p class="m-0 text-sm text-secondary" role="status">
					<template v-if="deployment">
						Live deployed at
						<time :datetime="deployment.deployed_at">
							{{ formatDate(deployment.deployed_at, true) }}
						</time>
					</template>
					<template v-else-if="deploymentPending">Loading live deployment…</template>
					<template v-else-if="deploymentError">Live deployment unavailable</template>
					<template v-else>No rules deployed</template>
				</p>
				<Button :disabled="isDeploying" @click="openDeploy">Deploy rules</Button>
				<ButtonLink
					type="colored"
					color="brand"
					:to="{ query: { ...$route.query, rule: 'new' }, hash: $route.hash }"
				>
					<PlusIcon />
					Create rule
				</ButtonLink>
			</div>
		</div>
		<NewModal
			ref="deployModal"
			header="Deploy current staging rules"
			:disable-close="isDeploying"
			:on-hide="() => (deployOpen = false)"
		>
			<div class="flex w-[32rem] max-w-full flex-col gap-4">
				<p class="m-0 text-secondary">
					Make all saved, enabled staging rules and shared modules live for project reviews? This
					deploys without running a test scan.
				</p>
				<p v-if="modulesPending" class="m-0 text-secondary">Checking shared modules…</p>
				<p v-else-if="modulesError" role="alert" class="m-0 text-red">
					Could not check shared modules for tuning.
				</p>
				<Admonition
					v-else-if="stagingTuning"
					role="alert"
					class="shadow-none"
					type="critical"
					header="Tuning is on"
				>
					Staging rules can't be deployed while tuning is on in the
					{{ FLAG_BUILDER_MODULE }} module.
				</Admonition>
				<p v-if="deployError" role="alert" class="m-0 text-red">
					Could not deploy staging rules. {{ deployError.message }}
				</p>
				<div class="flex justify-end gap-2">
					<Button :disabled="isDeploying" @click="deployModal?.hide()">Cancel</Button>
					<Button
						type="colored"
						color="brand"
						:loading="isDeploying"
						:disabled="!canDeployStaging"
						@click="deployStaging()"
					>
						Deploy rules
					</Button>
				</div>
			</div>
		</NewModal>
		<ConfirmModal
			ref="deleteModal"
			:title="ruleToDelete ? `Delete “${ruleToDelete.name}”?` : 'Delete rule?'"
			description="Existing flags will be preserved without a link to this rule after deletion."
			:markdown="false"
			proceed-label="Delete rule"
			@proceed="removeRule"
		/>

		<slot />
		<div v-if="active" class="flex min-w-0 flex-col gap-2.5">
			<div
				v-if="isPending"
				role="status"
				class="universal-card m-0 flex h-[102px] items-center justify-center gap-2"
			>
				<LoaderCircleIcon class="animate-spin" />
				Loading project flag rules…
			</div>
			<div
				v-if="isError"
				role="alert"
				class="universal-card m-0 flex h-[102px] items-center justify-center"
			>
				<Button :disabled="isFetching" @click="refetch()">Try again</Button>
			</div>
			<template v-if="data">
				<div
					v-if="rules.length === 0"
					class="universal-card m-0 flex h-[102px] flex-col justify-center gap-2 text-center"
				>
					<h2 class="m-0 text-lg font-bold text-contrast">No project flag rules</h2>
					<p class="m-0 text-secondary">Create a rule to get started.</p>
				</div>
				<p
					v-else-if="visibleRules.length === 0"
					role="status"
					class="universal-card m-0 flex h-[102px] items-center justify-center text-center text-secondary"
				>
					No rules match your search.
				</p>
				<RhaiCodePreviewPopover
					v-else
					v-slot="{ triggerAttrs, close }"
					placement="right-start"
					empty-message="Empty rule."
					:hover-delay="500"
					hover-only
				>
					<Table
						v-model:sort-column="sortColumn"
						v-model:sort-direction="sortDirection"
						:columns="columns"
						:data="visibleRules"
						row-key="id"
						class="[&_table]:h-px"
						table-min-width="55rem"
					>
						<template #cell-name="{ row: rule }">
							<div :id="`rule-${rule.id}`" class="flex h-full items-center gap-2">
								<NuxtLink
									v-if="!isEditDisabled(rule)"
									v-bind="triggerAttrs(rulePreview(rule))"
									:to="editorLocation(rule)"
									class="no-click-animation flex min-w-0 items-center self-stretch py-2 font-semibold text-primary underline-offset-4 [overflow-wrap:anywhere] hover:underline focus:!outline-none focus-visible:underline"
									@click="close"
								>
									<span class="min-w-0">{{ rule.name }}</span>
								</NuxtLink>
								<span
									v-else
									v-bind="triggerAttrs(rulePreview(rule))"
									class="min-w-0 py-2 font-semibold text-primary [overflow-wrap:anywhere]"
								>
									{{ rule.name }}
								</span>
								<TagItem
									v-if="!rule.enabled"
									v-tooltip="disabledLabel(rule)"
									class="shrink-0"
									style="--_color: var(--color-red); --_bg-color: var(--color-red-bg)"
									tabindex="0"
								>
									Disabled
								</TagItem>
							</div>
						</template>
						<template #cell-updated_at="{ row: rule }">
							<RuleTimestamp
								label="Last edited"
								:timestamp="rule.updated_at"
								:user-id="rule.updated_by"
								inline
							/>
						</template>
						<template #cell-created_at="{ row: rule }">
							<time :datetime="rule.created_at" class="whitespace-nowrap text-sm">
								{{ formatCreatedDate(rule.created_at) }}
							</time>
						</template>
						<template #cell-actions="{ row: rule }">
							<div class="flex items-center justify-end gap-0.5">
								<CopyCode
									v-tooltip="`Rule ID: ${rule.id}`"
									:text="rule.id"
									title=""
									:aria-label="`Copy rule ID ${rule.id}`"
								/>
								<CopyLinkButton
									:url="`${origin}/project-flag/flag/${rule.id}`"
									copy-label="Copy flag link"
									type="quiet"
								/>
								<TeleportOverflowMenu
									type="quiet"
									:disabled="updating"
									:label="`Options for ${rule.name}`"
									tooltip="Rule options"
									:options="ruleOptions(rule)"
								>
									<MoreHorizontalIcon aria-hidden="true" />
								</TeleportOverflowMenu>
							</div>
						</template>
					</Table>
				</RhaiCodePreviewPopover>
			</template>
		</div>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRule } from '@modrinth/api-client'
import {
	CheckCircleIcon,
	EditIcon,
	LoaderCircleIcon,
	MoreHorizontalIcon,
	PlusIcon,
	SearchIcon,
	TrashIcon,
	XCircleIcon,
} from '@modrinth/assets'
import {
	Admonition,
	Button,
	ButtonLink,
	type ButtonMenuOption,
	ConfirmModal,
	CopyCode,
	CopyLinkButton,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	NewModal,
	type SortDirection,
	Table,
	type TableColumn,
	TagItem,
	TeleportOverflowMenu,
	useFormatDateTime,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import Fuse from 'fuse.js'

import { useFlagErrorNotification } from '~/components/ui/moderation/project-flag/use-flag-error-notification'
import {
	projectFlagDeploymentQueryOptions,
	projectFlagModulesQueryOptions,
} from '~/composables/queries/project-flag'

import { FLAG_BUILDER_MODULE, isTuningEnabled } from '../flag-builder'
import { formatDate } from '../run-format'
import RhaiCodePreviewPopover from './rhai-code-preview-popover.vue'
import RuleTimestamp from './rule-timestamp.vue'
import { useRules, useSaveRule } from './use-rules'

type RuleRow = Pick<ProjectFlagRule, keyof ProjectFlagRule>

const columns: TableColumn<'name' | 'updated_at' | 'created_at' | 'actions'>[] = [
	{
		key: 'name',
		label: 'Name',
		enableSorting: true,
		cellClass: '!py-0 pr-2 focus:!outline-none focus-within:!outline-none',
	},
	{
		key: 'updated_at',
		label: 'Last edited',
		width: '20rem',
		enableSorting: true,
		defaultSortDirection: 'desc',
	},
	{
		key: 'created_at',
		label: 'Created',
		width: '9rem',
		enableSorting: true,
		defaultSortDirection: 'desc',
	},
	{ key: 'actions', label: 'Actions', width: '13rem', align: 'right' },
]

const props = defineProps<{ active: boolean }>()
const route = useRoute()
const { origin } = useRequestURL()
const { addNotification } = injectNotificationManager()
const client = injectModrinthClient()
const queryClient = useQueryClient()
const deployModal = useTemplateRef<InstanceType<typeof NewModal>>('deployModal')
const deleteModal = useTemplateRef<InstanceType<typeof ConfirmModal>>('deleteModal')
const deploymentOptions = projectFlagDeploymentQueryOptions(client)
const {
	data: deployment,
	isPending: deploymentPending,
	error: deploymentError,
} = useQuery({ ...deploymentOptions, enabled: computed(() => props.active) })
const {
	mutate: deployStaging,
	isPending: isDeploying,
	isSuccess: deploySuccess,
	error: deployError,
	reset: resetDeploy,
} = useMutation({
	mutationFn: () => client.labrinth.project_flags_internal.deployStaging(),
	retry: false,
	onSuccess: async (live) => {
		await queryClient.cancelQueries({ queryKey: deploymentOptions.queryKey })
		queryClient.setQueryData(deploymentOptions.queryKey, live)
		addNotification({ type: 'success', title: 'Staging rules deployed' })
		void queryClient.invalidateQueries({ queryKey: ['moderation', 'project-flag', 'rules'] })
		void queryClient.invalidateQueries({ queryKey: ['moderation', 'project-flag', 'rule'] })
	},
})
watch(
	deploySuccess,
	(success) => {
		if (success) deployModal.value?.hide()
	},
	{ flush: 'post' },
)

const deployOpen = ref(false)
const {
	data: modules,
	isPending: modulesPending,
	error: modulesError,
} = useQuery({ ...projectFlagModulesQueryOptions(client), enabled: deployOpen })
const stagingTuning = computed(() => {
	const flagBuilder = modules.value?.find((module) => module.name === FLAG_BUILDER_MODULE)
	return !!flagBuilder && isTuningEnabled(flagBuilder.script)
})
const canDeployStaging = computed(
	() => !isDeploying.value && !modulesPending.value && !modulesError.value && !stagingTuning.value,
)

function openDeploy() {
	resetDeploy()
	deployOpen.value = true
	deployModal.value?.show()
}

const formatCreatedDate = useFormatDateTime({ dateStyle: 'medium', timeZone: 'UTC' })
const { mutate: saveRule, isPending: updating, variables: updateVariables } = useSaveRule()
const ruleToDelete = ref<ProjectFlagRule | null>(null)
const { data, isPending, isError, error, isFetching, refetch, rules, deleteRule } = useRules(
	() => props.active,
)
const search = ref<string>()
const sortColumn = ref<string | undefined>('name')
const sortDirection = ref<SortDirection>('asc')
const nameCollator = new Intl.Collator('en', { sensitivity: 'base' })
const ruleSearch = computed(
	() => new Fuse(rules.value, { keys: ['name', 'id'], threshold: 0.3, ignoreLocation: true }),
)
const searchTerm = computed(() => search.value?.trim() ?? '')
let sortBeforeSearch: { column: string | undefined; direction: SortDirection } | undefined

watch(
	() => !!searchTerm.value,
	(searching) => {
		if (searching) {
			sortBeforeSearch = { column: sortColumn.value, direction: sortDirection.value }
			sortColumn.value = undefined
		} else if (sortBeforeSearch && sortColumn.value === undefined) {
			sortColumn.value = sortBeforeSearch.column
			sortDirection.value = sortBeforeSearch.direction
		}
	},
)

const visibleRules = computed<RuleRow[]>(() => {
	const term = searchTerm.value
	const matches = term ? ruleSearch.value.search(term).map(({ item }) => item) : rules.value
	const column = sortColumn.value
	if (!column) return matches
	const direction = sortDirection.value === 'asc' ? 1 : -1
	return [...matches].sort((a, b) => {
		const byName = nameCollator.compare(a.name, b.name)
		if (column === 'created_at' || column === 'updated_at') {
			return direction * (Date.parse(a[column]) - Date.parse(b[column])) || byName
		}
		return direction * byName
	})
})

function rulePreview(rule: ProjectFlagRule) {
	return { id: rule.id, name: rule.name, script: rule.params.expression }
}

function editorLocation(rule: ProjectFlagRule) {
	return { query: { ...route.query, rule: rule.id }, hash: route.hash }
}

function isEditDisabled(rule: ProjectFlagRule) {
	return updating.value && updateVariables.value?.id === rule.id
}

function disabledLabel(rule: ProjectFlagRule) {
	return rule.deployment_status === 'outdated'
		? 'Disabled · still live until the next deployment'
		: 'Disabled · excluded from runs and deployments'
}

function ruleOptions(rule: ProjectFlagRule): ButtonMenuOption[] {
	return [
		{
			type: 'link',
			label: 'Edit rule',
			icon: EditIcon,
			shown: !isEditDisabled(rule),
			to: editorLocation(rule),
		},
		{
			label: rule.enabled ? 'Disable rule' : 'Enable rule',
			icon: rule.enabled ? XCircleIcon : CheckCircleIcon,
			action: () => toggleEnabled(rule),
		},
		{
			label: 'Delete rule',
			icon: TrashIcon,
			tone: 'red',
			action: () => {
				ruleToDelete.value = rule
				deleteModal.value?.show()
			},
		},
	]
}

function removeRule() {
	const rule = ruleToDelete.value
	if (!rule) return
	ruleToDelete.value = null
	deleteRule({ id: rule.id, name: rule.name })
}

function toggleEnabled({ id, name, params, enabled }: ProjectFlagRule) {
	if (updating.value) return
	saveRule(
		{ id, body: { name, params, enabled: !enabled } },
		{
			onError: (error) =>
				addNotification({
					type: 'error',
					title: enabled ? 'Could not disable the rule' : 'Could not enable the rule',
					text: error.message,
				}),
		},
	)
}

useFlagErrorNotification(error, 'Could not load project flag rules')
</script>
