<template>
	<div class="flex min-h-0 min-w-0 flex-1 flex-col">
		<div
			ref="tabStrip"
			role="tablist"
			aria-label="Rule and module editors"
			class="flex shrink-0 items-stretch overflow-x-auto overflow-y-hidden border-0 border-b border-solid border-surface-4 bg-surface-3"
			@wheel="onTabStripWheel"
		>
			<div
				v-for="tab in tabs"
				:key="tab.id ?? 'rule'"
				role="presentation"
				class="flex max-w-60 shrink-0 items-center border-0 border-r border-solid border-surface-4"
				:class="
					tab.id === selectedId ? 'bg-surface-2 text-contrast' : 'text-secondary hover:bg-surface-4'
				"
				@mousedown.middle="tab.id !== undefined && $event.preventDefault()"
				@auxclick.middle="tab.id !== undefined && closeTab(tab.id)"
			>
				<button
					:id="tabId(tab.id)"
					type="button"
					role="tab"
					:aria-controls="
						tab.id === undefined || tab.id === selectedId ? panelId(tab.id) : undefined
					"
					:aria-selected="tab.id === selectedId"
					:tabindex="tab.id === selectedId ? 0 : -1"
					:title="tab.label"
					class="custom-focus-indicator flex min-w-0 cursor-pointer items-center gap-2 border-0 bg-transparent px-3 py-2 text-left text-sm font-medium"
					@click="selectedId = tab.id"
					@keydown="onTabKeydown($event, tab.id)"
				>
					<span class="truncate">{{ tab.label }}</span>
					<template v-if="tab.status">
						<span
							class="size-2 shrink-0 rounded-full"
							:class="tab.status === 'error' ? 'bg-red' : 'bg-brand'"
							aria-hidden="true"
						/>
						<span class="sr-only">
							{{ tab.status === 'error' ? 'Unsaved changes with errors' : 'Unsaved changes' }}
						</span>
					</template>
				</button>
				<IconButton
					v-if="tab.id !== undefined"
					type="quiet"
					size="xs"
					:label="`Close ${tab.label} tab`"
					:disabled="isDisabled"
					class="mr-1 shrink-0"
					@click="closeTab(tab.id)"
				>
					<XIcon aria-hidden="true" />
				</IconButton>
			</div>
		</div>
		<div class="flex min-h-0 min-w-0 flex-1 flex-col">
			<div
				v-show="!selected"
				:id="panelId()"
				role="tabpanel"
				:aria-labelledby="tabId()"
				class="flex min-h-0 min-w-0 flex-1 flex-col"
			>
				<slot :line-number-digits="lineNumberDigits" />
			</div>
			<div
				v-if="selected"
				:id="panelId(selected.id)"
				role="tabpanel"
				:aria-labelledby="tabId(selected.id)"
				class="flex h-[min(65dvh,36rem)] min-h-0 min-w-0 flex-col lg:h-auto lg:flex-1"
			>
				<RhaiExpressionEditor
					:id="scriptId"
					:key="selected.id"
					v-model="selected.draft.script"
					:modules="draftModules"
					:runtime="runtime"
					class="min-h-0 flex-1"
					:disabled="isDisabled"
					:line-number-digits="lineNumberDigits"
					:word-wrap="wordWrap"
					label="Module script"
					variant="source"
					frameless
				/>
				<p
					v-if="selected.saved && selected.draft.name !== selected.saved.name"
					class="m-0 shrink-0 break-words px-3 py-1 text-sm text-secondary"
				>
					Rules and modules that import “{{ selected.saved.name }}” may fail in staging until their
					imports are updated.
				</p>
				<p
					v-if="selectedValidationError"
					role="alert"
					class="m-0 shrink-0 px-3 py-1 text-sm text-red"
				>
					{{ selectedValidationError }}
				</p>
				<p
					v-if="selected.saveError"
					role="alert"
					class="m-0 shrink-0 break-words px-3 py-1 text-sm text-red"
				>
					Could not save {{ moduleLabel(selected) }}. {{ selected.saveError }}
				</p>
			</div>
			<slot name="test-projects" />
		</div>
	</div>
	<NewModal
		ref="deleteModal"
		header="Delete shared module?"
		max-width="32rem"
		fade="danger"
		:disable-close="isDeleting"
	>
		<div class="flex flex-col gap-3 break-words">
			<p class="m-0">
				{{
					deleteTarget?.savedName
						? `Permanently delete “${deleteTarget.label}” from staging?`
						: `Remove the draft for “${deleteTarget?.label}”?`
				}}
			</p>
			<p v-if="deleteTarget?.savedName" class="m-0 text-secondary">
				Rules and modules that import it may fail in staging until their imports are updated.
			</p>
			<p v-if="deleteError" role="alert" class="m-0 text-sm text-red">
				Could not delete module. {{ deleteError.message }}
			</p>
		</div>
		<template #actions>
			<div class="flex flex-wrap justify-end gap-2">
				<Button :disabled="isDeleting" @click="deleteModal?.hide()">Cancel</Button>
				<Button
					type="colored"
					color="red"
					:disabled="isDeleting"
					:loading="isDeleting"
					@click="deleteModule"
				>
					Delete module
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import type { ProjectFlagModule, SaveProjectFlagModuleRequest } from '@modrinth/api-client'
import { XIcon } from '@modrinth/assets'
import {
	Button,
	IconButton,
	injectModrinthClient,
	injectNotificationManager,
	NewModal,
} from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import { useLocalStorage } from '@vueuse/core'
import { computed, nextTick, ref, useId, useTemplateRef, watch } from 'vue'

