<template>
	<article
		class="flex min-w-0 flex-col rounded-2xl border border-solid border-surface-4 bg-surface-3"
		:class="{ 'cursor-pointer transition-[filter] hover:brightness-125': !editDisabled }"
		@click="openEditor"
	>
		<header class="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-2 p-4 pb-1 pt-2.5">
			<div class="flex min-w-0 grow basis-48 items-center gap-2">
				<h2 class="m-0 min-w-0 break-words text-lg font-bold text-contrast">
					<NuxtLink
						v-if="!editDisabled"
						:to="editorLocation"
						class="rounded-md no-underline underline-offset-4 [color:inherit] hover:underline focus-visible:outline-brand"
					>
						{{ rule.name }}
					</NuxtLink>
					<span v-else>{{ rule.name }}</span>
				</h2>
				<TagItem
					v-if="!rule.enabled"
					v-tooltip="deploymentLabel"
					class="shrink-0"
					style="--_color: var(--color-red); --_bg-color: var(--color-red-bg)"
					tabindex="0"
				>
					Disabled
				</TagItem>
			</div>
			<div class="ml-auto flex shrink-0 items-center gap-0.5">
				<CopyCode
					v-tooltip="`Rule ID: ${rule.id}`"
					:text="String(rule.id)"
					title=""
					:aria-label="`Copy rule ID ${rule.id}`"
					@click.stop
				/>
				<CopyLinkButton :url="flagUrl" copy-label="Copy flag link" type="quiet" />
				<TeleportOverflowMenu
					type="quiet"
					:disabled="deleteDisabled || updating"
					:label="`Options for ${rule.name}`"
					tooltip="Rule options"
					:options="ruleOptions"
				>
					<MoreHorizontalIcon aria-hidden="true" />
				</TeleportOverflowMenu>
			</div>
		</header>

		<div class="flex min-w-0 flex-col gap-1 px-4 pb-4 pt-1">
			<div
				:id="detailsId"
				class="grid items-start gap-4 md:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]"
			>
				<pre
					ref="expressionPanel"
					class="ace-modrinth m-0 min-w-0 overflow-auto rounded-xl border border-solid border-surface-4 !bg-surface-1 p-4 text-sm leading-relaxed transition-[max-height] duration-300 motion-reduce:transition-none"
					:style="{ maxHeight: previewMaxHeight }"
					tabindex="0"
					aria-label="Rhai expression preview"
				><code v-if="preview"><template v-for="(line, index) in preview" :key="index"><span v-for="(token, tokenIndex) in line" :key="tokenIndex" :class="token.type.split('.').map((part) => 'ace_' + part)">{{ token.value }}</span>{{ index < preview.length - 1 ? '\n' : '' }}</template></code><code v-else>{{ rule.params.expression }}</code></pre>

				<div
					ref="detailsPanel"
					class="flex min-w-0 flex-col gap-4 overflow-y-auto transition-[max-height] duration-300 motion-reduce:transition-none"
					:style="{ maxHeight: previewMaxHeight }"
					role="group"
					aria-label="File scan patterns and questions"
					tabindex="0"
				>
					<section class="flex min-w-0 flex-col gap-2" aria-label="File scan patterns">
						<h3 class="m-0 text-sm font-semibold text-contrast">File scan patterns</h3>
						<dl v-if="patterns.length" class="m-0 divide-y divide-surface-4">
							<div v-for="[name, regex] in patterns" :key="name" class="flex flex-col gap-1 py-2">
								<dt class="break-words text-sm font-medium text-primary">{{ name }}</dt>
								<dd class="m-0 min-w-0 break-all text-sm text-secondary">
									<code class="whitespace-pre-wrap">{{ regex }}</code>
								</dd>
							</div>
						</dl>
						<p v-else class="m-0 text-sm text-secondary">No file scan patterns.</p>
					</section>
					<section class="flex min-w-0 flex-col gap-2" aria-label="Questions">
						<h3 class="m-0 text-sm font-semibold text-contrast">Questions</h3>
						<dl v-if="questions.length" class="m-0 divide-y divide-surface-4">
							<div
								v-for="[key, { question }] in questions"
								:key="key"
								class="flex flex-col gap-1 py-2"
							>
								<dt class="break-words text-sm font-medium text-primary">{{ key }}</dt>
								<dd class="m-0 min-w-0 whitespace-pre-wrap break-words text-sm text-secondary">
									{{ question }}
								</dd>
							</div>
						</dl>
						<p v-else class="m-0 text-sm text-secondary">No questions.</p>
					</section>
				</div>
			</div>

			<p v-if="rule.enabled && deploymentLabel" class="m-0 text-sm text-secondary">
				{{ deploymentLabel }}
			</p>
			<div class="mt-2 flex flex-wrap items-center gap-2">
				<RuleMetadata :rule="rule" />
				<Button
					v-if="canExpand"
					type="quiet"
					size="sm"
					class="ml-auto shrink-0"
					:aria-expanded="expanded"
					:aria-controls="detailsId"
					@click="expanded = !expanded"
				>
					{{ expanded ? 'Show less' : 'Show more' }}
				</Button>
			</div>
		</div>
		<slot name="delete-confirmation" />
	</article>
