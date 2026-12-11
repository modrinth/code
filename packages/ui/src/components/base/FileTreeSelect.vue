<template>
	<div class="flex w-full min-w-0 flex-col gap-2">
		<div
			class="flex w-full min-w-0 flex-col overflow-clip"
			:class="{
				'rounded-[20px] border border-solid border-surface-4': !flush,
				'shadow-sm': !flush && !noShadow,
			}"
		>
			<div
				class="flex w-full min-w-0 select-none flex-row items-center justify-between bg-surface-3 p-3 font-medium"
			>
				<div class="flex min-w-0 flex-1 items-center gap-2.5">
					<Checkbox
						:model-value="allVisibleSelected"
						:indeterminate="someVisibleSelected && !allVisibleSelected"
						:disabled="visibleSelectableEntries.length === 0"
						@update:model-value="toggleAllVisible"
					/>
					<button
						type="button"
						class="flex min-w-0 appearance-none items-center gap-1.5 border-0 bg-transparent p-0 font-medium hover:text-contrast"
						:class="sortField === 'name' ? 'text-contrast' : 'text-primary'"
						@click="handleSort('name')"
					>
						<span class="min-w-0 truncate">{{ formatMessage(messages.name) }}</span>
						<ChevronUpIcon
							v-if="sortField === 'name' && !sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
						<ChevronDownIcon
							v-if="sortField === 'name' && sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
					</button>
				</div>
				<div class="ml-2 flex shrink-0 items-center gap-4">
					<button
						v-if="showSize"
						type="button"
						class="hidden w-[92px] appearance-none items-center gap-1 border-0 bg-transparent p-0 text-left font-medium hover:text-contrast sm:flex"
						:class="sortField === 'size' ? 'text-contrast' : 'text-primary'"
						@click="handleSort('size')"
					>
						<span>{{ formatMessage(messages.size) }}</span>
						<ChevronUpIcon
							v-if="sortField === 'size' && !sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
						<ChevronDownIcon
							v-if="sortField === 'size' && sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
					</button>
					<button
						v-if="showModified"
						type="button"
						class="hidden w-[132px] appearance-none items-center gap-1 border-0 bg-transparent p-0 text-left font-medium hover:text-contrast sm:flex"
						:class="sortField === 'modified' ? 'text-contrast' : 'text-primary'"
						@click="handleSort('modified')"
					>
						<span>{{ formatMessage(messages.modified) }}</span>
						<ChevronUpIcon
							v-if="sortField === 'modified' && !sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
						<ChevronDownIcon
							v-if="sortField === 'modified' && sortDesc"
							class="size-5 shrink-0"
							aria-hidden="true"
						/>
					</button>
					<span class="size-5 shrink-0" aria-hidden="true" />
				</div>
			</div>
			<div
				v-if="!isHomePath"
				role="button"
				tabindex="0"
				class="group flex w-full min-w-0 cursor-pointer select-none items-center gap-2.5 border-0 border-t border-solid border-surface-4 bg-surface-2 p-3 text-left hover:bg-surface-2.5 focus:!outline-none"
				@click="navigateTo(parentPath)"
				@keydown="(event) => event.key === 'Enter' && navigateTo(parentPath)"
			>
				<span class="size-5 shrink-0" aria-hidden="true" />
				<div class="flex size-5 shrink-0 items-center justify-center text-secondary">
					<UndoIcon class="size-5 group-hover:text-contrast group-focus-visible:text-contrast" />
				</div>
				<span
					class="min-w-0 flex-1 truncate text-primary group-hover:text-contrast group-focus-visible:text-contrast"
				>
					{{ formatMessage(messages.parentFolder) }}
				</span>
				<div class="ml-2 flex shrink-0 items-center gap-4">
					<span v-if="showSize" class="hidden w-[92px] sm:block" />
					<span v-if="showModified" class="hidden w-[132px] sm:block" />
					<span class="size-5 shrink-0" aria-hidden="true" />
				</div>
			</div>
			<div
				v-if="entries.length === 0"
				class="flex items-center gap-2.5 bg-surface-2 p-3 text-primary"
			>
				<FileIcon class="size-5 shrink-0" />
				<span>{{ formatMessage(messages.emptyFolderTitle) }}</span>
			</div>
			<div
				v-for="(entry, i) in entries"
				:key="`${entry.type}:${entry.path}`"
				v-tooltip="entry.disabled ? entry.disabledTooltip : undefined"
				role="button"
				tabindex="0"
				class="group flex w-full min-w-0 select-none items-center gap-2.5 border-0 border-t border-solid border-surface-4 p-3 text-left first:border-t-0 focus:!outline-none"
				:class="[
					getRowBackgroundClass(i + (isHomePath ? 0 : 1)),
					entry.disabled && entry.type === 'file'
						? 'cursor-not-allowed opacity-50'
						: 'cursor-pointer hover:bg-surface-2.5',
				]"
				@click="selectEntry(entry)"
				@keydown="(event) => event.key === 'Enter' && selectEntry(entry)"
			>
				<Checkbox
					class="shrink-0"
					:model-value="entry.checked"
					:indeterminate="entry.indeterminate"
					:disabled="entry.disabled"
					:description="entry.name"
					@click.stop
					@update:model-value="toggleEntry(entry, $event)"
				/>
				<div class="flex size-5 shrink-0 items-center justify-center text-secondary">
					<component
						:is="entry.icon"
						class="size-5 group-hover:text-contrast group-focus-visible:text-contrast"
					/>
				</div>
				<span
					:ref="(element) => setEntryNameRef(entry.path, element)"
					v-tooltip="
						entry.disabled && entry.disabledTooltip
							? undefined
							: truncatedTooltip(entryNameRefs[entry.path], entry.name)
					"
					class="min-w-0 flex-1 truncate text-primary group-hover:text-contrast group-focus-visible:text-contrast"
				>
					{{ entry.name }}
				</span>
				<div class="ml-2 flex shrink-0 items-center gap-4">
					<span v-if="showSize" class="hidden w-[92px] truncate text-left text-primary sm:block">
						{{ formatSize(entry) }}
					</span>
					<span
						v-if="showModified"
						class="hidden w-[132px] truncate text-left text-primary sm:block"
					>
						{{ formatModified(entry) }}
					</span>
					<ChevronRightIcon
						class="size-5 shrink-0 text-secondary group-hover:text-contrast group-focus-visible:text-contrast"
						:class="{ invisible: entry.type !== 'directory' }"
						aria-hidden="true"
					/>
				</div>
			</div>
			<div
				v-for="row in fillerRowCount"
				:key="`filler:${row}`"
				class="flex w-full min-w-0 select-none items-center gap-2.5 border-0 border-t border-solid border-surface-4 p-3 text-left"
				:class="getRowBackgroundClass(visibleRowCount + row - 1)"
				aria-hidden="true"
			>
				<span class="size-5 shrink-0" />
				<span class="size-5 shrink-0" />
				<span class="min-w-0 flex-1 truncate opacity-0">.</span>
				<div class="ml-2 flex shrink-0 items-center gap-4">
					<span v-if="showSize" class="hidden w-[92px] sm:block" />
					<span v-if="showModified" class="hidden w-[132px] sm:block" />
					<span class="size-5 shrink-0" />
				</div>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	ChevronDownIcon,
	ChevronRightIcon,
	ChevronUpIcon,
	FileIcon,
	UndoIcon,
} from '@modrinth/assets'
import { type Component, type ComponentPublicInstance, computed, ref, watch } from 'vue'