import { projectFlagModulesQueryOptions } from '~/composables/queries/project-flag'

import RhaiExpressionEditor from './expression-editor.vue'
import type { ModuleListEntry } from './input-schema/module-list-item.vue'
import type { RhaiEditorRuntime } from './rhai-editor-runtime'

const props = defineProps<{
	modules?: ProjectFlagModule[]
	runtime: RhaiEditorRuntime
	ruleId: string
	ruleScript: string
	wordWrap: boolean
	disabled?: boolean
}>()

interface ModuleDraft {
	id: number
	saved?: ProjectFlagModule
	draft: SaveProjectFlagModuleRequest
	saveError?: string
}

interface ModuleWrite {
	id: number
	oldName?: string
	module: SaveProjectFlagModuleRequest
}

type ModuleWriteResult =
	| { id: number; oldName?: string; saved: ProjectFlagModule }
	| { id: number; error: string }

const id = useId()
const scriptId = `${id}-script`
const untitledModuleName = 'Untitled module'
const tabStrip = useTemplateRef<HTMLElement>('tabStrip')
const deleteModal = useTemplateRef<InstanceType<typeof NewModal>>('deleteModal')
let nextModuleId = 0
const entries = ref<ModuleDraft[]>([])
const openIds = ref<number[]>([])
const selectedId = ref<number>()
const storedTabs = useLocalStorage<{ names: string[]; active: string | null }>(
	`moderation-flag-rule-module-tabs:${props.ruleId}`,
	{ names: [], active: null },
	{ writeDefaults: false },
)
let restoredTabs = false
const selected = computed(() => entries.value.find(({ id }) => id === selectedId.value))
const deleteTarget = ref<{ id: number; savedName?: string; label: string }>()

function tabId(moduleId?: number) {
	return `${id}-tab-${moduleId ?? 'rule'}`
}

function panelId(moduleId?: number) {
	return `${id}-panel-${moduleId ?? 'rule'}`
}

function makeDraft(saved?: ProjectFlagModule): ModuleDraft {
	return {
		id: nextModuleId++,
		saved,
		draft: saved ? { ...saved } : { name: '', script: '' },
	}
}

function moduleLabel(entry: ModuleDraft) {
	return entry.draft.name || untitledModuleName
}

function hasModuleChanges({ draft, saved }: ModuleDraft) {
	return draft.name !== (saved?.name ?? '') || draft.script !== (saved?.script ?? '')
}

const changedEntries = computed(() => entries.value.filter(hasModuleChanges))
const isDirty = computed(() => changedEntries.value.length > 0)
const sidebarModules = computed<ModuleListEntry[]>(() =>
	entries.value.map(({ id, draft }) => ({ id, ...draft })),
)
const draftModules = computed(() =>
	entries.value.map(({ draft }) => draft).filter(({ name }) => name),
)

function getModuleNameError(name: string) {
	if (!name || Array.from(name).length > 1024)
		return 'Enter a module name of at most 1,024 characters.'
	if (/[\\\0]/.test(name) || name.split('/').some((part) => !part || part === '.' || part === '..'))
		return 'Enter a valid slash-separated module name.'
}

