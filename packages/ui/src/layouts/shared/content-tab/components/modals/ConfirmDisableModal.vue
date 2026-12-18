<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header, { itemType: visibleItemType, count: visibleCount })"
		fade="warning"
		max-width="500px"
	>
		<div class="flex flex-col gap-6">
			<Admonition
				class="shadow-none"
				type="warning"
				:header="visibleWarning?.admonitionHeader ?? ''"
			>
				{{ visibleWarning?.admonitionBody }}
			</Admonition>
		</div>

		<template #actions>
			<div class="flex gap-2 justify-end">
				<Button type="outlined" @click="modal?.hide()">
					<XIcon />
					{{ formatMessage(commonMessages.cancelButton) }}
				</Button>
				<Button
					v-tooltip="props.actionDisabled ? props.actionDisabledTooltip : undefined"
					type="colored"
					color="orange"
					:disabled="props.actionDisabled"
					@click="confirm"
				>
					<SlashIcon />
					{{ visibleWarning?.actionLabel }}
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { SlashIcon, XIcon } from '@modrinth/assets'
import { nextTick, ref } from 'vue'

import Admonition from '#ui/components/base/Admonition.vue'
import { Button } from '#ui/components/base/buttons'
import NewModal from '#ui/components/modal/NewModal.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import { commonMessages } from '#ui/utils/common-messages'

import type { ContentActionWarning, ContentType } from '../../types'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	header: {
		id: 'content.confirm-disable.header-by-type',
		defaultMessage:
			'Disable {itemType, select, mod {{count, plural, one {mod} other {mods}}} plugin {{count, plural, one {plugin} other {plugins}}} resourcepack {{count, plural, one {resource pack} other {resource packs}}} datapack {{count, plural, one {data pack} other {data packs}}} shader {{count, plural, one {shader} other {shaders}}} other {{count, plural, one {project} other {projects}}}}',
	},
})

const props = withDefaults(
	defineProps<{
		count: number
		itemType: ContentType | 'project'
		warning?: ContentActionWarning | null
		actionDisabled?: boolean
		actionDisabledTooltip?: string
	}>(),
	{
		actionDisabled: false,
		actionDisabledTooltip: undefined,
		warning: null,
	},
)

const emit = defineEmits<{
	(e: 'disable'): void
}>()

const modal = ref<InstanceType<typeof NewModal>>()
const visibleCount = ref(props.count)
const visibleItemType = ref(props.itemType)
const visibleWarning = ref(props.warning)

async function show() {
	await nextTick()
	visibleCount.value = props.count
	visibleItemType.value = props.itemType
	visibleWarning.value = props.warning
	modal.value?.show()
}

function confirm() {
	if (props.actionDisabled) return
	modal.value?.hide()
	emit('disable')
}

defineExpose({
	show,
})
</script>
