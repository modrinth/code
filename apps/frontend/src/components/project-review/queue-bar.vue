<template>
	<footer class="shrink-0 border-0 border-t border-divider text-sm">
		<div v-if="navigationError" role="alert" class="px-3 py-2 text-red">
			Could not change projects. Please try again
		</div>
		<nav
			class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 px-2 pr-2.5 text-secondary"
			aria-label="Review queue navigation"
			:aria-busy="busy"
		>
			<div class="flex items-center gap-3 font-medium" aria-live="polite">
				<div class="flex">
					<button
						v-tooltip="{
							text: 'Settings',
							delay: 500,
						}"
						type="button"
						class="queue-action"
						aria-label="Settings"
						@click="settingsModal?.show($event)"
					>
						<SettingsIcon aria-hidden="true" />
					</button>
					<FloatingMenu
						placement="top-start"
						:flip="false"
						@open="panelMenuOpen = true"
						@close="panelMenuOpen = false"
					>
						<button
							v-tooltip="{
								text: 'Panel layout',
								delay: 500,
							}"
							type="button"
							class="queue-action"
							aria-label="Panel layout"
							:aria-expanded="panelMenuOpen"
						>
							<LayoutPanelLeftIcon aria-hidden="true" />
						</button>
						<template #popper="{ hide }">
							<div class="flex flex-col gap-1">
								<Button
									type="quiet"
									class="justify-start"
									:disabled="isLoading || poppingOut.length > 0"
									@click="runPanelAction(resetPanelLayout, hide)"
								>
									<RotateCounterClockwiseIcon aria-hidden="true" />
									Reset panel layout
								</Button>
								<Button
									v-if="hasPopouts"
									type="quiet"
									class="justify-start"
									@click="runPanelAction(closeExternalPanels, hide)"
								>
									<MonitorXIcon aria-hidden="true" />
									Close popout windows
								</Button>
							</div>
						</template>
					</FloatingMenu>
					<button
						v-tooltip="{
							text: 'Toggle tech review mode',
							delay: 500,
						}"
						type="button"
						class="queue-action"
						aria-label="Toggle tech review mode"
						:aria-pressed="techReviewMode"
						@click="techReviewMode = !techReviewMode"
					>
						<span class="-m-1 flex rounded-full p-1" :class="{ 'bg-surface-4': techReviewMode }">
							<ShieldCheckIcon aria-hidden="true" />
						</span>
					</button>
					<button
						v-if="maliciousFiles.length"
						v-tooltip="{ text: 'Open malicious files summary', delay: 500 }"
						type="button"
						class="queue-action"
						aria-label="Open malicious files summary"
						@click="showMaliciousSummary()"
					>
						<FileExclamationPointIcon aria-hidden="true" />
					</button>
				</div>

				<div class="flex items-center gap-2">
					<template v-for="(column, index) in queueColumns" :key="column.label">
						<span v-if="index" class="h-5 w-px bg-divider" aria-hidden="true" />
						<FloatingMenu
							trigger="hover"
							placement="top-start"
							:flip="false"
							theme="tooltip"
							:distance="4"
							panel-class="!p-0"
						>
							<span tabindex="0" class="cursor-default pb-1 pt-1.5 text-xs">
								{{ column.label }}
								<span class="ml-1 tabular-nums text-primary">{{ column.count }}</span>
							</span>
							<template #popper>
								<div class="flex max-w-80 flex-col gap-2 p-2.5 pt-3.5">
									<span class="font-semibold">{{ column.heading }}</span>
									<QueueProjectList
										v-model:search="queueSearches[column.label]"
										:project-ids="column.projects"
										:empty-message="column.empty"
									/>
								</div>
							</template>
						</FloatingMenu>
					</template>
				</div>
			</div>
			<div class="flex items-center gap-1">
				<template v-if="settings.get(moderationSettings.General.ShowProjectReviewTimer)">
					<span class="text-xs font-medium">
						<span> Reviewing for </span>
						<span
							class="tabular-nums"
							:class="
								getClassForWarning(
									secondsSinceLastUpdate,
									settings.get(moderationSettings.General.ProjectReviewTimerWarning),
								)
							"
						>
							{{ secondsSinceLastUpdate < 0 ? '-' : ''
							}}{{ (Math.abs(secondsSinceLastUpdate) / 60).toFixed(0).padStart(2, '0') }}:{{
								(Math.abs(secondsSinceLastUpdate) % 60).toFixed(0).padStart(2, '0')
							}}
						</span>
					</span>
					<span class="mx-1.5 h-5 w-px bg-divider" aria-hidden="true" />
				</template>
				<Tooltip :delay="750">
					<template #popper>
						<div class="flex items-center gap-2">
							<KbdChip keybind="review-exit" tooltip-content />
						</div>
					</template>
					<button type="button" class="queue-action" :disabled="busy" @click="exit">Exit</button>
				</Tooltip>
				<span class="mx-1.5 h-5 w-px bg-divider" aria-hidden="true" />
				<Tooltip :delay="750">
					<template #popper>
						<div class="flex items-center gap-2">
							<KbdChip keybind="review-back" tooltip-content />
						</div>
					</template>
					<button
						type="button"
						class="queue-action"
						:disabled="disabled || !canGoBack"
						@click="back"
					>
						<LeftArrowIcon class="mb-px" />
						Back
					</button>
				</Tooltip>
				<Tooltip :delay="750">
					<template #popper>
						<div class="flex items-center gap-2">
							<KbdChip keybind="skip-project" tooltip-content />
						</div>
					</template>
					<button
						type="button"
						class="queue-action"
						:disabled="disabled || (!inQueue && !completed)"
						@click="next"
					>
						{{ completed ? (remaining.length ? 'Next' : 'Finish') : 'Skip' }}
						<RightArrowIcon class="mb-px" />
					</button>
				</Tooltip>
			</div>
		</nav>
	</footer>
	<TabbedModal ref="settingsModal" header="Settings" :tabs="settingsTabs" width="60rem">
		<template v-if="!isLocal" #footer>
			<p class="m-0 shrink-0 break-words text-xs text-secondary">
				Based on
				<a
					v-if="config.public.owner && config.public.branch"
					class="hover:underline"
					target="_blank"
					rel="noopener"
					:href="`https://github.com/${config.public.owner}/code/tree/${config.public.branch}`"
				>
					{{ config.public.owner }}/{{ config.public.branch }}
				</a>
				@
				<span v-if="config.public.hash === 'unknown'">unknown</span>
				<AutoLink
					v-else
					class="text-link hover:underline"
					target="_blank"
					:to="`https://github.com/${config.public.owner}/code/commit/${config.public.hash}`"
				>
					{{ config.public.hash }}
				</AutoLink>
			</p>
		</template>
		<template #content="{ tab }">
			<component :is="tab.content" v-if="tab?.content" embedded />
		</template>
	</TabbedModal>