function getValidationError(
	{ draft: { name, script }, saved }: ModuleDraft,
	savedNames: Set<string>,
	draftNameCounts: Map<string, number>,
) {
	const nameError = getModuleNameError(name)
	if (nameError) return nameError
	if (Array.from(script).length > 65535 || script.includes('\0'))
		return 'Enter a script of at most 65,535 characters without null characters.'
	if ((draftNameCounts.get(name) ?? 0) > 1 || (name !== saved?.name && savedNames.has(name)))
		return 'A module with this name already exists.'
}

const validationErrors = computed(() => {
	const savedNames = new Set((props.modules ?? []).map(({ name }) => name))
	const draftNameCounts = new Map<string, number>()
	for (const { draft, saved } of entries.value) {
		if (saved) savedNames.add(saved.name)
		draftNameCounts.set(draft.name, (draftNameCounts.get(draft.name) ?? 0) + 1)
	}
	const errors = new Map<number, string>()
	for (const entry of changedEntries.value) {
		const error = getValidationError(entry, savedNames, draftNameCounts)
		if (error) errors.set(entry.id, error)
	}
	return errors
})
const openEntries = computed(() => {
	const byId = new Map(entries.value.map((entry) => [entry.id, entry]))
	return openIds.value.flatMap((id) => {
		const entry = byId.get(id)
		return entry ? [entry] : []
	})
})
const lineNumberDigits = computed(() => {
	const scripts = [props.ruleScript, ...openEntries.value.map(({ draft }) => draft.script)]
	const largestLineCount = scripts.reduce(
		(largest, script) => Math.max(largest, script.split(/\r\n|\r|\n/).length),
		1,
	)
	return String(largestLineCount).length
})
const tabs = computed(() => [
	{ id: undefined, label: 'Rule', status: undefined },
	...openEntries.value.map((entry) => ({
		id: entry.id,
		label: moduleLabel(entry),
		status:
			validationErrors.value.has(entry.id) || entry.saveError
				? 'error'
				: hasModuleChanges(entry)
					? 'dirty'
					: undefined,
	})),
])
const selectedValidationError = computed(() =>
	selected.value ? validationErrors.value.get(selected.value.id) : undefined,
)

const client = injectModrinthClient()
const api = client.labrinth.project_flags_internal
const { addNotification } = injectNotificationManager()
const queryClient = useQueryClient()
const { queryKey } = projectFlagModulesQueryOptions(client)

function updateModuleCache(saved: Map<string, ProjectFlagModule>, replaced: Set<string>) {
	queryClient.setQueryData<ProjectFlagModule[]>(queryKey, (modules) =>
		[
			...(modules ?? []).filter(({ name }) => !replaced.has(name) && !saved.has(name)),
			...saved.values(),
		].sort((a, b) => a.name.localeCompare(b.name)),
	)
}

const { mutateAsync: save, isPending: isSaving } = useMutation({
	mutationFn: async (writes: ModuleWrite[]) => {
		const results: ModuleWriteResult[] = []
		for (const { id, oldName, module } of writes) {
			try {
				const saved = oldName
					? await api.updateModule(oldName, module)
					: await api.createModule(module)
				results.push({ id, oldName, saved })
			} catch (error) {
				results.push({ id, error: error instanceof Error ? error.message : String(error) })
			}
		}
		return results
	},
	retry: false,
	onSuccess: async (results) => {
		await queryClient.cancelQueries({ queryKey })
		const saved = new Map<string, ProjectFlagModule>()
		const replaced = new Set<string>()
		let firstFailedId: number | undefined
		let failedCount = 0
		for (const result of results) {
			const entry = entries.value.find(({ id }) => id === result.id)
			if ('error' in result) {
				if (entry) entry.saveError = result.error
				firstFailedId ??= result.id
				failedCount++
				continue
			}
			if (entry) {
				entry.saved = result.saved
				entry.draft = { ...result.saved }
			}
			if (result.oldName) replaced.add(result.oldName)
			saved.set(result.saved.name, result.saved)
		}
		if (saved.size) {
			updateModuleCache(saved, replaced)
			addNotification({
				type: 'success',
				title: saved.size === 1 ? 'Shared module saved' : `${saved.size} shared modules saved`,
			})
		}
		if (firstFailedId !== undefined) {
			selectModule(firstFailedId)
			addNotification({
				type: 'error',
				title:
					failedCount === 1
						? 'Could not save a shared module'
						: `Could not save ${failedCount} shared modules`,
			})
		}
		void queryClient.invalidateQueries({ queryKey })
	},
})