import { useFormatBytes } from '../../composables/format-bytes'
import { useFormatDateTime } from '../../composables/format-date-time'
import { defineMessages, useVIntl } from '../../composables/i18n'
import { getDirectoryIcon, getFileIcon } from '../../utils/auto-icons'
import { truncatedTooltip } from '../../utils/truncate'
import Checkbox from './Checkbox.vue'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	name: {
		id: 'files.table-header.name',
		defaultMessage: 'Name',
	},
	size: {
		id: 'files.table-header.size',
		defaultMessage: 'Size',
	},
	modified: {
		id: 'files.table-header.modified',
		defaultMessage: 'Modified',
	},
	itemCount: {
		id: 'files.row.item-count',
		defaultMessage: '{count, plural, one {# item} other {# items}}',
	},
	parentFolder: {
		id: 'files.row.parent-folder',
		defaultMessage: 'Parent folder',
	},
	emptyFolderTitle: {
		id: 'files.layout.empty-folder-title',
		defaultMessage: 'This folder is empty',
	},
})

export type FileTreeSelectItem = {
	path: string
	type?: 'directory' | 'file'
	disabled?: boolean
	disabledTooltip?: string
	size?: number
	modified?: number
	count?: number
}

type NormalizedFileTreeSelectItem = FileTreeSelectItem & {
	name: string
	normalizedPath: string
}

type FileTreeSelectEntry = {
	path: string
	name: string
	type: 'directory' | 'file'
	icon: Component
	checked: boolean
	indeterminate: boolean
	disabled: boolean
	disabledTooltip?: string
	size?: number
	modified?: number
	count?: number
	item?: NormalizedFileTreeSelectItem
}

