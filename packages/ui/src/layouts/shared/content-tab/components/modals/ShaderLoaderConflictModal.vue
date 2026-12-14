<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		fade="warning"
		max-width="560px"
		scrollable
	>
		<div class="flex flex-col gap-6">
			<Admonition
				type="warning"
				:header="formatMessage(messages.admonitionHeader, { loader: loaderName })"
			>
				{{ admonitionBody }}
			</Admonition>

			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{
					formatMessage(messages.whatHappensLabel)
				}}</span>
				<ul class="m-0 list-disc pl-6 text-primary">
					<li v-for="effect in effects" :key="effect" class="leading-6 marker:text-secondary">
						{{ effect }}
					</li>
				</ul>
			</div>

			<div v-for="section in sections" :key="section.id" class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{ section.label }}</span>
				<div
					v-for="entry in section.entries"
					:key="entry.item.id"
					class="rounded-xl border border-solid border-surface-5 !bg-surface-2 p-4"
				>
					<ContentItemSummary
						:project="entry.item.project"
						:project-type="entry.item.projectType"
						:project-link="entry.item.projectLink"
						:version="entry.item.version"
						:version-link="entry.item.versionLink"
						:owner="entry.item.owner"
						:external="entry.item.external"
						:external-file="entry.item.externalFile"
					>
						<template v-if="entry.reason" #title-badges>
							<span class="truncate text-xs text-secondary">({{ entry.reason }})</span>
						</template>
					</ContentItemSummary>
				</div>
			</div>
		</div>

		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="hide">
					<XIcon aria-hidden="true" />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button type="colored" color="orange" @click="confirm">
					<SlashIcon aria-hidden="true" />
					{{ confirmLabel }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { SlashIcon, XIcon } from '@modrinth/assets'
import { computed, ref } from 'vue'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button } from '#ui/components/base/buttons'
import NewModal from '#ui/components/modal/NewModal.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

import type { ContentCardTableItem, ShaderLoaderConflictVariant } from '../../types'
import ContentItemSummary from '../ContentItemSummary.vue'

interface ConflictEntry {
	item: ContentCardTableItem
	reason?: string
}

interface ConflictSection {
	id: string
	label: string
	entries: ConflictEntry[]
}

const props = defineProps<{
	variant: ShaderLoaderConflictVariant
	loader: ContentCardTableItem
	renderer: ContentCardTableItem
	optifine: ContentCardTableItem
	optifabric?: ContentCardTableItem
	shader?: ContentCardTableItem
}>()

const emit = defineEmits<{
	(e: 'confirm'): void
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'content.shader-loader-conflict.header',
		defaultMessage: 'Shader loader conflict',
	},
	admonitionHeader: {
		id: 'content.shader-loader-conflict.admonition-header',
		defaultMessage: 'OptiFine conflicts with {loader}',
	},
	installBody: {
		id: 'content.shader-loader-conflict.install-body',
		defaultMessage:
			'To use {shader}, Modrinth App needs to install {loader} and {renderer}. You currently have OptiFine installed which would crash your instance.',
	},
	enableBody: {
		id: 'content.shader-loader-conflict.enable-body',
		defaultMessage:
			'{loader} and {renderer} are installed in this instance for your shaders. OptiFine isn’t compatible with them and would stop your instance from starting.',
	},
	enableLoaderBody: {
		id: 'content.shader-loader-conflict.enable-loader-body',
		defaultMessage:
			'To turn on {loader} and {renderer}, Modrinth App needs to disable OptiFine. You currently have OptiFine enabled which would crash your instance.',
	},
	installingLabel: {
		id: 'content.shader-loader-conflict.installing-label',
		defaultMessage: 'Installing',
	},
	installedLabel: {
		id: 'content.shader-loader-conflict.installed-label',
		defaultMessage: 'Installed',
	},
	enablingLabel: {
		id: 'content.shader-loader-conflict.enabling-label',
		defaultMessage: 'Enabling',
	},
	disablingLabel: {
		id: 'content.shader-loader-conflict.disabling-label',
		defaultMessage: 'Disabling',
	},
	reasonLoader: {
		id: 'content.shader-loader-conflict.reason-loader',
		defaultMessage: 'Shader loader',
	},
	reasonRequiredBy: {
		id: 'content.shader-loader-conflict.reason-required-by',
		defaultMessage: 'Required by {project}',
	},
	reasonOptifabric: {
		id: 'content.shader-loader-conflict.reason-optifabric',
		defaultMessage: 'Loads OptiFine on Fabric',
	},
	whatHappensLabel: {
		id: 'content.shader-loader-conflict.what-happens-label',
		defaultMessage: 'What happens?',
	},
	effectOptifineDisabled: {
		id: 'content.shader-loader-conflict.effect-optifine-disabled',
		defaultMessage:
			'{withOptifabric, select, true {OptiFine and OptiFabric will be disabled. You can turn them back on from the Mods tab} other {OptiFine will be disabled. You can turn it back on from the Mods tab}}',
	},
	effectLoaderInstalled: {
		id: 'content.shader-loader-conflict.effect-loader-installed',
		defaultMessage: '{loader} and {renderer} will be installed and enabled',
	},
	effectLoaderEnabled: {
		id: 'content.shader-loader-conflict.effect-loader-enabled',
		defaultMessage: '{loader} and {renderer} will be enabled',
	},
	effectActive: {
		id: 'content.shader-loader-conflict.effect-active',
		defaultMessage: '{shader} will be set as your active shader',
	},
	effectLoaderDisabled: {
		id: 'content.shader-loader-conflict.effect-loader-disabled',
		defaultMessage:
			'{loader} and {renderer} will be disabled. You can turn them back on from the Mods tab',
	},
	effectSwitchToOptifine: {
		id: 'content.shader-loader-conflict.effect-switch-to-optifine',
		defaultMessage:
			'Your shaders will load through OptiFine instead. Incompatible shaders will be disabled.',
	},
	effectSwitchToLoader: {
		id: 'content.shader-loader-conflict.effect-switch-to-loader',
		defaultMessage:
			'Your shaders will load through {loader} instead. Incompatible shaders will be disabled.',
	},
	disableOptifineButton: {
		id: 'content.shader-loader-conflict.disable-optifine-button',
		defaultMessage: 'Disable OptiFine',
	},
	disableLoaderButton: {
		id: 'content.shader-loader-conflict.disable-loader-button',
		defaultMessage: 'Disable {loader} and {renderer}',
	},
})