const { mutateAsync: renameSaved, isPending: isRenaming } = useMutation({
	mutationFn: async ({ oldName, name }: { id: number; oldName: string; name: string }) => {
		const saved = await api.getModule(oldName)
		return api.updateModule(oldName, { name, script: saved.script })
	},
	retry: false,
	onSuccess: async (saved, { id, oldName }) => {
		await queryClient.cancelQueries({ queryKey })
		const entry = entries.value.find((entry) => entry.id === id)
		if (entry) {
			const hadScriptChanges = entry.draft.script !== entry.saved?.script
			entry.saved = saved
			entry.draft.name = saved.name
			if (!hadScriptChanges) entry.draft.script = saved.script
			entry.saveError = undefined
		}
		updateModuleCache(new Map([[saved.name, saved]]), new Set([oldName]))
		void queryClient.invalidateQueries({ queryKey })
	},
})

const {
	mutateAsync: remove,
	isPending: isDeleting,
	error: deleteError,
	reset: resetDelete,
} = useMutation({
	mutationFn: ({ name }: { id: number; name: string }) => api.deleteModule(name),
	retry: false,
	onSuccess: async (_, { id, name }) => {
		await queryClient.cancelQueries({ queryKey })
		removeModule(id)
		queryClient.setQueryData<ProjectFlagModule[]>(queryKey, (modules) =>
			modules?.filter((module) => module.name !== name),
		)
		void queryClient.invalidateQueries({ queryKey })
		addNotification({ type: 'success', title: 'Shared module deleted' })
	},
})
const isBusy = computed(() => isSaving.value || isDeleting.value || isRenaming.value)
const isDisabled = computed(() => props.disabled || isBusy.value)
const validationError = computed(() => validationErrors.value.values().next().value)

function syncModules(modules: ProjectFlagModule[], preserveDrafts: boolean) {
	const remaining = new Map(modules.map((module) => [module.name, module]))
	entries.value = entries.value.filter((entry) => {
		if (!entry.saved) return preserveDrafts
		const saved = remaining.get(entry.saved.name)
		remaining.delete(entry.saved.name)
		if (preserveDrafts && hasModuleChanges(entry)) return true
		if (!saved) return false
		entry.saved = saved
		entry.draft = { ...saved }
		entry.saveError = undefined
		return true
	})
	for (const module of remaining.values()) entries.value.push(makeDraft(module))
	const ids = new Set(entries.value.map(({ id }) => id))
	openIds.value = openIds.value.filter((id) => ids.has(id))
	if (!selected.value) selectedId.value = undefined
}

watch(
	() => props.modules,
	(modules) => {
		if (!modules) return
		syncModules(modules, true)
		if (restoredTabs) return
		const idsByName = new Map(
			entries.value.flatMap(({ id, saved }) => (saved ? [[saved.name, id] as const] : [])),
		)
		openIds.value = [...new Set(storedTabs.value.names)].flatMap((name) => {
			const id = idsByName.get(name)
			return id === undefined ? [] : [id]
		})
		const activeId = idsByName.get(storedTabs.value.active ?? '')
		selectedId.value =
			activeId !== undefined && openIds.value.includes(activeId) ? activeId : undefined
		restoredTabs = true
	},
	{ immediate: true },
)

watch(
	() => ({
		names: openEntries.value.flatMap(({ saved }) => (saved ? [saved.name] : [])),
		active: selected.value?.saved?.name ?? null,
	}),
	(state) => {
		if (restoredTabs) storedTabs.value = state
	},
	{ immediate: true },
)

function resetDrafts() {
	if (isDisabled.value) return
	const saved =
		props.modules ?? entries.value.flatMap((entry) => (entry.saved ? [entry.saved] : []))
	syncModules(saved, false)
}

function selectedButton() {
	return tabStrip.value?.ownerDocument.getElementById(tabId(selectedId.value))
}

function onTabStripWheel(event: WheelEvent) {
	const strip = tabStrip.value
	const { deltaMode, deltaX, deltaY } = event
	if (
		!strip ||
		strip.scrollWidth <= strip.clientWidth ||
		event.ctrlKey ||
		event.metaKey ||
		event.shiftKey ||
		Math.abs(deltaX) >= Math.abs(deltaY)
	) {
		return
	}

	let delta = deltaY
	if (deltaMode === WheelEvent.DOM_DELTA_LINE) {
		const style = strip.ownerDocument.defaultView?.getComputedStyle(strip)
		delta *=
			Number.parseFloat(style?.lineHeight ?? '') || Number.parseFloat(style?.fontSize ?? '') || 1
	} else if (deltaMode === WheelEvent.DOM_DELTA_PAGE) {
		delta *= strip.clientWidth
	}

	const maxScroll = strip.scrollWidth - strip.clientWidth
	const nextScroll = Math.min(maxScroll, Math.max(0, strip.scrollLeft + delta))
	if (nextScroll === strip.scrollLeft) return
	strip.scrollLeft = nextScroll
	event.preventDefault()
}