type FileTreeSelectionRuleNode = {
	selected?: boolean
	children: Map<string, FileTreeSelectionRuleNode>
}

type FileTreeSelectSortField = 'name' | 'size' | 'modified'

const formatBytes = useFormatBytes()
const formatDateTime = useFormatDateTime({
	year: '2-digit',
	month: '2-digit',
	day: '2-digit',
	hour: 'numeric',
	minute: 'numeric',
})

const props = withDefaults(
	defineProps<{
		items: FileTreeSelectItem[]
		modelValue: string[]
		excludedPaths: string[]
		lazy?: boolean
		showSize?: boolean
		showModified?: boolean
		flush?: boolean
		noShadow?: boolean
	}>(),
	{
		items: () => [],
		modelValue: () => [],
		lazy: false,
		showSize: true,
		showModified: true,
		flush: false,
		noShadow: false,
	},
)

const emit = defineEmits<{
	(e: 'update:modelValue' | 'update:excludedPaths', value: string[]): void
	(e: 'navigate', path: string): void
}>()

const currentPath = ref('')
const sortField = ref<FileTreeSelectSortField>('name')
const sortDesc = ref(false)
const entryNameRefs = ref<Record<string, HTMLElement | null>>({})
const isHomePath = computed(() => currentPath.value === '')
const parentPath = computed(() => currentPath.value.split('/').slice(0, -1).join('/'))
const initialMinimumRowCount = ref(0)

const normalizedItems = computed(() => {
	const items = new Map<string, NormalizedFileTreeSelectItem>()
	for (const item of props.items) {
		const normalizedPath = normalizePath(item.path)
		if (!normalizedPath) continue
		items.set(normalizedPath, {
			...item,
			path: item.path,
			name: getName(normalizedPath),
			normalizedPath,
		})
	}
	return [...items.values()]
})

const includedPaths = computed(() => new Set(props.modelValue.map((path) => normalizePath(path))))
const excludedPaths = computed(
	() => new Set(props.excludedPaths.map((path) => normalizePath(path))),
)

const selectionRuleTree = computed(() => {
	const root: FileTreeSelectionRuleNode = { children: new Map() }

	for (const path of includedPaths.value) {
		addSelectionRule(root, path, true)
	}
	for (const path of excludedPaths.value) {
		addSelectionRule(root, path, false)
	}

	return root
})

const folderPaths = computed(() => {
	const paths = new Set<string>()
	for (const item of normalizedItems.value) {
		const segments = item.normalizedPath.split('/')
		for (let i = 1; i < segments.length; i++) {
			paths.add(segments.slice(0, i).join('/'))
		}
		if (item.type === 'directory') {
			paths.add(item.normalizedPath)
		}
	}
	return paths
})

const entries = computed<FileTreeSelectEntry[]>(() => {
	const directories = new Map<string, FileTreeSelectEntry>()
	const files: FileTreeSelectEntry[] = []
	const currentSegments = currentPath.value ? currentPath.value.split('/') : []

	for (const item of normalizedItems.value) {
		const segments = item.normalizedPath.split('/')
		if (!isInCurrentPath(segments, currentSegments)) continue

		const remaining = segments.slice(currentSegments.length)
		if (remaining.length > 1) {
			const directoryName = remaining[0]
			const directoryPath = [...currentSegments, directoryName].join('/')
			if (!directories.has(directoryPath)) {
				directories.set(directoryPath, buildDirectoryEntry(directoryPath, directoryName))
			}
		} else if (remaining.length === 1) {
			if (item.type === 'directory') {
				directories.set(
					item.normalizedPath,
					buildDirectoryEntry(item.normalizedPath, item.name, item),
				)
			} else {
				files.push(buildFileEntry(item))
			}
		}
	}

	return [...directories.values(), ...files].sort(compareEntries)
})

const visibleSelectableEntries = computed(() => entries.value.filter((entry) => !entry.disabled))

const allVisibleSelected = computed(
	() =>
		visibleSelectableEntries.value.length > 0 &&
		visibleSelectableEntries.value.every((entry) => entry.checked && !entry.indeterminate),
)

const someVisibleSelected = computed(() =>
	visibleSelectableEntries.value.some((entry) => entry.checked || entry.indeterminate),
)

const visibleRowCount = computed(
	() => entries.value.length + (isHomePath.value ? 0 : 1) + (entries.value.length === 0 ? 1 : 0),
)

const fillerRowCount = computed(() =>
	Math.max(0, initialMinimumRowCount.value - visibleRowCount.value),
)

watch(
	normalizedItems,
	() => {
		if (!props.lazy && currentPath.value && !folderPaths.value.has(currentPath.value)) {
			currentPath.value = ''
		}
	},
	{ immediate: true },
)

