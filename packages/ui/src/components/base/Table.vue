<template>
	<div class="card-surface bg-transparent overflow-hidden">
		<div v-if="hasHeaderSlot" class="border-0 border-b border-surface-4 bg-surface-3 p-4">
			<slot name="header" />
		</div>
		<div class="overflow-x-auto overflow-y-hidden">
			<table
				class="w-full border-separate border-spacing-0 border-surface-4"
				:class="tableLayout === 'auto' ? 'table-auto' : 'table-fixed'"
				:style="tableMinWidth ? { minWidth: tableMinWidth } : undefined"
			>
				<colgroup>
					<col v-if="showSelection" class="w-12" />
					<col
						v-for="column in columns"
						:key="column.key"
						:style="column.width ? { width: column.width } : undefined"
					/>
				</colgroup>
				<thead class="">
					<tr class="bg-surface-3">
						<th v-if="showSelection" class="w-12">
							<Checkbox
								:model-value="allSelected"
								:indeterminate="someSelected"
								class="shrink-0 p-4 focus-visible:!outline-none"
								@update:model-value="toggleSelectAll"
							/>
						</th>
						<th
							v-for="column in columns"
							:key="column.key"
							class="h-12 pr-2 first:pl-4 last:pr-4"
							:class="[
								`text-${column.align ?? 'left'}`,
								column.enableSorting ? 'cursor-pointer select-none' : '',
								column.headerClass,
							]"
							:style="column.width ? { width: column.width } : undefined"
							@click="column.enableSorting ? handleSort(column.key) : undefined"
						>
							<slot :name="`header-${column.key}`" :column="column">
								<span
									v-if="column.label || column.enableSorting"
									class="inline-flex min-w-0 max-w-full items-center gap-1 font-semibold"
									:class="{
										'text-contrast': sortColumn === column.key,
										'-mr-1': sortColumn === column.key || reservesSortIcon(column),
									}"
								>
									<span
										v-tooltip="headerTooltips[column.key]"
										class="min-w-0 truncate"
										@mouseenter="measureHeader(column.key, column.label, $event)"
									>
										{{ column.label ?? '' }}
									</span>
									<template v-if="column.enableSorting">
										<ChevronUpIcon
											v-if="sortColumn === column.key && sortDirection === 'asc'"
											class="size-4 shrink-0"
										/>
										<ChevronDownIcon
											v-else-if="sortColumn === column.key && sortDirection === 'desc'"
											class="size-4 shrink-0"
										/>
										<ChevronDownIcon
											v-else-if="reservesSortIcon(column)"
											class="invisible size-4 shrink-0"
											aria-hidden="true"
										/>
									</template>
								</span>
							</slot>
						</th>
					</tr>
				</thead>
				<TransitionGroup
					v-if="rowTransitionName && !virtualized"
					:name="rowTransitionName"
					tag="tbody"
				>
					<tr v-if="data.length === 0" key="empty" class="bg-surface-2">
						<td :colspan="columnSpan" class="border-0 border-t border-surface-4 p-0">
							<slot name="empty-state">
								<div class="text-secondary flex h-64 items-center justify-center">
									No data available.
								</div>
							</slot>
						</td>
					</tr>
					<template v-else>
						<template
							v-for="(row, rowIndex) in renderedRows"
							:key="getRowPartRenderKey(row, getAbsoluteRowIndex(rowIndex), 'group')"
						>
							<tr
								:class="getRowClass(row, getAbsoluteRowIndex(rowIndex))"
								@click="handleRowClick(row, getAbsoluteRowIndex(rowIndex), $event)"
								@mouseenter="emit('rowHover', row, getAbsoluteRowIndex(rowIndex))"
							>
								<td
									v-if="showSelection"
									class="w-12 border-0 border-t border-surface-4 focus:outline-none"
								>
									<Checkbox
										:model-value="isSelected(row)"
										class="shrink-0 p-4 -outline-offset-[14px] outline rounded-2xl"
										@update:model-value="
											(selectRow, event) => toggleSelection(row, selectRow, event)
										"
									/>
								</td>
								<td
									v-for="column in columns"
									:key="column.key"
									class="text-secondary h-14 overflow-hidden first:pl-4 last:pr-4 border-0 border-t border-surface-4"
									:class="[`text-${column.align ?? 'left'}`, column.cellClass]"
								>
									<slot
										:name="`cell-${column.key}`"
										:row="row"
										:value="row[column.key]"
										:column="column"
										:index="getAbsoluteRowIndex(rowIndex)"
									>
										{{ row[column.key] ?? '' }}
									</slot>
								</td>
							</tr>
							<tr
								v-if="isRowBelowVisible(row, getAbsoluteRowIndex(rowIndex))"
								:class="getRowBelowClass(row, getAbsoluteRowIndex(rowIndex))"
								@click="handleRowClick(row, getAbsoluteRowIndex(rowIndex), $event)"
								@mouseenter="emit('rowHover', row, getAbsoluteRowIndex(rowIndex))"
							>
								<td :colspan="columnSpan" class="p-0">
									<slot name="row-below" :row="row" :index="getAbsoluteRowIndex(rowIndex)" />
								</td>
							</tr>
						</template>
					</template>
				</TransitionGroup>
				<tbody v-else :ref="setListContainer">
					<tr v-if="data.length === 0" class="bg-surface-2">
						<td :colspan="columnSpan" class="border-0 border-t border-surface-4 p-0">
							<slot name="empty-state">
								<div class="text-secondary flex h-64 items-center justify-center">
									No data available.
								</div>
							</slot>
						</td>
					</tr>
					<template v-else>
						<tr v-if="virtualized && topSpacerHeight > 0" aria-hidden="true">
							<td
								:colspan="columnSpan"
								class="border-0 p-0"
								:style="{ height: `${topSpacerHeight}px` }"
							></td>
						</tr>
						<template
							v-for="(row, rowIndex) in renderedRows"
							:key="getRowPartRenderKey(row, getAbsoluteRowIndex(rowIndex), 'group')"
						>
							<tr
								:class="getRowClass(row, getAbsoluteRowIndex(rowIndex))"
								@click="handleRowClick(row, getAbsoluteRowIndex(rowIndex), $event)"
								@mouseenter="emit('rowHover', row, getAbsoluteRowIndex(rowIndex))"
							>
								<td
									v-if="showSelection"
									class="w-12 border-0 border-t border-surface-4 focus:outline-none"
								>
									<Checkbox
										:model-value="isSelected(row)"
										class="shrink-0 p-4 -outline-offset-[14px] outline rounded-2xl"
										@update:model-value="
											(selectRow, event) => toggleSelection(row, selectRow, event)
										"
									/>
								</td>
								<td
									v-for="column in columns"
									:key="column.key"
									class="text-secondary h-14 overflow-hidden first:pl-4 last:pr-4 border-0 border-t border-surface-4"
									:class="[`text-${column.align ?? 'left'}`, column.cellClass]"
								>
									<slot
										:name="`cell-${column.key}`"
										:row="row"
										:value="row[column.key]"
										:column="column"
										:index="getAbsoluteRowIndex(rowIndex)"
									>
										{{ row[column.key] ?? '' }}
									</slot>
								</td>
							</tr>
							<tr
								v-if="isRowBelowVisible(row, getAbsoluteRowIndex(rowIndex))"
								:class="getRowBelowClass(row, getAbsoluteRowIndex(rowIndex))"
								@click="handleRowClick(row, getAbsoluteRowIndex(rowIndex), $event)"
								@mouseenter="emit('rowHover', row, getAbsoluteRowIndex(rowIndex))"
							>
								<td :colspan="columnSpan" class="p-0">
									<slot name="row-below" :row="row" :index="getAbsoluteRowIndex(rowIndex)" />
								</td>
							</tr>
						</template>
						<tr v-if="virtualized && bottomSpacerHeight > 0" aria-hidden="true">
							<td
								:colspan="columnSpan"
								class="border-0 p-0"
								:style="{ height: `${bottomSpacerHeight}px` }"
							></td>
						</tr>
					</template>
				</tbody>
			</table>
		</div>
	</div>
