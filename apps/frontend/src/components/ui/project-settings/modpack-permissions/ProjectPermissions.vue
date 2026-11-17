<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import {
	ArrowDown10Icon,
	ArrowDownWideNarrowIcon,
	ClockArrowDownIcon,
	FileSearchCornerIcon,
	FoldVerticalIcon,
	PauseIcon,
	ScaleIcon,
	SearchIcon,
	ShieldCheckIcon,
	SpinnerIcon,
	TrashIcon,
	UnfoldVerticalIcon,
	XCircleIcon,
} from '@modrinth/assets'
import { Button, IconButton } from '@modrinth/ui'
import {
	Admonition,
	Combobox,
	type ComboboxOption,
	commonMessages,
	ConfirmModal,
	createAttributionGroupTitle,
	defineMessage,
	defineMessages,
	EmptyState,
	ExternalProjectPermissionsCard,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	IntlFormatted,
	useVIntl,
} from '@modrinth/ui'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, useTemplateRef, watch } from 'vue'

import { projectQueryOptions } from '~/composables/queries/project'
import { setupAttributionModerationProvider } from '~/providers/setup/attribution-moderation'

setupAttributionModerationProvider()

const props = withDefaults(
	defineProps<{
		project: { id: string; status: string }
		members: Labrinth.Projects.v3.TeamMember[]
		isModerator: boolean
		collapseAllIconOnly?: boolean
		collapseAttributedByDefault?: boolean
		pixelated?: boolean
		refreshProjectValidation?: () => Promise<unknown>
	}>(),
	{
		pixelated: undefined,
	},
)
const flags = useFeatureFlags()

const { formatMessage } = useVIntl()
const client = injectModrinthClient()
const { labrinth } = client
const { addNotification } = injectNotificationManager()
const queryClient = useQueryClient()
const deleteAllGroupsModalRef =
	useTemplateRef<InstanceType<typeof ConfirmModal>>('deleteAllGroupsModalRef')

type SortType = 'status' | 'most_files' | 'recently_edited' | 'rejected'

const searchQuery = ref('')
const currentSortType = ref<SortType>('status')
const cardCollapsedById = ref<Record<string, boolean>>({})

const {
	data: attributionData,
	error: attributionError,
	isPending: pending,
} = useQuery(computed(() => projectQueryOptions.attribution(props.project.id, client)))

const { data: attributionProjects, isSuccess: attributionProjectsSuccess } = useQuery(
	computed(() => ({
		queryKey: computed(() => [
			'project-attribution-modrinth-projects',
			attributionData.value?.flatMap((group) => group.files)?.map((file) => file.sha1),
		]),
		queryFn: () =>
			client.labrinth.version_files_v3.getProjectsByHashes(
				'sha1',
				attributionData.value?.flatMap((group) => group.files)?.map((file) => file.sha1) ?? [],
			),
		enabled: !!attributionData.value && props.isModerator,
	})),
)

const sortRejectedLabel = defineMessage({
	id: 'project.settings.permissions.sort.rejected',
	defaultMessage: 'Rejected',
})

const sortTypes = computed<ComboboxOption<SortType>[]>(() => {
	const options: ComboboxOption<SortType>[] = [
		{
			value: 'status',
			label: formatMessage(
				defineMessage({
					id: 'project.settings.permissions.sort.status',
					defaultMessage: 'Status',
				}),
			),
		},
		{
			value: 'most_files',
			label: formatMessage(
				defineMessage({
					id: 'project.settings.permissions.sort.most-files',
					defaultMessage: 'Most files',
				}),
			),
		},
		{
			value: 'recently_edited',
			label: formatMessage(
				defineMessage({
					id: 'project.settings.permissions.sort.recently-edited',
					defaultMessage: 'Recently edited',
				}),
			),
		},
	]
	if (hasMixedModerationStatus.value) {
		options.push({
			value: 'rejected',
			label: formatMessage(sortRejectedLabel),
		})
	}
	return options
})

const currentSortLabel = computed(() => {
	return sortTypes.value.find((option) => option.value === currentSortType.value)?.label ?? ''
})

function isAttributed(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	return !!group.attribution && !isNoPermission(group)
}

function isNoPermission(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	return group.attribution?.kind === 'no_permission'
}