watch(
	visibleRowCount,
	(rowCount) => {
		if (isHomePath.value && rowCount > 1 && initialMinimumRowCount.value === 0) {
			initialMinimumRowCount.value = rowCount
		}
	},
	{ immediate: true },
)

watch(
	isHomePath,
	() => {
		if (isHomePath.value && visibleRowCount.value > 1 && initialMinimumRowCount.value === 0) {
			initialMinimumRowCount.value = visibleRowCount.value
		}
	},
	{ flush: 'post' },
)

function normalizePath(path: string) {
	return path.replaceAll('\\', '/').split('/').filter(Boolean).join('/')
}

function getName(path: string) {
	return path.split('/').pop() ?? path
}

function getParentPath(path: string) {
	return path.split('/').slice(0, -1).join('/')
}

function addSelectionRule(root: FileTreeSelectionRuleNode, path: string, selected: boolean) {
	if (!path) return

	let node = root
	for (const segment of path.split('/')) {
		let child = node.children.get(segment)
		if (!child) {
			child = { children: new Map() }
			node.children.set(segment, child)
		}
		node = child
	}
	node.selected = selected
}

function getSelectionRuleNode(path: string) {
	let node = selectionRuleTree.value
	if (!path) return node

	for (const segment of path.split('/')) {
		const child = node.children.get(segment)
		if (!child) return undefined
		node = child
	}

	return node
}

function isPathSelected(path: string) {
	let node = selectionRuleTree.value
	let selected = node.selected ?? false

	for (const segment of path.split('/').filter(Boolean)) {
		const child = node.children.get(segment)
		if (!child) break
		node = child
		selected = node.selected ?? selected
	}

	return selected
}

function hasDescendantSelectionRule(path: string) {
	const node = getSelectionRuleNode(path)
	return node !== undefined && node.children.size > 0
}

function isInCurrentPath(segments: string[], currentSegments: string[]) {
	if (segments.length <= currentSegments.length) return false
	return currentSegments.every((segment, index) => segments[index] === segment)
}

function handleSort(field: FileTreeSelectSortField) {
	if (sortField.value === field) {
		sortDesc.value = !sortDesc.value
	} else {
		sortField.value = field
		sortDesc.value = false
	}
}

function getRowBackgroundClass(index: number) {
	return index % 2 === 0 ? 'bg-surface-2' : 'bg-surface-1.5'
}

function compareEntries(a: FileTreeSelectEntry, b: FileTreeSelectEntry) {
	if (a.type !== b.type) return a.type === 'directory' ? -1 : 1

	switch (sortField.value) {
		case 'modified':
			return sortDesc.value
				? getModifiedSortValue(a) - getModifiedSortValue(b)
				: getModifiedSortValue(b) - getModifiedSortValue(a)
		case 'size':
			return sortDesc.value
				? getSizeSortValue(a) - getSizeSortValue(b)
				: getSizeSortValue(b) - getSizeSortValue(a)
		default:
			return sortDesc.value
				? b.name.localeCompare(a.name, undefined, { numeric: true, sensitivity: 'base' })
				: a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' })
	}
}

function getSizeSortValue(entry: FileTreeSelectEntry) {
	return entry.type === 'directory' ? (entry.count ?? 0) : (entry.size ?? 0)
}

function getModifiedSortValue(entry: FileTreeSelectEntry) {
	return entry.modified ?? 0
}

function getFolderDescendants(path: string) {
	return normalizedItems.value.filter((item) => item.normalizedPath.startsWith(`${path}/`))
}

function getFolderChildCount(path: string) {
	const children = new Set<string>()
	const prefix = `${path}/`
	for (const item of normalizedItems.value) {
		if (!item.normalizedPath.startsWith(prefix)) continue

		const relativePath = item.normalizedPath.slice(prefix.length)
		const [childName] = relativePath.split('/')
		if (childName) {
			children.add(childName)
		}
	}
	return children.size
}

function getLatestModified(items: NormalizedFileTreeSelectItem[]) {
	const modified = items
		.map((item) => item.modified)
		.filter((value): value is number => typeof value === 'number' && Number.isFinite(value))

	if (modified.length === 0) return undefined
	return Math.max(...modified)
}

