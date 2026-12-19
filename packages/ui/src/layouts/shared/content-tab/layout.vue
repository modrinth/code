<script setup lang="ts">
import {
	BoxIcon,
	CompassIcon,
	DownloadIcon,
	FolderOpenIcon,
	MinusIcon,
	RefreshCwIcon,
	SquarePlusIcon,
	TrashIcon,
} from '@modrinth/assets'
import { computed, ref, watch } from 'vue'

import { Button } from '#ui/components/base/buttons'
import Collapsible from '#ui/components/base/Collapsible.vue'
import EmptyState from '#ui/components/base/EmptyState.vue'
import FloatingActionBarDivider from '#ui/components/base/FloatingActionBarDivider.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { ROUTE_TRANSITION_MS } from '#ui/composables/route-transitions'
import { getProjectTypeIcon } from '#ui/utils/auto-icons'
import {
	commonMessages,
	formatContentTypeSentence,
	groupingMessages,
} from '#ui/utils/common-messages'

import ContentTable from './components/content-table/index.vue'
import type { ContentTableAction, ContentTableSection } from './components/content-table/types'
import ContentGroupHeader from './components/ContentGroupHeader.vue'
import ContentSelectionBar from './components/ContentSelectionBar.vue'
import ContentToolbar from './components/ContentToolbar.vue'
import DeleteFlow from './components/flows/DeleteFlow.vue'
import ToggleFlow from './components/flows/ToggleFlow.vue'
import type { ContentFlowState } from './components/flows/types'
import UpdateAllFlow from './components/flows/UpdateAllFlow.vue'
import UpdateFlow from './components/flows/UpdateFlow.vue'
import ManagedContentCard from './components/managed-content-card/index.vue'
import ConfirmDeleteGroupModal from './components/modals/ConfirmDeleteGroupModal.vue'
import ConfirmUnlinkModal from './components/modals/ConfirmUnlinkModal.vue'
import {
	useBulkOperation,
	useChangingItems,
	useContentGrouping,
	useContentPrefetch,
	useContentRows,
	useContentSelection,
	useContentViewState,
} from './composables'
import { injectContentHeader } from './providers/content-header'
import { injectContentManager } from './providers/content-manager'
import { getUpdateCandidates } from './queries'
import type { ContentItem, ContentSide, ContentTableItem } from './types'
import { UNGROUPED_CONTENT_SECTION_ID } from './utils/content-groups'

const props = withDefaults(
	defineProps<{
		bottomPadding?: boolean
		highlightedItemId?: string
		showRefreshWhenEmpty?: boolean
	}>(),
	{
		bottomPadding: true,
	},
)

const { formatMessage } = useVIntl()

const messages = defineMessages({
	failedToLoad: {
		id: 'content.page-layout.failed-to-load',
		defaultMessage: 'Failed to load content',
	},
	additionalContent: {
		id: 'content.page-layout.additional-content',
		defaultMessage: 'Additional content',
	},
	searchPlaceholder: {
		id: 'content.page-layout.search-placeholder',
		defaultMessage: 'Search {count, number} {contentType}...',
	},
	noContentFound: {
		id: 'content.page-layout.no-content-found',
		defaultMessage: 'No content found.',
	},
	noExtraContentInstalled: {
		id: 'content.page-layout.empty.no-extra-content-installed',
		defaultMessage: 'No extra content installed',
	},
	noContentInstalled: {
		id: 'content.page-layout.empty.no-content-installed',
		defaultMessage: 'No content installed',
	},
	emptyHint: {
		id: 'content.page-layout.empty.projects-hint',
		defaultMessage: 'Upload or browse for content to get started.',
	},
	noTypeInstalled: {
		id: 'content.page-layout.empty.no-type-installed',
		defaultMessage:
			'No {contentType, select, mod {mods} plugin {plugins} resourcepack {resource packs} datapack {data packs} shader {shaders} other {content}} installed',
	},
	typeHint: {
		id: 'content.page-layout.empty.type-hint',
		defaultMessage:
			'Upload or browse for {contentType, select, mod {mods} plugin {plugins} resourcepack {resource packs} datapack {data packs} shader {shaders} other {content}} to get started.',
	},
	browseType: {
		id: 'content.page-layout.empty.browse-type',
		defaultMessage:
			'Browse {contentType, select, mod {mods} plugin {plugins} resourcepack {resource packs} datapack {data packs} shader {shaders} other {content}}',
	},
	browseContent: {
		id: 'content.page-layout.empty.browse-content',
		defaultMessage: 'Browse content',
	},
	emptyGroup: {
		id: 'content.page-layout.groups.empty',
		defaultMessage: 'Drag content here to add it to this group',
	},
})