function isModerationRejected(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	const kind = group.attribution?.moderation_status?.kind
	return kind === 'bad_proof' || kind === 'not_allowed'
}

function isNotAllowed(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	return group.attribution?.moderation_status?.kind === 'not_allowed'
}

function isBadProof(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	return group.attribution?.moderation_status?.kind === 'bad_proof'
}

function needsModerationApproval(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	const attribution = group.attribution
	if (!attribution || attribution.kind === 'globally_allowed') {
		return false
	}
	return !attribution.moderation_status
}

function rejectedSortRank(group: Labrinth.Attribution.Internal.AttributionGroup): number {
	if (isModerationRejected(group)) {
		return 0
	}
	if (group.attribution?.moderation_status?.kind === 'approved') {
		return 1
	}
	return 2
}

const hasMixedModerationStatus = computed(() => {
	const groups = attributionData.value ?? []
	let hasRejected = false
	let hasNonRejected = false
	for (const group of groups) {
		if (isModerationRejected(group)) {
			hasRejected = true
		} else {
			hasNonRejected = true
		}
		if (hasRejected && hasNonRejected) {
			return true
		}
	}
	return false
})

watch(hasMixedModerationStatus, (mixed) => {
	if (!mixed && currentSortType.value === 'rejected') {
		currentSortType.value = 'status'
	}
})

function statusSortRank(group: Labrinth.Attribution.Internal.AttributionGroup): number {
	if (isNoPermission(group)) {
		return 0
	} else if (!group.attribution) {
		return 1
	} else if (group.attribution?.kind === 'globally_allowed') {
		return 3
	} else {
		return 2
	}
}

function alphabetSortKey(group: Labrinth.Attribution.Internal.AttributionGroup): string {
	return createAttributionGroupTitle(group, formatMessage)
}

function compareAlphabetical(
	a: Labrinth.Attribution.Internal.AttributionGroup,
	b: Labrinth.Attribution.Internal.AttributionGroup,
): number {
	return alphabetSortKey(a).localeCompare(alphabetSortKey(b), undefined, { sensitivity: 'base' })
}

function attributedTimestamp(group: Labrinth.Attribution.Internal.AttributionGroup): number {
	if (!group.attributed_at) return Number.NEGATIVE_INFINITY
	const t = Date.parse(group.attributed_at)
	return Number.isNaN(t) ? Number.NEGATIVE_INFINITY : t
}

function groupMatchesPermissionsSearch(
	group: Labrinth.Attribution.Internal.AttributionGroup,
	queryTrimmed: string,
): boolean {
	const query = queryTrimmed.toLowerCase()
	if (group.flame_project?.title?.toLowerCase().includes(query)) {
		return true
	}
	return (group.files ?? []).some((file) => file.name.toLowerCase().includes(query))
}

const filteredGroups = computed(() => {
	const groups = attributionData.value ?? []
	const queryTrimmed = searchQuery.value.trim()
	const filtered = queryTrimmed
		? groups.filter((group) => groupMatchesPermissionsSearch(group, queryTrimmed))
		: [...groups]
	const sortMode = currentSortType.value
	filtered.sort(compareAlphabetical)
	filtered.sort((a, b) => {
		if (sortMode === 'status') {
			return statusSortRank(a) - statusSortRank(b)
		}
		if (sortMode === 'most_files') {
			const ac = a.files?.length ?? 0
			const bc = b.files?.length ?? 0
			return bc - ac
		}
		if (sortMode === 'rejected') {
			return rejectedSortRank(a) - rejectedSortRank(b)
		}
		const at = attributedTimestamp(a)
		const bt = attributedTimestamp(b)
		return bt - at
	})
	return filtered
})

const totalGroups = computed(() => attributionData.value?.length ?? 0)

const stats = computed(() => {
	const groups = attributionData.value ?? []
	let attributed = 0
	let pending = 0
	let noPermission = 0
	for (const group of groups) {
		if (isNoPermission(group)) {
			noPermission++
		} else if (isAttributed(group)) {
			attributed++
		} else {
			pending++
		}
	}
	return { total: groups.length, attributed, pending, noPermission }
})