</template>

<script
	setup
	lang="ts"
	generic="K extends string = string, T extends Record<string, unknown> = Record<K, unknown>"
>
import { ChevronDownIcon, ChevronUpIcon } from '@modrinth/assets'
import { computed, ref, toRef, useSlots } from 'vue'

import { useVirtualScroll } from '../../composables/virtual-scroll'
import { truncatedTooltip } from '../../utils/truncate'
import Checkbox from './Checkbox.vue'

export type TableColumnAlign = 'left' | 'center' | 'right'
export type SortDirection = 'asc' | 'desc'
export type TableLayout = 'fixed' | 'auto'

/**
 * Defines a table column configuration.
 * @template K - The column key is used to get cell data of row
 */
export interface TableColumn<K extends string = string> {
	key: K
	label?: string
	align?: TableColumnAlign
	enableSorting?: boolean
	defaultSortDirection?: SortDirection
	/**
	 * CSS width value for the column: a plain length or percentage (e.g., '200px', '10rem', '20%').
	 * WebKit treats calc(), clamp(), min() and max() as 'auto' on table columns.
	 */
	width?: string
	headerClass?: string
	cellClass?: string
}

const props = withDefaults(
	defineProps<{
		columns: TableColumn<K>[]
		data: T[] /* Row data for table */
		showSelection?: boolean
		rowKey?: keyof T /* The key used to uniquely identify each row */
		selectionKey?: keyof T /* The key used to identify selectable rows */
		selectionData?: T[] /* The complete selectable data set when data is paginated */
		selectionIds?: unknown[] /* Complete selectable IDs when callers do not want to retain row objects */
		virtualized?: boolean
		virtualRowHeight?: number
		virtualBufferSize?: number /* The number of extra rows rendered above and below the visible viewport */
		rowTransitionName?: string
		/**
		 * Sets a minimum width for the table content, allowing horizontal overflow below that width.
		 */
		tableMinWidth?: string
		tableLayout?: TableLayout
		rowBelowVisible?: boolean | ((row: T, index: number) => boolean)
		rowClass?: string | ((row: T, index: number) => string)
		rowClickable?: boolean | ((row: T, index: number) => boolean)
	}>(),
	{
		showSelection: false,
		rowKey: 'id' as keyof T,
		tableLayout: 'fixed',
		virtualized: false,
		virtualRowHeight: 56,
		virtualBufferSize: 5,
	},
)