const ctx = injectContentManager()
const isServer = computed(() => ctx.target.value.kind === 'server')
const contentHeader = injectContentHeader(null)
const collapsedForBrowse = computed(() => !!contentHeader?.browseTransition.value.active)
const headerTarget = computed(() => contentHeader?.target.value ?? null)

const {
	types,
	activeType,
	typeItems,
	sortMode,
	sortFields,
	searchQuery,
	filters,
	metadataFilterCategories,
	quickFilters,
	visibleItems,
	retain,
	clearRetained,
	reveal,
} = useContentViewState({
	items: ctx.items,
	types: ctx.types,
	persistKey: ctx.persistKey,
	searchQueryParam: ctx.searchQueryParam,
	showSharedContentFilter: ctx.showSharedContentFilter,
	showEnabledFor: !!ctx.setEnabledFor,
	showEnvironmentWarnings: isServer,
})

const { selectedIds, selectedItems, clearSelection, removeFromSelection } = useContentSelection(
	ctx.items,
	(item) => item.id,
)
watch(activeType, clearSelection)

const bulk = useBulkOperation()
const { isBulkOperating, bulkProgress, bulkTotal, bulkOperation, bulkWaiting } = bulk
const { isChanging, markChanging, unmarkChanging } = useChangingItems()
const isBulkToggling = computed(
	() => bulkOperation.value === 'enable' || bulkOperation.value === 'disable',
)

const { toRow, toDisplayRow } = useContentRows({
	ctx,
	isServer,
	isPending: (item) =>
		ctx.disableWhileMutating !== false &&
		(isChanging(item.id) || (isBulkOperating.value && !isBulkToggling.value)),
})
const rows = computed(() => visibleItems.value.map(toRow))
const layoutRows = computed(() => typeItems.value.map(toRow))

const grouping = useContentGrouping({
	manager: ctx.groups,
	activeType,
	typeItems,
	visibleItems,
	filtering: computed(
		() =>
			searchQuery.value.trim().length > 0 ||
			Object.values(filters.value).some((values) => values.length > 0),
	),
	persistKey: ctx.persistKey,
})
const { groupBy } = grouping

const tableSections = computed<ContentTableSection[]>(() => {
	const sections = grouping.sections.value
	if (!grouping.grouped.value || sections.length === 0) {
		return [{ id: activeType.value, items: rows.value }]
	}
	const rowsById = new Map(rows.value.map((row) => [row.id, row]))
	return sections.map((section) => ({
		id: section.id,
		label: section.name,
		collapsed: grouping.isCollapsed(section.id),
		emptyLabel: section.groupId ? formatMessage(messages.emptyGroup) : undefined,
		items: section.items
			.map((item) => rowsById.get(item.id))
			.filter((row): row is ContentTableItem => !!row),
	}))
})

const deleteGroupModal = ref<InstanceType<typeof ConfirmDeleteGroupModal>>()

function requestDeleteGroup(groupId: string, name: string, event?: MouseEvent) {
	if (typeItems.value.some((item) => grouping.groupIdOf(item) === groupId)) {
		deleteGroupModal.value?.show(groupId, name, event)
	} else {
		grouping.deleteGroup(groupId)
	}
}

function sectionGroup(sectionId: string) {
	return grouping.typeGroups.value.find((group) => group.id === sectionId)
}

function moveRowsToSection(rowIds: string[], sectionId: string) {
	const items = rowIds.map(findItem).filter((item): item is ContentItem => !!item)
	void grouping.moveItems(items, sectionId === UNGROUPED_CONTENT_SECTION_ID ? null : sectionId)
}

async function createGroupFromSelection() {
	const group = await grouping.createGroup(selectedItems.value)
	if (group && selectedItems.value.length > 0) clearSelection()
}

const removingFromGroup = ref(false)