const pendingApprovalCount = computed(() => {
	const groups = attributionData.value ?? []
	return groups.filter(needsModerationApproval).length
})

const noPermissionCount = computed(() => {
	const groups = attributionData.value ?? []
	return groups.filter((group) => group.attribution?.kind === 'no_permission').length
})

const notAllowedCount = computed(() => {
	const groups = attributionData.value ?? []
	return groups.filter(isNotAllowed).length
})

const badProofCount = computed(() => {
	const groups = attributionData.value ?? []
	return groups.filter(isBadProof).length
})

const pendingCount = computed(() => {
	const groups = attributionData.value ?? []
	return groups.filter((group) => !group.attribution || isModerationRejected(group)).length
})

const projectIsApproved = computed(() => props.project.status === 'approved')

const messages = defineMessages({
	noPermissionCount: {
		id: 'project.settings.permissions.no-permission-count',
		defaultMessage: '{count} with no permission',
	},
	userActionCount: {
		id: 'project.settings.permissions.user-action-count',
		defaultMessage: '{count} need user action',
	},
	awaitingReviewCount: {
		id: 'project.settings.permissions.awaiting-review-count',
		defaultMessage: '{count, plural, =0 {None awaiting review} other {# awaiting review}}',
	},
	searchPlaceholder: {
		id: 'project.settings.permissions.search-placeholder',
		defaultMessage: 'Search {count} {count, plural, one {project} other {projects}}...',
	},
	infoBannerTitle: {
		id: 'project.settings.permissions.info-banner.title',
		defaultMessage: 'Learn about distribution permissions',
	},
	infoBannerDescription: {
		id: 'project.settings.permissions.info-banner.description',
		defaultMessage: `If you include content that isn’t hosted on Modrinth, you need to let us know where it’s from and verify that you have permission to distribute the files. Check out <link>our announcement of this new system</link> to learn more!`,
	},
	learnMore: {
		id: 'project.settings.permissions.learn-more',
		defaultMessage: 'Learn more',
	},
	emptyStateHeading: {
		id: 'project.settings.permissions.empty-state.heading',
		defaultMessage: `You're all set!`,
	},
	emptyStateDescription: {
		id: 'project.settings.permissions.empty-state.description',
		defaultMessage: `None of your project's versions contain external content, so you don't need to worry about obtaining permissions.`,
	},
	completedTitle: {
		id: 'project.settings.permissions.completed.title',
		defaultMessage: `Permissions completed!`,
	},
	completedDescription: {
		id: 'project.settings.permissions.completed.description',
		defaultMessage:
			'All external content has permission information and attributions have been provided.',
	},
	failTitle: {
		id: 'project.settings.permissions.fail.title',
		defaultMessage: `Some content can't be included`,
	},
	failDescription: {
		id: 'project.settings.permissions.fail.description',
		defaultMessage: `You may not have permission to redistribute some of the external content in your project. In order to publish on Modrinth, please remove this content or provide proof that you do have permission to use it.`,
	},
	notAllowedDescription: {
		id: 'project.settings.permissions.not-allowed.description',
		defaultMessage: `Some of the external content included cannot be distributed on Modrinth because it violates our Content Rules and must be removed.`,
	},
	badProofTitle: {
		id: 'project.settings.permissions.bad-proof.title',
		defaultMessage: `Some proofs were rejected`,
	},
	badProofDescription: {
		id: 'project.settings.permissions.bad-proof.description',
		defaultMessage: `Modrinth's moderation team has rejected the permission information you provided for some external content. Please review the rejected items below and provide acceptable proof or remove the content.`,
	},
	attentionNeededTitle: {
		id: 'project.settings.permissions.attention-needed.title',
		defaultMessage: `Unknown external content`,
	},
	attentionNeededDescriptionApproved: {
		id: 'project.settings.permissions.attention-needed.description.proj-approved',
		defaultMessage: `Please provide proof that you have permission to redistribute all of the following files. Once completed, withheld versions will be automatically published.`,
	},
	attentionNeededDescriptionDraft: {
		id: 'project.settings.permissions.attention-needed.description.proj-draft',
		defaultMessage: `Please provide proof that you have permission to redistribute all of the following files before submitting your project for review.`,
	},
	noResults: {
		id: 'project.settings.permissions.no-results',
		defaultMessage: 'No external files match your search.',
	},
	collapseAll: {
		id: 'project.settings.permissions.collapse-all',
		defaultMessage: 'Collapse all',
	},
	expandAll: {
		id: 'project.settings.permissions.expand-all',
		defaultMessage: 'Expand all',
	},
	pendingApprovalCount: {
		id: 'project.settings.permissions.pending-approval-count',
		defaultMessage:
			'{count, plural, =0 {No attributions need approval} one {# attribution needs approval} other {# attributions need approval}}',
	},
	deleteAllGroups: {
		id: 'project.settings.permissions.delete-all-groups',
		defaultMessage: 'Delete all groups',
	},
	deleteAllGroupsConfirmationTitle: {
		id: 'project.settings.permissions.delete-all-groups-confirmation.title',
		defaultMessage: 'Delete all attribution groups?',
	},
	deleteAllGroupsConfirmationDescription: {
		id: 'project.settings.permissions.delete-all-groups-confirmation.description',
		defaultMessage:
			'This will permanently delete all {count, plural, one {# attribution group} other {# attribution groups}} for this project and all files inside them. This action cannot be undone.',
	},
	deleteAllGroupsSuccess: {
		id: 'project.settings.permissions.delete-all-groups-success',
		defaultMessage: 'All attribution groups were deleted.',
	},
	deleteAllGroupsError: {
		id: 'project.settings.permissions.delete-all-groups-error',
		defaultMessage: 'Could not delete all attribution groups',
	},
})

