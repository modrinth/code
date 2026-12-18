<script setup lang="ts">
import { Accordion, CollapsibleGroupHeader, useDebugLogger } from '@modrinth/ui'
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

const props = withDefaults(
	defineProps<{
		title: string
		count: number
		collapsed?: boolean
		forceOpen?: boolean
		hideHeader?: boolean
		editable?: boolean
		startEditing?: boolean
		maxTitleLength?: number
		validateTitle?: (value: string) => boolean
		onTitleChange?: (value: string) => boolean | void | Promise<boolean | void>
	}>(),
	{
		collapsed: false,
		forceOpen: false,
		hideHeader: false,
		editable: false,
		startEditing: false,
	},
)

const emit = defineEmits<{
	(e: 'update:collapsed', collapsed: boolean): void
}>()

const debugLayout = useDebugLogger('Screenshots:Section')
const accordion = ref<InstanceType<typeof Accordion>>()
const header = ref<InstanceType<typeof CollapsibleGroupHeader>>()

function toggle() {
	debugLayout('toggle requested', {
		title: props.title,
		count: props.count,
		isOpen: accordion.value?.isOpen,
	})
	if (accordion.value?.isOpen) {
		accordion.value.close()
	} else {
		accordion.value?.open()
	}
}

function handleOpen() {
	debugLayout('opened', { title: props.title, count: props.count })
	emit('update:collapsed', false)
}

function handleClose() {
	debugLayout('closed', { title: props.title, count: props.count })
	emit('update:collapsed', true)
}

onMounted(() => {
	debugLayout('mounted', {
		title: props.title,
		count: props.count,
		collapsed: props.collapsed,
		hideHeader: props.hideHeader,
		forceOpen: props.forceOpen,
	})
})

onBeforeUnmount(() => {
	debugLayout('unmounted', { title: props.title, count: props.count })
})

async function startTitleEditing() {
	if (!props.editable) return
	await header.value?.startEditing()
}

watch(
	() => props.startEditing,
	async (shouldStartEditing) => {
		if (!shouldStartEditing) return
		await nextTick()
		await startTitleEditing()
	},
	{ immediate: true, flush: 'post' },
)
</script>

<template>
	<section class="flex w-full flex-col">
		<CollapsibleGroupHeader
			v-if="!hideHeader"
			ref="header"
			:title="title"
			:count="count"
			:open="accordion?.isOpen"
			:editable="editable"
			:max-title-length="maxTitleLength"
			:validate-title="validateTitle"
			:on-title-change="onTitleChange"
			@toggle="toggle"
		>
			<template v-if="$slots.actions" #actions="{ startEditing: startHeaderEditing }">
				<slot name="actions" :start-editing="startHeaderEditing" />
			</template>
		</CollapsibleGroupHeader>
		<Accordion
			ref="accordion"
			:open-by-default="hideHeader || !props.collapsed"
			:force-open="forceOpen"
			overflow-visible
			class="w-full"
			@on-open="handleOpen"
			@on-close="handleClose"
		>
			<div :class="{ 'mt-2.5': !hideHeader }">
				<slot />
			</div>
		</Accordion>
	</section>
</template>