async function removeSelectionFromGroups() {
	if (removingFromGroup.value) return
	removingFromGroup.value = true
	try {
		if (await grouping.moveItems(selectedItems.value, null)) {
			groupBy.value = 'custom'
			clearSelection()
		}
	} finally {
		removingFromGroup.value = false
	}
}

const groupedSelectedItems = computed(() =>
	selectedItems.value.filter((item) => grouping.groupIdOf(item) !== null),
)

const flowState: ContentFlowState = {
	selectedItems,
	clearSelection,
	removeFromSelection,
	bulk,
	markChanging,
	unmarkChanging,
	retain,
	itemType: activeType,
}

const toggleFlow = ref<InstanceType<typeof ToggleFlow>>()
const deleteFlow = ref<InstanceType<typeof DeleteFlow>>()
const updateAllFlow = ref<InstanceType<typeof UpdateAllFlow>>()
const updateFlow = ref<InstanceType<typeof UpdateFlow>>()
const confirmUnlinkModal = ref<InstanceType<typeof ConfirmUnlinkModal>>()

const isBusy = computed(() => !!ctx.busy.value)
const isContentOperating = computed(
	() => isBusy.value || isBulkOperating.value || !!updateAllFlow.value?.loading,
)
const busyMessage = computed(() => ctx.busy.value?.message)
const addTooltip = computed(
	() => busyMessage.value ?? (ctx.canAdd.value ? undefined : ctx.addDeniedReason),
)
const supportsUpdateAll = computed(() => !!ctx.applyUpdates)
const rowActions: ContentTableAction[] = ctx.installVersion
	? ['update', 'switchVersion', 'toggle', 'remove']
	: ['toggle', 'remove']
const hasOutdatedItems = computed(() => getUpdateCandidates(ctx.items.value).length > 0)
const toggleableSelectedItems = computed(() =>
	selectedItems.value.filter((item) => ctx.permissions(item).toggle),
)
const removableSelectedItems = computed(() =>
	selectedItems.value.filter((item) => ctx.permissions(item).remove),
)
const selectionBarTypeLabel = computed(() => {
	if (bulkOperation.value !== 'update') return activeType.value
	const updateTypes = new Set(
		(updateAllFlow.value?.bulkUpdateItems ?? []).map((item) => item.project_type),
	)
	return updateTypes.size === 1 ? [...updateTypes][0] : undefined
})
const searchPlaceholder = computed(() =>
	formatMessage(messages.searchPlaceholder, {
		count: typeItems.value.length,
		contentType: formatContentTypeSentence(formatMessage, activeType.value, typeItems.value.length),
	}),
)

const highlightedItem = computed(() => {
	const id = props.highlightedItemId
	return id ? ctx.items.value.find((candidate) => candidate.id === id) : undefined
})

watch(
	() => props.highlightedItemId,
	() => {
		if (highlightedItem.value) reveal(highlightedItem.value)
	},
	{ immediate: true },
)

watch(
	() => (highlightedItem.value ? grouping.sectionIdOf(highlightedItem.value) : null),
	(sectionId) => {
		if (sectionId) grouping.setCollapsed(sectionId, false)
	},
	{ immediate: true },
)

const refreshing = ref(false)
async function refresh() {
	if (refreshing.value) return
	clearRetained()
	refreshing.value = true
	try {
		await Promise.all([ctx.refresh(), new Promise((resolve) => setTimeout(resolve, 250))])
	} finally {
		refreshing.value = false
	}
}

function findItem(id: string) {
	return ctx.items.value.find((item) => item.id === id)
}

const { prefetchItem, prefetchUpdates } = useContentPrefetch()

function prefetchRow(id: string) {
	const item = findItem(id)
	if (item) prefetchItem(item)
}

const updateCandidatesKey = computed(() =>
	ctx.loading.value
		? ''
		: ctx.items.value
				.filter((item) => item.has_update && !item.locked && item.update_version_id)
				.map((item) => `${item.id}:${item.update_version_id}`)
				.join('|'),
)
watch(
	updateCandidatesKey,
	(key) => {
		if (key && ctx.applyUpdates) prefetchUpdates(ctx.items.value)
	},
	{ immediate: true },
)

function toggleItem(id: string, enabled: boolean) {
	const item = findItem(id)
	if (item) void toggleFlow.value?.toggle(item, enabled)
}