const selectedIds = defineModel<unknown[]>('selectedIds', { default: () => [] })
const sortColumn = defineModel<string | undefined>('sortColumn')
const sortDirection = defineModel<SortDirection>('sortDirection', { default: 'asc' })
const slots = useSlots()
/** Full header labels, shown only for headers that are cut off. */
const headerTooltips = ref<Record<string, string | undefined>>({})
function measureHeader(key: string, label: string | undefined, event: MouseEvent) {
	headerTooltips.value[key] = truncatedTooltip(event.currentTarget as HTMLElement, label ?? '')
}
const selectionAnchorId = ref<unknown>()
const hasHeaderSlot = computed(() => Boolean(slots.header))
const hasRowBelowSlot = computed(() => Boolean(slots['row-below']))
const columnSpan = computed(() => Math.max(props.columns.length + (props.showSelection ? 1 : 0), 1))

const {
	listContainer,
	totalHeight,
	visibleRange,
	visibleTop: topSpacerHeight,
	visibleItems,
} = useVirtualScroll<T>(
	toRef(() => props.data),
	{
		itemHeight: props.virtualRowHeight,
		bufferSize: props.virtualBufferSize,
		enabled: toRef(() => props['virtualized']),
	},
)

const renderedRows = computed(() => (props.virtualized ? visibleItems.value : props.data))
const bottomSpacerHeight = computed(() => {
	if (!props.virtualized) {
		return 0
	}

	return Math.max(
		0,
		totalHeight.value - topSpacerHeight.value - renderedRows.value.length * props.virtualRowHeight,
	)
})

const emit = defineEmits<{
	sort: [column: string, direction: SortDirection]
	rowClick: [row: T, index: number, event: MouseEvent]
	rowHover: [row: T, index: number]
}>()

const selectableRows = computed(() => props.selectionData ?? props.data)
const selectableRowIds = computed(
	() => props.selectionIds ?? selectableRows.value.map((row) => getSelectionId(row)),
)
const selectedIdSet = computed(() => new Set(selectedIds.value))
const selectedSelectableIdCount = computed(() => {
	let count = 0
	for (const id of selectableRowIds.value) {
		if (selectedIdSet.value.has(id)) {
			count++
		}
	}
	return count
})
const allSelected = computed(
	() =>
		selectableRowIds.value.length > 0 &&
		selectedSelectableIdCount.value === selectableRowIds.value.length,
)
const someSelected = computed(
	() =>
		selectedSelectableIdCount.value > 0 &&
		selectedSelectableIdCount.value < selectableRowIds.value.length,
)

function getRowId(row: T): unknown {
	return row[props.rowKey as keyof T]
}

function getSelectionId(row: T): unknown {
	return row[(props.selectionKey ?? props.rowKey) as keyof T]
}

function setListContainer(element: unknown) {
	listContainer.value = props.virtualized ? (element as HTMLElement | null) : null
}

function getAbsoluteRowIndex(rowIndex: number): number {
	return props.virtualized ? visibleRange.value.start + rowIndex : rowIndex
}

function getRowRenderKey(row: T, rowIndex: number): PropertyKey {
	const rowId = getRowId(row)
	if (typeof rowId === 'string' || typeof rowId === 'number' || typeof rowId === 'symbol') {
		return rowId
	}

	return rowIndex
}

