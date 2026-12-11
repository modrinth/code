<template>
	<div
		class="flex flex-1 flex-col gap-2"
		:class="[
			minLogHeight && !isFullscreen ? 'min-h-min' : 'min-h-0',
			isFullscreen ? `fixed inset-0 z-[15] bg-surface-1 p-6 py-8 ${isApp ? 'pt-12' : ''}` : '',
		]"
	>
		<div
			v-if="isApp && isFullscreen"
			data-tauri-drag-region
			class="absolute inset-x-0 top-0 h-12"
		/>
		<CollapsibleAdmonition
			v-if="ctx.crashAnalysis?.value && !isFullscreen"
			class="mb-2 shrink-0"
			type="critical"
			:header="crashHeader"
			:items="crashItems"
			dismissible
			@dismiss="ctx.onDismissCrash?.()"
		/>

		<div class="flex shrink-0 flex-col gap-2">
			<div class="flex items-center gap-2">
				<Input
					v-model="searchQuery"
					:icon="SearchIcon"
					placeholder="Search logs"
					wrapper-class="flex-1"
					size="medium"
					clearable
				/>
				<div v-if="ctx.logSources?.value && ctx.activeLogSourceIndex" class="w-[220px]">
					<Combobox
						:model-value="ctx.activeLogSourceIndex.value"
						:options="logSourceOptions"
						trigger-size="lg"
						@update:model-value="(v) => (ctx.activeLogSourceIndex!.value = v)"
					/>
				</div>
			</div>

			<div class="flex items-center justify-between">
				<ConsoleFilterPills
					v-model="activeFilters"
					:present-levels="presentLevels"
					@toggle="handleFilterToggle"
				/>
				<ConsoleActionButtons
					:show-clear="isLiveSource"
					:has-logs="hasLogs"
					:share-disabled="resolvedShareDisabled"
					:sharing="isSharing"
					:fullscreen="isFullscreen"
					:clear-disabled="resolvedClearDisabled"
					:clear-disabled-tooltip="resolvedClearDisabledTooltip"
					:show-delete="showDelete"
					:delete-disabled="resolvedDeleteDisabled"
					:delete-disabled-tooltip="ctx.deleteDisabledTooltip"
					@clear="handleClear"
					@share="handleShare"
					@toggle-fullscreen="toggleFullscreen"
					@delete="handleDelete"
				/>
			</div>
		</div>

		<BaseTerminal
			ref="terminalRef"
			class="flex-1"
			:min-log-height="isFullscreen ? undefined : minLogHeight"
			:show-input="resolvedShowInput"
			:disable-input="resolvedInputDisabled"
			:disable-input-tooltip="resolvedInputDisabledTooltip"
			:disabled-input-placeholder="resolvedInputDisabledPlaceholder"
			:fullscreen="isFullscreen"
			:empty-state-type="ctx.emptyStateType"
			:loading="resolvedLoading"
			@command="handleCommand"
			@ready="handleTerminalReady"
		/>
	</div>
	<ShareModal ref="shareModal" header="Share Logs" link :social-buttons="false" />
	<NewModal ref="deleteModal" header="Delete log file" :fade="'danger'" max-width="500px">
		<div class="flex flex-col gap-6">
			<Admonition class="shadow-none" type="critical" header="This is irreversible">
				Deleting this log file cannot be undone. Are you sure you want to continue?
			</Admonition>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="deleteModal?.hide()">
					<XIcon />
					Cancel
				</Button>
				<Button type="colored" color="red" :disabled="isDeleting" @click="confirmDelete">
					<TrashIcon />
					Delete
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { SearchIcon, TrashIcon, XIcon } from '@modrinth/assets'
import type { Terminal } from '@xterm/xterm'
import { computed, isRef, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import Admonition from '#ui/components/base/Admonition.vue'
import BaseTerminal from '#ui/components/base/BaseTerminal.vue'
import { Button } from '#ui/components/base/buttons'
import type { CollapsibleAdmonitionItem } from '#ui/components/base/CollapsibleAdmonition.vue'
import CollapsibleAdmonition from '#ui/components/base/CollapsibleAdmonition.vue'
import Combobox from '#ui/components/base/Combobox.vue'
import Input from '#ui/components/base/inputs/Input.vue'
import NewModal from '#ui/components/modal/NewModal.vue'
import ShareModal from '#ui/components/modal/ShareModal.vue'
import { useModalStack } from '#ui/composables/modal-stack'
import { injectModrinthClient } from '#ui/providers'
import { injectModalBehavior } from '#ui/providers/modal-behavior'
import { injectPageContext } from '#ui/providers/page-context'
import { injectNotificationManager } from '#ui/providers/web-notifications.ts'

import ConsoleActionButtons from './components/ConsoleActionButtons.vue'
import ConsoleFilterPills from './components/ConsoleFilterPills.vue'
import {
	clearSearchHighlights,
	colorize,
	getHighlightVersion,
	highlightAppendedRange,
	rewriteTerminal,
	useConsoleFilters,
} from './composables'
import type { ConditionalLevel } from './composables/console-filtering'
import { injectConsoleManager } from './providers'
import type { LogLevel, LogLine } from './types'

defineProps<{
	minLogHeight?: string
}>()

const ctx = injectConsoleManager()
const client = injectModrinthClient()
const modalBehavior = injectModalBehavior()
const pageContext = injectPageContext(null)
const { addNotification } = injectNotificationManager()
const { hasModal } = useModalStack()

const crashHeader = computed(() => {
	const problems = ctx.crashAnalysis?.value?.analysis.problems ?? []
	const count = problems.length
	return `${count} problem${count !== 1 ? 's' : ''} detected`
})

const crashItems = computed<CollapsibleAdmonitionItem[]>(() => {
	const problems = ctx.crashAnalysis?.value?.analysis.problems ?? []
	return problems.map((p) => ({
		title: p.message,
		descriptions: p.solutions.map((s) => s.message),
	}))
})

const terminalRef = ref<InstanceType<typeof BaseTerminal> | null>(null)
const shareModal = ref<InstanceType<typeof ShareModal> | null>(null)
const deleteModal = ref<InstanceType<typeof NewModal> | null>(null)
const isDeleting = ref(false)
const searchQuery = ref('')
const isFullscreen = ref(false)
const fullscreenBodyClass = 'modrinth-console-fullscreen-active'
const fullscreenIntercomPadding = 20
const fullscreenIntercomPaddingRequestId = Symbol('console-fullscreen')
const isApp =
	typeof window !== 'undefined' && !!(window as Record<string, unknown>).__TAURI_INTERNALS__
const isSharing = ref(false)
const { activeFilters, toggleFilter, buildFilterPredicate } = useConsoleFilters()
const hasLogs = computed(() => ctx.logLines.value.length > 0)
const presentLevels = computed(() => {
	const levels = new Set<ConditionalLevel>()
	for (const line of ctx.logLines.value) {
		if (line.level === 'debug') levels.add('debug')
		if (line.level === 'trace') levels.add('trace')
		if (levels.size === 2) break
	}
	return levels
})
const isLiveSource = computed(() => {
	const sources = ctx.logSources?.value
	const index = ctx.activeLogSourceIndex?.value
	if (!sources || index === undefined) return true
	return sources[index]?.live ?? true
})
const logSourceOptions = computed(() =>
	(ctx.logSources?.value ?? []).map((s, i) => ({ value: i, label: s.name })),
)

function buildCombinedPredicate(): ((line: LogLine) => boolean) | null {
	const levelPred = buildFilterPredicate()
	const query = searchQuery.value.trim().toLowerCase()
	if (!levelPred && !query) return null
	return (line: LogLine) => {
		if (levelPred && !levelPred(line)) return false
		if (query && !line.text.toLowerCase().includes(query)) return false
		return true
	}
}

onMounted(() => {
	window.addEventListener('keydown', handleWindowKeyDown, true)
})

onBeforeUnmount(() => {
	window.removeEventListener('keydown', handleWindowKeyDown, true)
	if (isFullscreen.value) {
		document.body.style.overflow = ''
		document.body.classList.remove(fullscreenBodyClass)
		pageContext?.intercomBubble?.requestHorizontalPadding?.(
			fullscreenIntercomPaddingRequestId,
			null,
		)
		modalBehavior?.onHide?.()
	}
})

let lastWrittenIndex = 0
let searchDebounce: ReturnType<typeof setTimeout> | null = null

const resolvedShowInput = computed(() => {
	const v = ctx.showCommandInput
	if (v === undefined) return false
	if (typeof v === 'boolean') return v
	return isRef(v) ? v.value : v
})

const resolvedDisableInput = computed(() => {
	const v = ctx.disableCommandInput
	if (!v) return false
	return isRef(v) ? v.value : v
})

function unwrapMaybeRef<T>(value: T | { value: T } | undefined): T | undefined {
	if (value === undefined) return undefined
	return isRef(value) ? value.value : value
}

// needs historical log start/end flags on ws to be properly useful
const resolvedLoading = computed(() => {
	const v = ctx.loading
	if (!v) return false
	return v.value
})

const resolvedInputDisabled = computed(() => resolvedDisableInput.value || resolvedLoading.value)

const resolvedInputDisabledTooltip = computed(() =>
	resolvedDisableInput.value ? unwrapMaybeRef(ctx.disableCommandInputTooltip) : undefined,
)

const resolvedInputDisabledPlaceholder = computed(() =>
	resolvedInputDisabledTooltip.value ? 'Command input disabled' : 'Server is not running',
)

const resolvedShareDisabled = computed(() => {
	const v = ctx.shareDisabled
	if (!v) return false
	return isRef(v) ? v.value : v
})

const showDelete = computed(() => !isLiveSource.value && ctx.onDelete != null)

const resolvedDeleteDisabled = computed(() => {
	const v = ctx.deleteDisabled
	if (!v) return false
	return isRef(v) ? v.value : v
})

const resolvedClearDisabled = computed(() => {
	const v = ctx.clearDisabled
	if (!v) return false
	return isRef(v) ? v.value : v
})

const resolvedClearDisabledTooltip = computed(() =>
	resolvedClearDisabled.value ? unwrapMaybeRef(ctx.clearDisabledTooltip) : undefined,
)

function handleTerminalReady(_terminal: Terminal) {
	rewriteFiltered()
}

function handleFilterToggle(value: LogLevel | 'all') {
	toggleFilter(value)
	rewriteFiltered()
}

function activeSearchQuery(): string {
	return searchQuery.value.trim().toLowerCase()
}

function rewriteFiltered() {
	const term = terminalRef.value?.terminal
	if (!term) return
	const lines = ctx.logLines.value
	if (resolvedLoading.value && lines.length === 0 && isLiveSource.value) {
		terminalRef.value?.clearEmptyState()
		lastWrittenIndex = 0
		return
	}
	if (lines.length === 0 && isLiveSource.value) {
		writeEmptyState()
		return
	}
	terminalRef.value?.clearEmptyState()
	const predicate = buildCombinedPredicate()
	rewriteTerminal(term, lines, predicate, activeSearchQuery())
	lastWrittenIndex = lines.length
}

function handleWindowKeyDown(event: KeyboardEvent) {
	if (event.key !== 'Escape' || !isFullscreen.value || hasModal.value) return
	event.preventDefault()
	toggleFullscreen()
}

function toggleFullscreen() {
	isFullscreen.value = !isFullscreen.value
	if (isFullscreen.value) {
		document.body.style.overflow = 'hidden'
		document.body.classList.add(fullscreenBodyClass)
		pageContext?.intercomBubble?.requestHorizontalPadding?.(
			fullscreenIntercomPaddingRequestId,
			fullscreenIntercomPadding,
		)
		modalBehavior?.onShow?.()
	} else {
		document.body.style.overflow = ''
		document.body.classList.remove(fullscreenBodyClass)
		pageContext?.intercomBubble?.requestHorizontalPadding?.(
			fullscreenIntercomPaddingRequestId,
			null,
		)
		modalBehavior?.onHide?.()
	}
	nextTick(() => {
		terminalRef.value?.fit()
	})
}

function writeEmptyState() {
	terminalRef.value?.writeEmptyState()
	lastWrittenIndex = 0
}

watch(ctx.logLines, (lines, oldLines) => {
	const term = terminalRef.value?.terminal
	if (!term) return

	if (lines.length === 0 && isLiveSource.value) {
		if (resolvedLoading.value) {
			terminalRef.value?.clearEmptyState()
			lastWrittenIndex = 0
			return
		}

		writeEmptyState()
		return
	}

	if (
		terminalRef.value?.showingEmptyState ||
		lines !== oldLines ||
		lines.length < lastWrittenIndex
	) {
		terminalRef.value?.clearEmptyState()
		rewriteFiltered()
		return
	}

	const predicate = buildCombinedPredicate()
	const newLines: string[] = []
	for (let i = lastWrittenIndex; i < lines.length; i++) {
		if (!predicate || predicate(lines[i])) {
			newLines.push(colorize(lines[i]))
		}
	}
	if (newLines.length > 0) {
		const buffer = term.buffer.active
		const onFreshLine = buffer.cursorX === 0
		const data = onFreshLine ? newLines.join('\r\n') : '\r\n' + newLines.join('\r\n')
		const fromRow = buffer.baseY + buffer.cursorY
		const version = getHighlightVersion(term)
		term.write(data, () => {
			highlightAppendedRange(term, fromRow, version)
		})
	}
	lastWrittenIndex = lines.length
})

watch(searchQuery, () => {
	if (searchDebounce) clearTimeout(searchDebounce)
	searchDebounce = setTimeout(() => {
		rewriteFiltered()
	}, 200)
})

watch(resolvedLoading, (loading) => {
	if (!loading) {
		rewriteFiltered()
	}
})

function handleCommand(cmd: string) {
	if (resolvedInputDisabled.value) return
	ctx.sendCommand?.(cmd)
}

function handleClear() {
	if (resolvedClearDisabled.value) return
	const term = terminalRef.value?.terminal
	if (term) clearSearchHighlights(term)
	terminalRef.value?.reset()
	lastWrittenIndex = 0
	ctx.onClear?.()
}

function handleDelete() {
	deleteModal.value?.show()
}

async function confirmDelete() {
	if (!ctx.onDelete) return
	isDeleting.value = true
	try {
		await ctx.onDelete()
		deleteModal.value?.hide()
	} catch (err) {
		console.error('Failed to delete log file:', err)
		addNotification({
			type: 'error',
			title: 'Failed to delete log file',
			text: typeof err === 'string' ? err : 'Unknown error.',
		})
	} finally {
		isDeleting.value = false
	}
}

async function handleShare() {
	const predicate = buildCombinedPredicate()
	const lines = predicate ? ctx.logLines.value.filter(predicate) : ctx.logLines.value
	const content = lines.map((l) => l.text).join('\n')

	isSharing.value = true
	try {
		const data = await client.mclogs.logs_v1.create(content)
		if (data.url) {
			shareModal.value?.show(data.url)
		}
	} catch (err) {
		console.error('Failed to share logs:', err)
		addNotification({
			type: 'error',
			title: 'Failed to share logs',
			text: typeof err === 'string' ? err : 'Unknown error.',
		})
	} finally {
		isSharing.value = false
	}
}
</script>

<style>
.modrinth-console-fullscreen-active .intercom-lightweight-app,
.modrinth-console-fullscreen-active .intercom-lightweight-app-launcher,
.modrinth-console-fullscreen-active .intercom-lightweight-app-messenger,
.modrinth-console-fullscreen-active .intercom-launcher-frame,
.modrinth-console-fullscreen-active .intercom-messenger-frame,
.modrinth-console-fullscreen-active #intercom-container,
.modrinth-console-fullscreen-active #intercom-frame,
.modrinth-console-fullscreen-active iframe[name='intercom-launcher-frame'],
.modrinth-console-fullscreen-active iframe[name='intercom-messenger-frame'] {
	z-index: 14 !important;
}

.modrinth-console-fullscreen-active .loading-indicator-container,
.modrinth-console-fullscreen-active .app-contents::before {
	z-index: 14 !important;
}

.modrinth-console-fullscreen-active .app-grid-navbar,
.modrinth-console-fullscreen-active .app-title-bar {
	z-index: 0 !important;
}
</style>