const deleteAllGroupsMutation = useMutation({
	mutationFn: () => labrinth.attribution_internal.deleteAllGroups(props.project.id),
	onSuccess: async () => {
		await queryClient.invalidateQueries({ queryKey: ['project-attribution', props.project.id] })
		await props.refreshProjectValidation?.()
		addNotification({
			type: 'success',
			title: formatMessage(messages.deleteAllGroups),
			text: formatMessage(messages.deleteAllGroupsSuccess),
		})
	},
	onError: (error: Error) => {
		addNotification({
			type: 'error',
			title: formatMessage(messages.deleteAllGroupsError),
			text: error.message,
		})
	},
})

function defaultCardCollapsed(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	if (group?.attribution?.kind === 'globally_allowed') {
		return true
	}
	if (props.isModerator && needsModerationApproval(group)) {
		return false
	}
	if (!props.isModerator || props.collapseAttributedByDefault) {
		const hasAttribution = !!group.attribution
		const rejectedProof = group.attribution?.moderation_status?.kind === 'bad_proof'
		return hasAttribution && !rejectedProof
	}
	return false
}

function getCardCollapsed(group: Labrinth.Attribution.Internal.AttributionGroup): boolean {
	return cardCollapsedById.value[group.id] ?? defaultCardCollapsed(group)
}

function setCardCollapsed(groupId: string, collapsed: boolean) {
	cardCollapsedById.value = { ...cardCollapsedById.value, [groupId]: collapsed }
}

const allCardsCollapsed = computed(() => {
	const groups = filteredGroups.value
	if (groups.length === 0) {
		return true
	}
	return groups.every((group) => getCardCollapsed(group))
})

const expandCollapseAllLabel = computed(() =>
	formatMessage(allCardsCollapsed.value ? messages.expandAll : messages.collapseAll),
)

function toggleAllCardsCollapsed() {
	const collapsed = !allCardsCollapsed.value
	const next = { ...cardCollapsedById.value }
	for (const group of filteredGroups.value) {
		next[group.id] = collapsed
	}
	cardCollapsedById.value = next
}

function showDeleteAllGroupsConfirmation() {
	deleteAllGroupsModalRef.value?.show()
}