watch(
	[selectedId, tabStrip],
	() => selectedButton()?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
	{ flush: 'post' },
)

function selectModule(id: number) {
	if (!openIds.value.includes(id)) openIds.value.push(id)
	selectedId.value = id
}

function openModule(id: number) {
	if (isDisabled.value || !entries.value.some((entry) => entry.id === id)) return
	selectModule(id)
	void nextTick(() => selectedButton()?.focus())
}

function addModule() {
	if (isDisabled.value) return
	const entry = makeDraft()
	entries.value.push(entry)
	return entry.id
}

async function renameModule(id: number, name: string) {
	const entry = entries.value.find((entry) => entry.id === id)
	if (!entry || isDisabled.value) return false
	const nameError = getModuleNameError(name)
	const duplicate = entries.value.some(
		(other) => other.id !== id && (other.saved?.name === name || other.draft.name === name),
	)
	if (nameError || duplicate) {
		addNotification({
			type: 'error',
			title: 'Could not rename module',
			text: nameError || 'A module with this name already exists.',
		})
		return false
	}
	if (!entry.saved) {
		entry.draft.name = name
		entry.saveError = undefined
		return true
	}
	try {
		await renameSaved({
			id,
			oldName: entry.saved.name,
			name,
		})
		return true
	} catch (error) {
		addNotification({
			type: 'error',
			title: 'Could not rename module',
			text: error instanceof Error ? error.message : String(error),
		})
		return false
	}
}

function closeTab(id: number) {
	if (isDisabled.value) return
	removeTab(id)
	void nextTick(() => selectedButton()?.focus())
}

function onTabKeydown(event: KeyboardEvent, id: number | undefined) {
	const index = tabs.value.findIndex((tab) => tab.id === id)
	const lastIndex = tabs.value.length - 1
	let target: number
	switch (event.key) {
		case 'ArrowLeft':
			target = index === 0 ? lastIndex : index - 1
			break
		case 'ArrowRight':
			target = index === lastIndex ? 0 : index + 1
			break
		case 'Home':
			target = 0
			break
		case 'End':
			target = lastIndex
			break
		case 'Delete':
			if (id !== undefined) {
				event.preventDefault()
				closeTab(id)
			}
			return
		default:
			return
	}
	event.preventDefault()
	selectedId.value = tabs.value[target].id
	void nextTick(() => selectedButton()?.focus())
}

async function saveModules() {
	if (isDisabled.value || validationErrors.value.size) return false
	if (!isDirty.value) return true
	const results = await save(
		changedEntries.value.map((entry) => {
			entry.saveError = undefined
			return {
				id: entry.id,
				oldName: entry.saved?.name,
				module: { name: entry.draft.name, script: entry.draft.script },
			}
		}),
	)
	return results.every((result) => 'saved' in result)
}

function removeTab(id: number) {
	const index = openIds.value.indexOf(id)
	if (index === -1) return
	openIds.value.splice(index, 1)
	if (selectedId.value === id) {
		selectedId.value = openIds.value[index] ?? openIds.value[index - 1]
	}
}

function removeModule(id: number) {
	removeTab(id)
	entries.value = entries.value.filter((entry) => entry.id !== id)
}

function confirmDelete(id: number) {
	const entry = entries.value.find((entry) => entry.id === id)
	if (!entry || isDisabled.value) return
	resetDelete()
	deleteTarget.value = {
		id: entry.id,
		savedName: entry.saved?.name,
		label: entry.saved?.name ?? moduleLabel(entry),
	}
	deleteModal.value?.show()
}

async function deleteModule() {
	const target = deleteTarget.value
	if (!target || isDisabled.value) return
	if (!target.savedName) {
		removeModule(target.id)
		deleteModal.value?.hide()
		return
	}
	try {
		await remove({ id: target.id, name: target.savedName })
		await nextTick()
		deleteModal.value?.hide()
	} catch {
		// The confirmation dialog displays the mutation error.
	}
}

defineExpose({
	sidebarModules,
	openModule,
	addModule,
	renameModule,
	confirmDelete,
	resetDrafts,
	saveModules,
	isBusy,
	isRenaming,
	isDirty,
	validationError,
})
</script>