</template>

<script setup lang="ts">
import {
	FileExclamationPointIcon,
	KeyboardIcon,
	LayoutPanelLeftIcon,
	LeftArrowIcon,
	MonitorXIcon,
	PaletteIcon,
	RightArrowIcon,
	RotateCounterClockwiseIcon,
	SettingsIcon,
	ShieldCheckIcon,
} from '@modrinth/assets'
import { moderationSettings } from '@modrinth/moderation'
import {
	AutoLink,
	Button,
	FloatingMenu,
	TabbedModal,
	type TabbedModalTab,
	Tooltip,
} from '@modrinth/ui'
import { useIntervalFn, useNow } from '@vueuse/core'
import { computed, ref } from 'vue'

import ModerationAppearance from '~/components/ui/moderation/settings/ModerationAppearance.vue'
import ModerationKeybinds from '~/components/ui/moderation/settings/ModerationKeybinds.vue'
import ModerationSettings from '~/components/ui/moderation/settings/ModerationSettings.vue'
import ModerationTechReview from '~/components/ui/moderation/settings/ModerationTechReview.vue'
import { useModerationSettings } from '~/composables/moderation'
import { injectProjectReviewPageContext } from '~/providers/project-review'
import { injectReviewSubmission } from '~/providers/project-review/review-submission'

import KbdChip from './kdb-chip.vue'
import { injectProjectReviewContext } from './layout/context'
import QueueProjectList from './queue-project-list.vue'
import { useReviewShortcut } from './shortcuts'

