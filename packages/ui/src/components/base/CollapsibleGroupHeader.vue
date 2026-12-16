<script setup lang="ts">
import { DropdownIcon } from '@modrinth/assets'
import { computed, ref, watch } from 'vue'

import { useVIntl } from '../../composables/i18n'
import { commonMessages, groupingMessages } from '../../utils/common-messages'
import IconButton from './buttons/IconButton.vue'
import InlineEditableText from './InlineEditableText.vue'
import TagItem from './TagItem.vue'

const props = withDefaults(
	defineProps<{
		title: string
		count?: number
		open?: boolean
		editable?: boolean
		maxTitleLength?: number
		validateTitle?: (value: string) => boolean
		onTitleChange?: (value: string) => boolean | void | Promise<boolean | void>
		toggleDisabled?: boolean
		toggleVariant?: 'plain' | 'icon-button'
	}>(),
	{
		count: 0,
		open: undefined,
		editable: false,
		maxTitleLength: undefined,
		validateTitle: undefined,
		onTitleChange: undefined,
		toggleDisabled: false,
		toggleVariant: 'plain',
	},
)

const emit = defineEmits<{
	toggle: [event: MouseEvent]
	targetClick: [event: MouseEvent]
	targetPointerdown: [event: PointerEvent]
}>()

defineSlots<{
	title?(): unknown
	actions?(props: { startEditing: () => Promise<void> }): unknown
}>()

const { formatMessage } = useVIntl()

const titleInput = ref<InstanceType<typeof InlineEditableText>>()
const titleModel = ref(props.title)
const toggleLabel = computed(() =>
	formatMessage(props.open ? groupingMessages.collapseGroup : groupingMessages.expandGroup),
)

watch(
	() => props.title,
	(title) => {
		titleModel.value = title
	},
)

async function startEditing() {
	await titleInput.value?.startEditing()
}

defineExpose({ titleInput, startEditing })
</script>

<template>
	<div
		class="group/header flex h-10 w-full items-center gap-2 border-0 border-b border-solid border-b-surface-5"
	>
		<div
			class="group/open-target flex min-w-0 items-center gap-2"
			:class="toggleDisabled ? 'cursor-default' : 'cursor-pointer'"
			@click="(event: MouseEvent) => emit('toggle', event)"
			@click.capture="(event: MouseEvent) => emit('targetClick', event)"
			@pointerdown.capture="(event: PointerEvent) => emit('targetPointerdown', event)"
		>
			<IconButton
				v-if="toggleVariant === 'icon-button'"
				type="quiet"
				size="xs"
				interaction="none"
				class="shrink-0"
				:class="toggleDisabled ? 'cursor-default' : 'cursor-pointer'"
				:aria-expanded="open"
				:label="toggleLabel"
				@click.stop="(event: MouseEvent) => emit('toggle', event)"
			>
				<DropdownIcon
					aria-hidden="true"
					class="text-secondary transition-all duration-300 group-hover/open-target:text-primary"
					:class="{ 'rotate-180': open }"
				/>
			</IconButton>
			<button
				v-else
				type="button"
				class="flex shrink-0 cursor-pointer items-center border-0 bg-transparent p-0"
				:aria-expanded="open"
				:aria-label="toggleLabel"
				@click.stop="(event: MouseEvent) => emit('toggle', event)"
			>
				<DropdownIcon
					class="size-5 shrink-0 text-secondary transition-all duration-300 group-hover/open-target:text-primary"
					:class="{ 'rotate-180': open }"
				/>
			</button>
			<slot name="title">
				<InlineEditableText
					v-if="editable"
					ref="titleInput"
					v-model="titleModel"
					activation-mode="manual"
					class="!h-10 select-none text-base font-semibold text-primary group-hover/open-target:text-contrast"
					:edit-label="formatMessage(commonMessages.renameButton)"
					max-width="24rem"
					icon-text-class="select-none"
					:max-length="maxTitleLength"
					:validate="validateTitle"
					:on-change="onTitleChange"
				/>
				<span
					v-else
					class="select-none truncate text-base font-semibold text-primary group-hover/open-target:text-contrast"
				>
					{{ title }}
				</span>
			</slot>
			<TagItem v-if="count" class="shrink-0 border-surface-3 bg-surface-2">
				{{ count }}
			</TagItem>
		</div>
		<div class="min-w-0 flex-1" />
		<div
			v-if="$slots.actions"
			class="flex shrink-0 items-center opacity-0 transition-opacity duration-250 group-hover/header:opacity-100 focus-within:opacity-100"
		>
			<slot name="actions" :start-editing="startEditing" />
		</div>
	</div>
</template>