function getRowPartRenderKey(row: T, rowIndex: number, part: 'group' | 'row' | 'below'): string {
	return `${String(getRowRenderKey(row, rowIndex))}-${part}`
}

function isRowBelowVisible(row: T, rowIndex: number): boolean {
	if (!hasRowBelowSlot.value || props.virtualized) {
		return false
	}

	if (typeof props.rowBelowVisible === 'function') {
		return props.rowBelowVisible(row, rowIndex)
	}

	return props.rowBelowVisible ?? true
}

function getRowClass(row: T, rowIndex: number): string[] {
	const baseClass = rowIndex % 2 === 0 ? 'bg-surface-2' : 'bg-surface-1.5'
	const customClass =
		typeof props.rowClass === 'function' ? props.rowClass(row, rowIndex) : props.rowClass

	return customClass ? [baseClass, customClass] : [baseClass]
}

function getRowBelowClass(row: T, rowIndex: number): string[] {
	const classes = [
		rowIndex % 2 === 0 ? 'bg-surface-2' : 'bg-surface-1.5',
		'table-row-below',
		'transition-[filter]',
	]

	if (isRowClickable(row, rowIndex)) {
		classes.push('cursor-pointer')
	}

	return classes
}

function isRowClickable(row: T, rowIndex: number): boolean {
	return typeof props.rowClickable === 'function'
		? props.rowClickable(row, rowIndex)
		: props.rowClickable === true
}

function isNoRowClickTarget(event: MouseEvent): boolean {
	const target = event.target
	const currentTarget = event.currentTarget
	if (!(target instanceof Element) || !(currentTarget instanceof Element)) {
		return false
	}

	const noRowClickTarget = target.closest('[data-no-row-click]')
	return noRowClickTarget !== null && noRowClickTarget !== currentTarget
}

function handleRowClick(row: T, rowIndex: number, event: MouseEvent) {
	if (!isRowClickable(row, rowIndex) || isNoRowClickTarget(event)) {
		return
	}

	emit('rowClick', row, rowIndex, event)
}

function isSelected(row: T): boolean {
	return selectedIdSet.value.has(getSelectionId(row))
}

function toggleSelection(row: T, selectRow: boolean, event?: MouseEvent) {
	const id = getSelectionId(row)
	const rowIndex = selectableRowIds.value.findIndex((selectableId) => selectableId === id)
	const anchorIndex = selectableRowIds.value.findIndex(
		(selectableId) => selectableId === selectionAnchorId.value,
	)

	if (event?.shiftKey && rowIndex !== -1 && anchorIndex !== -1) {
		const startIndex = Math.min(rowIndex, anchorIndex)
		const endIndex = Math.max(rowIndex, anchorIndex)
		const rangeIds = selectableRowIds.value.slice(startIndex, endIndex + 1)

		if (selectRow) {
			const nextSelectedIds = [...selectedIds.value]
			const nextSelectedIdSet = new Set(nextSelectedIds)
			for (const rangeId of rangeIds) {
				if (!nextSelectedIdSet.has(rangeId)) {
					nextSelectedIds.push(rangeId)
					nextSelectedIdSet.add(rangeId)
				}
			}
			selectedIds.value = nextSelectedIds
		} else {
			const rangeIdSet = new Set(rangeIds)
			selectedIds.value = selectedIds.value.filter((selectedId) => !rangeIdSet.has(selectedId))
		}
	} else {
		selectedIds.value = selectRow
			? [...selectedIds.value, id]
			: selectedIds.value.filter((selectedId) => selectedId !== id)
	}

	selectionAnchorId.value = id
}

function toggleSelectAll(selectAll: boolean) {
	selectionAnchorId.value = undefined
	if (selectAll) {
		selectedIds.value = [...selectableRowIds.value]
	} else {
		selectedIds.value = []
	}
}

function reservesSortIcon(column: TableColumn<K>): boolean {
	return props.tableLayout === 'auto' && !!column.enableSorting && sortColumn.value !== column.key
}

function handleSort(columnKey: string) {
	const column = props.columns.find((column) => column.key === columnKey)
	const defaultDirection = column?.defaultSortDirection ?? 'asc'
	const newDirection: SortDirection =
		sortColumn.value === columnKey && sortDirection.value === defaultDirection
			? getOppositeSortDirection(defaultDirection)
			: defaultDirection
	sortColumn.value = columnKey
	sortDirection.value = newDirection
	emit('sort', columnKey, newDirection)
}

function getOppositeSortDirection(direction: SortDirection): SortDirection {
	return direction === 'asc' ? 'desc' : 'asc'
}
</script>