const config = useRuntimeConfig()
const { hostname } = useRequestURL()
const isLocal =
	import.meta.dev ||
	hostname === 'localhost' ||
	hostname.endsWith('.localhost') ||
	hostname.startsWith('127.') ||
	hostname === '[::1]'

const panelMenuOpen = ref(false)
const settings = useModerationSettings()
const techReviewMode = computed({
	get: () => settings.value.get(moderationSettings.General.TechReviewMode),
	set: (enabled: boolean) => settings.value.set(moderationSettings.General.TechReviewMode, enabled),
})
const settingsModal = ref<InstanceType<typeof TabbedModal> | null>(null)
const settingsTabs: TabbedModalTab[] = [
	{
		name: {
			id: 'moderation.project-review.generalSettings',
			defaultMessage: 'General',
		},
		icon: SettingsIcon,
		content: ModerationSettings,
	},
	{
		name: {
			id: 'moderation.project-review.techReviewSettings',
			defaultMessage: 'Tech review',
		},
		icon: LayoutPanelLeftIcon,
		content: ModerationTechReview,
	},
	{
		name: {
			id: 'moderation.project-review.appearanceSettings',
			defaultMessage: 'Appearance',
		},
		icon: PaletteIcon,
		content: ModerationAppearance,
	},
	{
		name: {
			id: 'moderation.project-review.keybindsSettings',
			defaultMessage: 'Keybinds',
		},
		icon: KeyboardIcon,
		content: ModerationKeybinds,
	},
]

const { maliciousFiles, showMaliciousSummary } = injectReviewSubmission()

const { queue, isLoading, navigation } = injectProjectReviewPageContext()
const { hasPopouts, closeExternalPanels, resetPanelLayout, poppingOut } =
	injectProjectReviewContext()
const {
	busy,
	error: navigationError,
	canGoBack,
	inQueue,
	completed,
	remaining,
	back,
	next,
	exit,
} = navigation

const disabled = computed(() => busy.value || isLoading.value || !queue.hydrated)
const queueSearches = ref<Record<string, string>>({
	Complete: '',
	Skipped: '',
	Remaining: '',
})
const queueColumns = computed(() => {
	const current = queue.currentQueue
	const skippedIds = new Set(current.skipped)
	return [
		{
			label: 'Complete',
			heading: 'Completed projects',
			empty: 'No completed projects yet',
			count: current.completed.length,
			projects: [...current.completed].reverse(),
		},
		{
			label: 'Skipped',
			heading: 'Skipped projects',
			empty: 'No skipped projects',
			count: current.skipped.length,
			projects: current.projectOrder.filter((id) => skippedIds.has(id)),
		},
		{
			label: 'Remaining',
			heading: 'Next 5 projects',
			empty: 'No projects in the queue',
			count: current.items.length,
			projects: remaining.value.slice(0, 5),
		},
	]
})
const now = useNow({ scheduler: (cb) => useIntervalFn(cb, 1000) })
const secondsSinceLastUpdate = computed(() =>
	Math.ceil((now.value.getTime() - queue.currentQueue.lastUpdated.getTime()) / 1000),
)

function getClassForWarning(seconds: number, cutoff: number) {
	if (cutoff <= 0) return 'text-primary'
	if (seconds > cutoff) return 'text-red'
	if (seconds > cutoff / 2) return 'text-orange'
	return 'text-primary'
}

function runPanelAction(action: () => void, hide: () => void) {
	action()
	hide()
}

useReviewShortcut(
	'back',
	() => {
		void back()
	},
	() => !disabled.value && canGoBack.value,
)
useReviewShortcut(
	'next',
	() => {
		void next()
	},
	() => !disabled.value && (inQueue.value || completed.value),
)
useReviewShortcut(
	'exit',
	() => {
		void exit()
	},
	() => !busy.value,
)
</script>

<style scoped>
.queue-action {
	display: inline-flex;
	align-items: center;
	gap: 0.25rem;
	padding: 0.625rem 0.375rem;
	background: transparent;
	color: inherit;
	font: inherit;
	font-size: inherit;
	font-weight: 600;
}
.queue-action:hover:not(:disabled) {
	color: var(--color-contrast);
}
.queue-action:disabled {
	cursor: default;
	opacity: 0.4;
}
.queue-action :deep(svg) {
	width: 1rem;
	height: 1rem;
}
</style>