function removeItem(id: string, event: MouseEvent) {
	const item = findItem(id)
	if (item) void deleteFlow.value?.promptDelete([item], event)
}

function updateItem(id: string) {
	const item = findItem(id)
	if (item) updateFlow.value?.openUpdate(item)
}

function switchVersion(id: string) {
	const item = findItem(id)
	if (item) updateFlow.value?.openSwitch(item)
}

function switchItemVersion(item: ContentItem) {
	updateFlow.value?.openSwitch(item)
}

function managedPrimaryAction(event?: MouseEvent) {
	const managed = ctx.managed.value
	if (managed?.update) updateFlow.value?.openModpack()
	else managed?.primaryAction?.(event)
}

async function setEnabledFor(id: string, side: ContentSide, enabled: boolean) {
	const item = findItem(id)
	if (!item || isBusy.value || !ctx.setEnabledFor) return
	retain(id)
	await ctx.setEnabledFor(item, side, enabled)
}
</script>

<template>
	<div class="flex flex-col gap-4" :class="{ 'pb-6': props.bottomPadding }">
		<template v-if="!ctx.loading.value">
			<div
				v-if="ctx.error.value"
				class="flex w-full flex-col items-center justify-center gap-4 p-4"
			>
				<div class="shadow-card universal-card flex flex-col items-center gap-4 p-6">
					<h2 class="m-0 text-xl font-bold">{{ formatMessage(messages.failedToLoad) }}</h2>
					<p class="text-secondary">{{ ctx.error.value.message }}</p>
					<Button type="colored" color="brand" @click="refresh">{{
						formatMessage(commonMessages.retryButton)
					}}</Button>
				</div>
			</div>

			<template v-else>
				<Teleport v-if="ctx.managed.value" :to="headerTarget ?? 'body'" :disabled="!headerTarget">
					<Collapsible
						:collapsed="!headerTarget && collapsedForBrowse"
						:duration-ms="ROUTE_TRANSITION_MS"
						:base-class="headerTarget ? undefined : '-mb-4'"
						class="flex flex-col gap-4 pb-4"
						overflow-visible
						fade
					>
						<ManagedContentCard
							:data="ctx.managed.value.card"
							:disabled="!!ctx.managed.value.disabledReason"
							:disabled-text="ctx.managed.value.disabledReason"
							:show-view-content="!!ctx.managed.value.view"
							:show-settings="!!ctx.managed.value.openSettings"
							:show-primary-action="!!(ctx.managed.value.update || ctx.managed.value.primaryAction)"
							@view-content="ctx.managed.value?.view?.()"
							@settings="ctx.managed.value?.openSettings?.()"
							@primary-action="managedPrimaryAction"
							@prefetch-view-content="ctx.managed.value?.prefetchView?.()"
							@prefetch-primary-action="ctx.managed.value?.prefetchPrimaryAction?.()"
						/>
						<span
							v-if="ctx.items.value.length > 0"
							class="text-2xl font-semibold leading-8 text-contrast"
						>
							{{ formatMessage(messages.additionalContent) }}
						</span>
					</Collapsible>
				</Teleport>

				<div v-if="ctx.items.value.length > 0" class="flex flex-col gap-4">
					<ContentToolbar
						v-model:search="searchQuery"
						v-model:type="activeType"
						v-model:filters="filters"
						v-model:sort="sortMode"
						v-model:group-by="groupBy"
						:search-placeholder="searchPlaceholder"
						:types="types"
						:add-disabled="isBusy || !ctx.canAdd.value"
						:add-tooltip="addTooltip"
						:show-update-all="supportsUpdateAll && hasOutdatedItems"
						:update-all-disabled="isContentOperating"
						:refreshing="refreshing"
						:refresh-disabled="isContentOperating"
						:busy-tooltip="busyMessage"
						:filter-categories="metadataFilterCategories"
						:quick-filters="quickFilters"
						:actions-hidden="collapsedForBrowse"
						:sort-fields="sortFields"
						:show-grouping="grouping.supported.value"
						:group-by-options="grouping.groupByOptions.value"
						:new-group-disabled="grouping.creating.value || typeItems.length === 0"
						@add="ctx.browse(activeType)"
						@upload="ctx.upload(activeType)"
						@update-all="updateAllFlow?.promptUpdate(ctx.items.value)"
						@prefetch-update-all="prefetchUpdates(ctx.items.value)"
						@refresh="refresh"
						@new-group="createGroupFromSelection"
					/>

					<EmptyState
						v-if="typeItems.length === 0"
						:icon="getProjectTypeIcon(activeType)"
						:heading="formatMessage(messages.noTypeInstalled, { contentType: activeType })"
						:description="formatMessage(messages.typeHint, { contentType: activeType })"
					>
						<template #actions>
							<Button
								v-tooltip="addTooltip"
								type="outlined"
								size="lg"
								:disabled="isBusy || !ctx.canAdd.value"
								@click="ctx.upload(activeType)"
							>
								<FolderOpenIcon />
								{{ formatMessage(commonMessages.uploadFilesButton) }}
							</Button>
							<Button
								v-tooltip="addTooltip"
								type="colored"
								color="brand"
								size="lg"
								:disabled="isBusy || !ctx.canAdd.value"
								@click="ctx.browse(activeType)"
							>
								<CompassIcon />
								{{ formatMessage(messages.browseType, { contentType: activeType }) }}
							</Button>
						</template>
					</EmptyState>

					<ContentTable
						v-else
						v-model:selected-ids="selectedIds"
						:sections="tableSections"
						:layout-rows="layoutRows"
						:draggable="grouping.customGrouped.value"
						:drag-disabled="isBulkOperating"
						:columns="{
							selection: true,
							enabledFor: !!ctx.setEnabledFor,
							actions: rowActions,
						}"
						:highlighted-item-id="highlightedItemId"
						@toggle="toggleItem"
						@enabled-for="setEnabledFor"
						@remove="removeItem"
						@update="updateItem"
						@switch-version="switchVersion"
						@prefetch="prefetchRow"
						@set-section-collapsed="grouping.setCollapsed"
						@move-rows="moveRowsToSection"
					>
						<template #section-header="{ section, collapsed, toggle }">
							<ContentGroupHeader
								:name="section.label ?? ''"
								:count="section.items.length"
								:collapsed="collapsed"
								:editable="!!sectionGroup(section.id)"
								:start-editing="grouping.pendingRenameGroupId.value === section.id"
								:max-name-length="ctx.groups?.maxNameLength"
								:can-move-up="grouping.canMoveGroup(section.id, -1)"
								:can-move-down="grouping.canMoveGroup(section.id, 1)"
								:on-rename="(name: string) => grouping.renameGroup(section.id, name)"
								@toggle="toggle"
								@move-up="grouping.moveGroup(section.id, -1)"
								@move-down="grouping.moveGroup(section.id, 1)"
								@delete="(event) => requestDeleteGroup(section.id, section.label ?? '', event)"
								@editing-started="grouping.completePendingRename(section.id)"
							/>
						</template>
						<template #empty>
							<span>{{ formatMessage(messages.noContentFound) }}</span>
						</template>
					</ContentTable>
				</div>

				<EmptyState
					v-else
					:icon="BoxIcon"
					:heading="
						formatMessage(
							ctx.managed.value ? messages.noExtraContentInstalled : messages.noContentInstalled,
						)
					"
					:description="formatMessage(messages.emptyHint)"
				>
					<template #actions>
						<Button
							v-if="showRefreshWhenEmpty"
							type="quiet"
							size="lg"
							:disabled="refreshing || isContentOperating"
							@click="refresh"
						>
							<RefreshCwIcon :class="refreshing ? 'animate-spin' : ''" />
							{{ formatMessage(commonMessages.refreshButton) }}
						</Button>
						<Button
							v-tooltip="addTooltip"
							type="outlined"
							size="lg"
							:disabled="isBusy || !ctx.canAdd.value"
							@click="ctx.upload(activeType)"
						>
							<FolderOpenIcon />
							{{ formatMessage(commonMessages.uploadFilesButton) }}
						</Button>
						<Button
							v-tooltip="addTooltip"
							type="colored"
							color="brand"
							size="lg"
							:disabled="isBusy || !ctx.canAdd.value"
							@click="ctx.browse(activeType)"
						>
							<CompassIcon />
							{{ formatMessage(messages.browseContent) }}
						</Button>
					</template>
				</EmptyState>
			</template>
		</template>

		<ContentSelectionBar
			v-if="!ctx.updatesRunInBackground || bulkOperation !== 'update'"
			:selected-items="
				bulkOperation === 'update' ? (updateAllFlow?.bulkUpdateItems ?? []) : selectedItems
			"
			:content-type-label="selectionBarTypeLabel"
			:is-busy="isBusy"
			:busy-tooltip="busyMessage"
			:is-bulk-operating="isBulkOperating"
			:bulk-operation="bulkOperation"
			:bulk-progress="bulkProgress"
			:bulk-total="bulkTotal"
			:bulk-waiting="bulkWaiting"
			:bulk-item-count="updateAllFlow?.bulkItemCount ?? 0"
			:aria-label="formatMessage(commonMessages.selectionActionsLabel)"
			:toggle-items="toggleableSelectedItems"
			@clear="clearSelection"
			@enable="toggleFlow?.enableItems(toggleableSelectedItems)"
			@disable="toggleFlow?.disableEnabledItems(toggleableSelectedItems)"
		>
			<template #actions>
				<Button
					v-if="grouping.supported.value"
					v-tooltip="formatMessage(groupingMessages.group)"
					type="quiet"
					:disabled="removingFromGroup"
					:loading="grouping.creating.value"
					@click="createGroupFromSelection"
				>
					<SquarePlusIcon />
					<span class="bar-label">{{ formatMessage(groupingMessages.group) }}</span>
				</Button>
				<Button
					v-if="grouping.supported.value && groupedSelectedItems.length > 0"
					v-tooltip="formatMessage(groupingMessages.ungroup)"
					type="quiet"
					:disabled="grouping.creating.value"
					:loading="removingFromGroup"
					@click="removeSelectionFromGroups"
				>
					<MinusIcon />
					<span class="bar-label">{{ formatMessage(groupingMessages.ungroup) }}</span>
				</Button>
			</template>

			<template #actions-end>
				<Button
					v-if="supportsUpdateAll && getUpdateCandidates(selectedItems).length > 0"
					v-tooltip="busyMessage ?? formatMessage(commonMessages.updateButton)"
					:aria-label="formatMessage(commonMessages.updateButton)"
					type="quiet"
					color="green"
					:disabled="isBusy || !!updateAllFlow?.loading"
					interaction="filled"
					@click="updateAllFlow?.promptUpdate(selectedItems)"
					@mouseenter="prefetchUpdates(selectedItems)"
					@focus="prefetchUpdates(selectedItems)"
				>
					<DownloadIcon />
				</Button>

				<FloatingActionBarDivider v-if="removableSelectedItems.length > 0" />

				<Button
					v-if="removableSelectedItems.length > 0"
					v-tooltip="busyMessage ?? formatMessage(commonMessages.deleteLabel)"
					:aria-label="formatMessage(commonMessages.deleteLabel)"
					type="quiet"
					color="red"
					:disabled="isBusy"
					interaction="filled"
					@click="deleteFlow?.promptDelete([...selectedItems], $event)"
				>
					<TrashIcon />
				</Button>
			</template>
		</ContentSelectionBar>

		<ToggleFlow ref="toggleFlow" :state="flowState" />
		<DeleteFlow
			ref="deleteFlow"
			:state="flowState"
			:to-display-row="toDisplayRow"
			:disable-items="(items) => toggleFlow?.disableItems(items) ?? Promise.resolve()"
		/>
		<UpdateAllFlow
			ref="updateAllFlow"
			:state="flowState"
			:update-item="(item) => updateFlow?.openUpdate(item)"
		/>
		<UpdateFlow ref="updateFlow" />
		<ConfirmDeleteGroupModal ref="deleteGroupModal" @delete="grouping.deleteGroup" />
		<ConfirmUnlinkModal
			v-if="ctx.managed.value?.unlink"
			ref="confirmUnlinkModal"
			:server="isServer"
			:backup-tip="ctx.managed.value.card.manager.name"
			:action-disabled="isBusy"
			:action-disabled-tooltip="busyMessage"
			@unlink="ctx.managed.value?.unlink?.()"
		/>

		<slot name="modals" :switch-version="switchItemVersion" />
	</div>
</template>