const modal = ref<InstanceType<typeof NewModal>>()

const loaderName = computed(() => props.loader.project.title)
const rendererName = computed(() => props.renderer.project.title)
const shaderName = computed(
	() => props.shader?.project.title ?? formatMessage(commonMessages.unknownLabel),
)

const admonitionBody = computed(() => {
	const values = {
		shader: shaderName.value,
		loader: loaderName.value,
		renderer: rendererName.value,
	}
	switch (props.variant) {
		case 'install-shader':
			return formatMessage(messages.installBody, values)
		case 'enable-optifine':
			return formatMessage(messages.enableBody, values)
		default:
			return formatMessage(messages.enableLoaderBody, values)
	}
})

const loaderEntries = computed<ConflictEntry[]>(() => [
	{ item: props.loader, reason: formatMessage(messages.reasonLoader) },
	{
		item: props.renderer,
		reason: formatMessage(messages.reasonRequiredBy, { project: loaderName.value }),
	},
])

const optifineEntries = computed<ConflictEntry[]>(() => [
	{ item: props.optifine },
	...(props.optifabric
		? [{ item: props.optifabric, reason: formatMessage(messages.reasonOptifabric) }]
		: []),
])

const sections = computed<ConflictSection[]>(() => {
	const disablingOptifine: ConflictSection = {
		id: 'disabling',
		label: formatMessage(messages.disablingLabel),
		entries: optifineEntries.value,
	}
	switch (props.variant) {
		case 'install-shader':
			return [
				{
					id: 'installing',
					label: formatMessage(messages.installingLabel),
					entries: [...(props.shader ? [{ item: props.shader }] : []), ...loaderEntries.value],
				},
				disablingOptifine,
			]
		case 'enable-optifine':
			return [
				{
					id: 'enabling',
					label: formatMessage(messages.enablingLabel),
					entries: optifineEntries.value,
				},
				{
					id: 'installed',
					label: formatMessage(messages.installedLabel),
					entries: loaderEntries.value,
				},
			]
		default:
			return [
				{
					id: 'enabling',
					label: formatMessage(messages.enablingLabel),
					entries: loaderEntries.value,
				},
				disablingOptifine,
			]
	}
})

const effects = computed(() => {
	const names = { loader: loaderName.value, renderer: rendererName.value }
	const optifineDisabled = formatMessage(messages.effectOptifineDisabled, {
		withOptifabric: props.optifabric ? 'true' : 'false',
	})
	switch (props.variant) {
		case 'install-shader':
			return [
				optifineDisabled,
				formatMessage(messages.effectLoaderInstalled, names),
				...(props.shader
					? [formatMessage(messages.effectActive, { shader: shaderName.value })]
					: []),
			]
		case 'enable-optifine':
			return [
				formatMessage(messages.effectLoaderDisabled, names),
				formatMessage(messages.effectSwitchToOptifine),
			]
		default:
			return [
				optifineDisabled,
				formatMessage(messages.effectLoaderEnabled, names),
				formatMessage(messages.effectSwitchToLoader, { loader: loaderName.value }),
			]
	}
})

const confirmLabel = computed(() =>
	props.variant === 'enable-optifine'
		? formatMessage(messages.disableLoaderButton, {
				loader: loaderName.value,
				renderer: rendererName.value,
			})
		: formatMessage(messages.disableOptifineButton),
)

function show() {
	modal.value?.show()
}

function hide() {
	modal.value?.hide()
}

function confirm() {
	modal.value?.hide()
	emit('confirm')
}

defineExpose({
	show,
	hide,
})
</script>
