<template>
	<article
		class="card-surface flex min-w-0 flex-col gap-2 rounded-xl border-surface-3 bg-surface-2 p-2.5 text-sm shadow-none"
	>
		<button
			type="button"
			class="sticky top-0 z-10 -mx-2.5 -mb-2 -mt-2.5 flex min-w-0 items-center gap-2 rounded-t-xl border-0 bg-surface-2 px-2.5 pb-2 pt-2.5 text-left"
			:aria-expanded="expanded"
			:aria-controls="contentId"
			@click="expanded = !expanded"
		>
			<h3 class="m-0 flex min-w-0 flex-1 items-center gap-1.5 text-sm font-medium text-contrast">
				<TagCategoryFlagIcon class="size-4 shrink-0 text-purple" aria-hidden="true" />
				<span class="min-w-0 break-words">{{ flag.name || flag.key }}</span>
				<ChevronDownIcon
					class="size-4 shrink-0 transition-transform duration-150 ease-in-out motion-reduce:transition-none"
					:class="{ 'rotate-180': expanded }"
					aria-hidden="true"
				/>
			</h3>
			<span
				v-if="!flag.active"
				v-tooltip="'Resolved but flag retained'"
				class="shrink-0 text-xs text-secondary"
				>Resolved</span
			>
		</button>

		<Transition name="flag-content" @before-leave="(element) => element.setAttribute('inert', '')">
			<div v-if="expanded" :id="contentId" class="flag-content">
				<div class="flex min-h-0 min-w-0 flex-col gap-2">
					<p v-if="flag.reason" class="m-0 whitespace-pre-wrap break-words text-primary">
						{{ flag.reason }}
					</p>
					<p v-if="!flag.active" class="m-0 text-secondary">
						This retained violation still blocks automatic approval.
					</p>

					<div
						class="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-1.5 pt-1 text-xs"
					>
						<section v-if="hasEvidence" class="contents [row-gap:inherit]" aria-label="Evidence">
							<EvidenceValue :value="flag.evidence ?? null" name="evidence" subgrid />
						</section>
						<dl class="contents">
							<template v-if="outcome">
								<dt class="text-secondary">Outcome</dt>
								<dd class="m-0">
									<span
										class="inline-flex items-center gap-1 font-medium"
										:style="{ color: outcome.style.color }"
									>
										<component
											:is="outcome.style.icon"
											class="size-3.5 shrink-0"
											aria-hidden="true"
										/>
										{{ outcome.label }}
									</span>
								</dd>
							</template>
							<dt class="text-secondary">Flag key</dt>
							<dd class="m-0 min-w-0">
								<CopyCode
									:text="flag.key"
									class="max-w-full text-left [&>span]:min-w-0 [&>span]:[overflow-wrap:anywhere] [&>svg]:shrink-0"
								/>
							</dd>
						</dl>
					</div>

					<section
						v-if="appliedIssues.length"
						class="flex min-w-0 flex-col gap-1.5 text-xs"
						:aria-labelledby="`${contentId}-issues`"
					>
						<h4 :id="`${contentId}-issues`" class="m-0 text-xs font-normal text-secondary">
							Applied issues ({{ appliedIssues.length }})
						</h4>
						<ul class="m-0 flex min-w-0 flex-col gap-1.5 p-0">
							<li
								v-for="(issue, index) in appliedIssues"
								:key="index"
								class="flex min-w-0 list-none flex-col gap-1 rounded-lg bg-surface-3 px-2 py-1.5"
							>
								<span class="font-medium text-contrast [overflow-wrap:anywhere]">
									{{ issue.name }}
								</span>
								<span v-if="issue.id" class="font-mono text-secondary [overflow-wrap:anywhere]">
									{{ issue.id }}
								</span>
								<div v-if="issue.toggleIds.length" class="flex flex-wrap gap-1">
									<span
										v-for="toggle in issue.toggleIds"
										:key="toggle"
										class="rounded-full bg-surface-4 px-2 py-0.5 font-mono [overflow-wrap:anywhere]"
									>
										{{ toggle }}
									</span>
								</div>
							</li>
						</ul>
					</section>

					<details class="text-xs">
						<summary class="w-fit cursor-pointer text-secondary">Flag JSON</summary>
						<div ref="jsonBlock" class="relative mt-1.5">
							<pre
								class="m-0 whitespace-pre-wrap break-words !rounded-lg !border-0 !bg-surface-3 !p-2 !pr-10 font-mono !text-primary"
								>{{ flagJson }}</pre
							>
							<IconButton
								v-tooltip="copied ? 'Copied!' : 'Copy flag JSON'"
								type="quiet"
								size="sm"
								class="!absolute right-1 top-1"
								:label="copied ? 'Copied!' : 'Copy flag JSON'"
								@click="copyFlagJson"
							>
								<CheckIcon v-if="copied" class="!size-4 !min-h-4 !min-w-4" aria-hidden="true" />
								<ClipboardCopyIcon v-else class="!size-4 !min-h-4 !min-w-4" aria-hidden="true" />
							</IconButton>
						</div>
					</details>
				</div>
			</div>
		</Transition>

		<div v-if="locations?.length" class="flex flex-wrap gap-1">
			<Button
				v-for="location in locations"
				:key="location.key"
				size="xs"
				type="quiet"
				class="!h-auto !min-h-0 !rounded-full !bg-surface-3 !px-2.5 !py-1 !text-xs !font-medium hover:!bg-surface-4"
				@click="emit('reveal', location.key)"
			>
				<PanelTopIcon class="!size-3.5 shrink-0" aria-hidden="true" />
				{{ location.title || location.key }}
			</Button>
		</div>
	</article>