function buildDirectoryEntry(
	path: string,
	name: string,
	item?: NormalizedFileTreeSelectItem,
): FileTreeSelectEntry {
	const descendants = item ? [] : getFolderDescendants(path)
	const selectableDescendants = descendants.filter((item) => !item.disabled)
	const selected = isPathSelected(path)
	const indeterminate = hasDescendantSelectionRule(path)
	const disabled = item ? (item.disabled ?? false) : selectableDescendants.length === 0

	return {
		path,
		name,
		type: 'directory',
		icon: getDirectoryIcon(name),
		checked: selected && !indeterminate && !disabled,
		indeterminate,
		disabled,
		disabledTooltip: item?.disabledTooltip,
		modified: item?.modified ?? getLatestModified(descendants),
		count: item?.count ?? (item ? undefined : getFolderChildCount(path)),
		item,
	}
}

function buildFileEntry(item: NormalizedFileTreeSelectItem): FileTreeSelectEntry {
	return {
		path: item.normalizedPath,
		name: item.name,
		type: 'file',
		icon: getFileIcon(item.name),
		checked: !item.disabled && isPathSelected(item.normalizedPath),
		indeterminate: false,
		disabled: item.disabled ?? false,
		disabledTooltip: item.disabledTooltip,
		size: item.size,
		modified: item.modified,
		item,
	}
}

function navigateTo(path: string) {
	currentPath.value = path
	emit('navigate', path)
}

function setEntryNameRef(path: string, element: Element | ComponentPublicInstance | null) {
	if (element instanceof HTMLElement) {
		entryNameRefs.value[path] = element
	} else {
		entryNameRefs.value[path] = null
	}
}

function selectEntry(entry: FileTreeSelectEntry) {
	if (entry.type === 'directory') {
		navigateTo(entry.path)
	} else {
		toggleEntry(entry, !entry.checked)
	}
}

function toggleEntry(entry: FileTreeSelectEntry, selected: boolean) {
	if (entry.disabled) return

	updateSelection(entry.path, selected)
}

function updateSelection(path: string, selected: boolean) {
	const nextSelectedPaths = new Set(includedPaths.value)
	const nextExcludedPaths = new Set(excludedPaths.value)
	applySelection(nextSelectedPaths, nextExcludedPaths, path, selected)
	emitSelection(nextSelectedPaths, nextExcludedPaths)
}

function applySelection(
	nextSelectedPaths: Set<string>,
	nextExcludedPaths: Set<string>,
	path: string,
	selected: boolean,
) {
	const normalizedPath = normalizePath(path)
	if (!normalizedPath) return

	removePathAndDescendants(nextSelectedPaths, normalizedPath)
	removePathAndDescendants(nextExcludedPaths, normalizedPath)

	const inheritedSelection = resolveSelectionFromSets(
		getParentPath(normalizedPath),
		nextSelectedPaths,
		nextExcludedPaths,
	)
	if (inheritedSelection !== selected) {
		const targetPaths = selected ? nextSelectedPaths : nextExcludedPaths
		targetPaths.add(normalizedPath)
	}
}

function removePathAndDescendants(paths: Set<string>, path: string) {
	const prefix = `${path}/`
	for (const candidate of paths) {
		if (candidate === path || candidate.startsWith(prefix)) {
			paths.delete(candidate)
		}
	}
}

function resolveSelectionFromSets(
	path: string,
	includedPaths: Set<string>,
	excludedPaths: Set<string>,
) {
	let selected = false
	let prefix = ''

	for (const segment of path.split('/').filter(Boolean)) {
		prefix = prefix ? `${prefix}/${segment}` : segment
		if (includedPaths.has(prefix)) selected = true
		if (excludedPaths.has(prefix)) selected = false
	}

	return selected
}

function emitSelection(includedPaths: Set<string>, excludedPaths: Set<string>) {
	emit('update:modelValue', [...includedPaths])
	emit('update:excludedPaths', [...excludedPaths])
}

function toggleAllVisible(selected: boolean) {
	const nextSelectedPaths = new Set(includedPaths.value)
	const nextExcludedPaths = new Set(excludedPaths.value)

	if (currentPath.value) {
		applySelection(nextSelectedPaths, nextExcludedPaths, currentPath.value, selected)
	} else {
		for (const entry of visibleSelectableEntries.value) {
			applySelection(nextSelectedPaths, nextExcludedPaths, entry.path, selected)
		}
	}

	emitSelection(nextSelectedPaths, nextExcludedPaths)
}

function formatSize(entry: FileTreeSelectEntry) {
	if (entry.type === 'directory') {
		if (entry.count === undefined) return ''
		return formatMessage(messages.itemCount, { count: entry.count })
	}

	if (entry.size === undefined) return ''
	return formatBytes(entry.size)
}

function formatModified(entry: FileTreeSelectEntry) {
	if (entry.modified === undefined) return ''
	return formatDateTime(new Date(entry.modified * 1000))
}
</script>