function dismissInfoBanner() {
	flags.value.dismissedExternalProjectsInfo = true
	saveFeatureFlags()
}
</script>
<template>
	<ConfirmModal
		v-if="isModerator"
		ref="deleteAllGroupsModalRef"
		:title="formatMessage(messages.deleteAllGroupsConfirmationTitle)"
		:description="
			formatMessage(messages.deleteAllGroupsConfirmationDescription, { count: totalGroups })
		"
		:proceed-label="formatMessage(messages.deleteAllGroups)"
		@proceed="deleteAllGroupsMutation.mutate()"
	/>
	<Admonition
		v-if="!flags.dismissedExternalProjectsInfo && !isModerator"
		type="info"
		class="mb-4"
		:header="formatMessage(messages.infoBannerTitle)"
		dismissible
		@dismiss="dismissInfoBanner"
	>
		<IntlFormatted :message-id="messages.infoBannerDescription">
			<template #link="{ children }">
				<nuxt-link
					class="text-link hover:underline"
					to="/news/article/modpack-permissions/"
					target="_blank"
				>
					<component :is="() => children" />
				</nuxt-link>
			</template>
		</IntlFormatted>
	</Admonition>
	<template v-if="pending">
		<div class="flex flex-col gap-3">
			<div
				v-for="i in 3"
				:key="i"
				class="h-[56px] w-full animate-pulse rounded-2xl bg-surface-3"
			></div>
		</div>
	</template>
	<template v-else-if="totalGroups > 0">
		<template v-if="!isModerator">
			<Admonition
				v-if="
					stats.pending === 0 &&
					stats.noPermission === 0 &&
					notAllowedCount === 0 &&
					badProofCount === 0
				"
				type="success"
				class="mb-4"
				:header="formatMessage(messages.completedTitle)"
				:body="formatMessage(messages.completedDescription)"
			/>
			<Admonition
				v-else-if="notAllowedCount > 0"
				type="critical"
				class="mb-4"
				:header="formatMessage(messages.failTitle)"
				:body="formatMessage(messages.notAllowedDescription)"
			/>
			<Admonition
				v-else-if="stats.noPermission > 0"
				type="critical"
				class="mb-4"
				:header="formatMessage(messages.failTitle)"
				:body="formatMessage(messages.failDescription)"
			/>
			<Admonition
				v-else-if="badProofCount > 0"
				type="critical"
				class="mb-4"
				:header="formatMessage(messages.badProofTitle)"
				:body="formatMessage(messages.badProofDescription)"
			/>
			<Admonition
				v-else-if="stats.pending > 0"
				type="warning"
				class="mb-4"
				:header="formatMessage(messages.attentionNeededTitle)"
				:body="
					formatMessage(
						projectIsApproved
							? messages.attentionNeededDescriptionApproved
							: messages.attentionNeededDescriptionDraft,
					)
				"
			/>
		</template>
		<div class="flex flex-col gap-2">
			<div class="grid grid-cols-1 gap-2 sm:grid-cols-[minmax(0,1fr)_auto_auto_auto]">
				<Input
					v-model="searchQuery"
					type="text"
					autocomplete="off"
					clearable
					:placeholder="
						formatMessage(messages.searchPlaceholder, {
							count: totalGroups,
						})
					"
					:icon="SearchIcon"
					input-class="h-[40px]"
				/>
				<div>
					<Combobox
						v-model="currentSortType"
						class="!w-full flex-grow sm:!w-[220px] sm:flex-grow-0"
						:options="sortTypes"
						:placeholder="formatMessage(commonMessages.sortByLabel)"
						trigger-size="lg"
					>
						<template #selected>
							<span class="flex flex-row gap-2 align-middle font-semibold">
								<ArrowDownWideNarrowIcon
									v-if="currentSortType === 'status'"
									class="size-5 flex-shrink-0 text-secondary"
								/>
								<ArrowDown10Icon
									v-else-if="currentSortType === 'most_files'"
									class="size-5 flex-shrink-0 text-secondary"
								/>
								<ClockArrowDownIcon
									v-else-if="currentSortType === 'recently_edited'"
									class="size-5 flex-shrink-0 text-secondary"
								/>
								<ArrowDownWideNarrowIcon
									v-else-if="currentSortType === 'rejected'"
									class="size-5 flex-shrink-0 text-secondary"
								/>
								<span class="truncate text-contrast">{{ currentSortLabel }}</span>
							</span>
						</template>
					</Combobox>
				</div>
				<IconButton
					v-if="collapseAllIconOnly"
					v-tooltip="expandCollapseAllLabel"
					:label="expandCollapseAllLabel"
					size="lg"
					:circular="false"
					@click="toggleAllCardsCollapsed"
				>
					<UnfoldVerticalIcon
						v-if="allCardsCollapsed"
						class="size-5 flex-shrink-0 text-secondary"
					/>
					<FoldVerticalIcon v-else class="size-5 flex-shrink-0 text-secondary" />
				</IconButton>
				<Button v-else native-type="button" size="lg" @click="toggleAllCardsCollapsed">
					<UnfoldVerticalIcon
						v-if="allCardsCollapsed"
						class="size-5 flex-shrink-0 text-secondary"
					/>
					<FoldVerticalIcon v-else class="size-5 flex-shrink-0 text-secondary" />
					{{ expandCollapseAllLabel }}
				</Button>
				<Button
					v-if="isModerator"
					type="outlined"
					native-type="button"
					size="lg"
					class="!text-red !shadow-[inset_0_0_0_1px_var(--color-red)] [&>svg]:!text-red"
					:disabled="deleteAllGroupsMutation.isPending.value"
					@click="showDeleteAllGroupsConfirmation"
				>
					<SpinnerIcon
						v-if="deleteAllGroupsMutation.isPending.value"
						class="size-5 flex-shrink-0 animate-spin"
					/>
					<TrashIcon v-else class="size-5 flex-shrink-0" />
					{{ formatMessage(messages.deleteAllGroups) }}
				</Button>
			</div>
		</div>
		<div v-if="isModerator" class="mt-4 flex flex-wrap items-center gap-3">
			<template v-if="noPermissionCount > 0">
				<span class="flex items-center gap-1 text-red">
					<XCircleIcon class="size-4 shrink-0" />
					{{ formatMessage(messages.noPermissionCount, { count: noPermissionCount }) }}
				</span>
				<span class="text-surface-5">•</span>
			</template>
			<template v-if="pendingCount > 0">
				<span class="flex items-center gap-1 text-orange">
					<PauseIcon class="size-4 shrink-0" />
					{{ formatMessage(messages.userActionCount, { count: pendingCount }) }}
				</span>
				<span class="text-surface-5">•</span>
			</template>
			<span v-if="pendingApprovalCount > 0" class="flex items-center gap-1 text-contrast">
				<ScaleIcon class="size-4 shrink-0" />
				{{ formatMessage(messages.awaitingReviewCount, { count: pendingApprovalCount }) }}
			</span>
			<span v-else class="flex items-center gap-1 text-secondary">
				<ScaleIcon class="size-4 shrink-0" />
				{{ formatMessage(messages.awaitingReviewCount, { count: 0 }) }}
			</span>
		</div>
		<div class="mt-4 flex flex-col gap-3">
			<TransitionGroup name="list">
				<ExternalProjectPermissionsCard
					v-for="group in filteredGroups"
					:key="group.id"
					:collapsed="getCardCollapsed(group)"
					:project-id="project.id"
					:group="group"
					:group-modrinth-projects="
						attributionProjectsSuccess
							? group.files?.flatMap((file) => attributionProjects?.[file.sha1] ?? [])
							: []
					"
					:members="members"
					:is-moderator="isModerator"
					:pixelated="pixelated"
					@update:collapsed="setCardCollapsed(group.id, $event)"
				>
					<template #image-viewer-actions="slotProps">
						<slot name="image-viewer-actions" v-bind="slotProps" />
					</template>
				</ExternalProjectPermissionsCard>
				<EmptyState
					v-if="filteredGroups.length === 0"
					:heading="formatMessage(messages.noResults)"
					:icon="FileSearchCornerIcon"
				/>
			</TransitionGroup>
		</div>
	</template>
	<div v-else-if="attributionError">
		<p v-if="attributionError" class="my-12 text-center text-red">
			{{ attributionError }}
		</p>
	</div>
	<template v-else>
		<EmptyState
			:heading="formatMessage(messages.emptyStateHeading)"
			:description="formatMessage(messages.emptyStateDescription)"
			:icon="ShieldCheckIcon"
		/>
	</template>
</template>
<style scoped>
.list-enter-from {
	opacity: 0;
	transform: translateY(-10px);
}

.list-leave-to {
	opacity: 0;
	transform: translateY(10px);
}

.list-move {
	transition: transform 200ms ease-in-out;
}
</style>