</template>

<script setup lang="ts">
import type { PersistedProjectFlag } from '@modrinth/api-client'
import {
	CheckIcon,
	ChevronDownIcon,
	ClipboardCopyIcon,
	PanelTopIcon,
	TagCategoryFlagIcon,
} from '@modrinth/assets'
import { Button, CopyCode, IconButton, injectNotificationManager } from '@modrinth/ui'
import { computed, ref, useId } from 'vue'

import {
	outcomeStyles,
	tuningOutcomeLabels,
} from '~/components/ui/moderation/project-flag/outcomes'

import EvidenceValue from './evidence-value.vue'

const props = defineProps<{
	flag: PersistedProjectFlag
	/** The review panels the flag points at, each with a button that reveals it. */
	locations?: { key: string; title?: string }[]
}>()
const emit = defineEmits<{ reveal: [key: string] }>()
const { addNotification } = injectNotificationManager()

const outcome = computed(() => {
	const style = outcomeStyles[props.flag.flag_outcome]
	return style ? { style, label: tuningOutcomeLabels[props.flag.flag_outcome] } : undefined
})

const contentId = useId()
const expanded = ref(false)

const flagJson = computed(() => JSON.stringify(props.flag, null, 2))
const jsonBlock = ref<HTMLElement>()
const copied = ref(false)

async function copyFlagJson() {
	const clipboard = jsonBlock.value?.ownerDocument.defaultView?.navigator.clipboard
	try {
		if (!clipboard) throw new Error('Clipboard access is unavailable in this window.')
		await clipboard.writeText(flagJson.value)
	} catch (error) {
		addNotification({
			type: 'error',
			title: 'Could not copy flag JSON',
			text: error instanceof Error ? error.message : String(error),
		})
		return
	}
	copied.value = true
	setTimeout(() => {
		copied.value = false
	}, 2000)
}

const hasEvidence = computed(() => {
	const evidence = props.flag.evidence
	if (evidence === undefined || evidence === null) return false
	if (typeof evidence === 'object') return Object.keys(evidence).length > 0
	return true
})
const appliedIssues = computed(() =>
	(props.flag.apply_issues ?? []).map(({ why }) => ({
		name: why.title || why.issue_id || 'Custom issue',
		id: why.issue_id,
		toggleIds: why.selection?.toggle_ids ?? [],
	})),
)
</script>

<style scoped>
.flag-content {
	display: grid;
	grid-template-rows: 1fr;
}

.flag-content-enter-active,
.flag-content-leave-active {
	transition: grid-template-rows 0.2s ease-in-out;
}

.flag-content-enter-active > div,
.flag-content-leave-active > div {
	overflow: hidden;
}

.flag-content-enter-from,
.flag-content-leave-to {
	grid-template-rows: 0fr;
}

@media (prefers-reduced-motion: reduce) {
	.flag-content-enter-active,
	.flag-content-leave-active {
		transition: none;
	}
}
</style>