</template>

<script setup lang="ts">
import type { ProjectFlagRule } from '@modrinth/api-client'
import {
	CheckCircleIcon,
	EditIcon,
	MoreHorizontalIcon,
	TrashIcon,
	XCircleIcon,
} from '@modrinth/assets'
import '@modrinth/assets/styles/ace.css'
import {
	Button,
	type ButtonMenuOption,
	CopyCode,
	CopyLinkButton,
	TagItem,
	TeleportOverflowMenu,
} from '@modrinth/ui'
import { useResizeObserver } from '@vueuse/core'
import { computed, onMounted, onUpdated, ref, shallowRef, useId, useTemplateRef } from 'vue'

import type { tokenizeRhai } from './ace-rhai'
import RuleMetadata from './rule-metadata.vue'

const props = defineProps<{
	rule: ProjectFlagRule
	editDisabled?: boolean
	deleteDisabled?: boolean
	updating?: boolean
}>()
const emit = defineEmits<{ requestDelete: []; toggleEnabled: [] }>()
const collapsedHeight = 180
const expanded = ref(false)
const canExpand = ref(false)
const previewMaxHeight = computed(() => `${expanded.value ? 600 : collapsedHeight}px`)
const expressionPanel = useTemplateRef<HTMLPreElement>('expressionPanel')
const detailsPanel = useTemplateRef<HTMLDivElement>('detailsPanel')

function measureOverflow() {
	canExpand.value = [expressionPanel.value, detailsPanel.value].some(
		(panel) =>
			panel && (panel.offsetHeight > collapsedHeight || panel.scrollHeight > panel.clientHeight),
	)
	if (!canExpand.value) expanded.value = false
}

useResizeObserver([expressionPanel, detailsPanel], measureOverflow)
onUpdated(measureOverflow)

const detailsId = useId()
const route = useRoute()
const { origin } = useRequestURL()
const flagUrl = computed(() => `${origin}/project-flag/flag/${props.rule.id}`)
const editorLocation = computed(() => ({
	query: { ...route.query, rule: props.rule.id },
	hash: route.hash,
}))
const ruleOptions = computed<ButtonMenuOption[]>(() => [
	{
		type: 'link',
		label: 'Edit rule',
		icon: EditIcon,
		shown: !props.editDisabled,
		to: editorLocation.value,
	},
	{
		label: props.rule.enabled ? 'Disable rule' : 'Enable rule',
		icon: props.rule.enabled ? XCircleIcon : CheckCircleIcon,
		action: () => emit('toggleEnabled'),
	},
	{ label: 'Delete rule', icon: TrashIcon, tone: 'red', action: () => emit('requestDelete') },
])
const deploymentLabel = computed(() => {
	const { enabled, deployment_status: status } = props.rule
	if (!enabled) {
		return status === 'outdated'
			? 'Disabled · still live until the next deployment'
			: 'Disabled · excluded from runs and deployments'
	}
	if (status === 'current') return 'Deployed · current definition'
	if (status === 'outdated') return 'Outdated · definition differs from live'
	return ''
})
const patterns = computed(() => Object.entries(props.rule.params.scan_files_for))
const questions = computed(() => Object.entries(props.rule.params.decision_questions ?? {}))
const tokenize = shallowRef<typeof tokenizeRhai>()
const preview = computed(() => tokenize.value?.(props.rule.params.expression))

function openEditor(event: MouseEvent) {
	const target = event.target as Element | null
	const card = event.currentTarget as HTMLElement
	if (
		props.editDisabled ||
		event.defaultPrevented ||
		target?.closest?.('a, button, [role="button"]') ||
		card.ownerDocument.getSelection()?.isCollapsed === false
	) {
		return
	}
	return navigateTo(editorLocation.value)
}

onMounted(async () => {
	try {
		const { tokenizeRhai } = await import('./ace-rhai')
		tokenize.value = tokenizeRhai
	} catch {
		// The plain-text preview is available if Ace fails to load.
	}
})
</script>
