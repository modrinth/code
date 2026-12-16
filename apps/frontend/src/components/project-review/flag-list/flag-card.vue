<template>
	<article
		class="card-surface flex min-w-0 flex-col gap-2 rounded-xl border-surface-3 bg-surface-2 p-2.5 text-sm shadow-none"
	>
		<div class="flex items-center gap-2">
			<h3 class="m-0 flex min-w-0 flex-1 items-center gap-1.5 text-sm font-medium text-contrast">
				<TagCategoryFlagIcon class="size-4 shrink-0 text-purple" aria-hidden="true" />
				<span class="min-w-0 break-words">{{ flag.name || flag.key }}</span>
			</h3>
			<span
				v-if="!flag.active"
				v-tooltip="'Resolved but flag retained'"
				class="shrink-0 text-xs text-secondary"
				>Resolved</span
			>
		</div>
		<p v-if="flag.reason" class="m-0 whitespace-pre-wrap break-words text-primary">
			{{ flag.reason }}
		</p>
		<div v-if="flag.location" class="flex">
			<Button
				size="xs"
				type="quiet"
				class="!h-auto !min-h-0 !rounded-full !bg-surface-3 !px-2.5 !py-1 !text-xs !font-medium hover:!bg-surface-4"
				@click="emit('reveal', flag.location.review_panel_key)"
			>
				<PanelTopIcon class="!size-3.5 shrink-0" aria-hidden="true" />
				{{ locationTitle || flag.location.review_panel_key }}
			</Button>
		</div>
		<p v-if="!flag.active" class="m-0 text-secondary">
			This retained violation still blocks automatic approval.
		</p>

		<section v-if="hasEvidence" class="min-w-0 pt-1 text-xs" aria-label="Evidence">
			<EvidenceValue :value="flag.evidence ?? null" name="evidence" />
		</section>

		<details class="text-xs">
			<summary class="w-fit cursor-pointer text-secondary">Details</summary>
			<div class="mt-1.5 flex min-w-0 flex-col gap-3">
				<dl class="m-0 grid min-w-0 grid-cols-[auto_minmax(0,1fr)] items-center gap-x-3 gap-y-1.5">
					<template v-if="outcome">
						<dt class="text-secondary">Outcome</dt>
						<dd class="m-0">
							<span
								class="inline-flex items-center gap-1 rounded-full px-2 py-0.5 font-medium"
								:class="outcome.style.badge"
							>
								<component :is="outcome.style.icon" class="size-3.5 shrink-0" aria-hidden="true" />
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

				<section
					v-if="appliedIssues.length"
					class="flex min-w-0 flex-col gap-1.5"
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

				<section class="flex min-w-0 flex-col gap-1.5" :aria-labelledby="`${contentId}-json`">
					<h4 :id="`${contentId}-json`" class="m-0 text-xs font-normal text-secondary">
						Flag JSON
					</h4>
					<div ref="jsonBlock" class="relative">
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
				</section>
			</div>
		</details>
	</article>
</template>

<script setup lang="ts">
import type { PersistedProjectFlag } from '@modrinth/api-client'
import { CheckIcon, ClipboardCopyIcon, PanelTopIcon, TagCategoryFlagIcon } from '@modrinth/assets'
import { Button, CopyCode, IconButton, injectNotificationManager } from '@modrinth/ui'
import { computed, ref, useId } from 'vue'

import { outcomeStyles } from '~/components/ui/moderation/project-flag/tuning/outcome-styles'
import { tuningOutcomeLabels } from '~/components/ui/moderation/project-flag/tuning/run-preview'

import EvidenceValue from './evidence-value.vue'

const props = defineProps<{ flag: PersistedProjectFlag; locationTitle?: string }>()
const emit = defineEmits<{ reveal: [key: string] }>()
const { addNotification } = injectNotificationManager()

const outcome = computed(() => {
	const style = outcomeStyles[props.flag.flag_outcome]
	return style ? { style, label: tuningOutcomeLabels[props.flag.flag_outcome] } : undefined
})

const contentId = useId()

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
