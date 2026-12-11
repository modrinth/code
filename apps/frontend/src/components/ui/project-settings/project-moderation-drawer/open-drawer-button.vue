<script setup lang="ts">
import { ListTodoIcon, MessagesSquareIcon } from '@modrinth/assets'
import { defineMessages, IconButton, useVIntl } from '@modrinth/ui'
import { computed, ref } from 'vue'

import {
	isProjectChecklistVisible,
	projectPublishingColors,
	type ProjectPublishingState,
	projectPublishingTones,
} from '~/providers/project-publishing'

type DrawerView = 'moderation' | 'thread'

const props = defineProps<{
	state: ProjectPublishingState
	remaining: number
	controls?: string
}>()
const emit = defineEmits<{ open: [target: DrawerView] }>()

const { formatMessage } = useVIntl()
const messages = defineMessages({
	openChecklist: {
		id: 'project.settings.review.open-checklist',
		defaultMessage:
			'Open review checklist ({count, plural, one {# item remaining} other {# items remaining}})',
	},
	openThread: {
		id: 'project.settings.review.open-thread',
		defaultMessage: 'Open moderation thread',
	},
})
const launcherColor = computed(() => projectPublishingColors[projectPublishingTones[props.state]])
const showChecklist = computed(() => isProjectChecklistVisible(props.state, props.remaining))

const element = ref<HTMLDivElement>()
const checklistTrigger = ref<InstanceType<typeof IconButton>>()
const threadTrigger = ref<InstanceType<typeof IconButton>>()

function focusTrigger(target: DrawerView) {
	const trigger = target === 'thread' || !showChecklist.value ? threadTrigger : checklistTrigger
	trigger.value?.element?.focus()
}

defineExpose({ element, focusTrigger })
</script>

<template>
	<div ref="element" class="flex flex-col items-stretch gap-2">
		<IconButton
			v-if="showChecklist"
			ref="checklistTrigger"
			class="drawer-tab"
			:type="launcherColor ? 'colored' : 'base'"
			:color="launcherColor"
			size="xl"
			:circular="false"
			:label="formatMessage(messages.openChecklist, { count: remaining })"
			:aria-controls="controls"
			:aria-expanded="controls ? false : undefined"
			@click="emit('open', 'moderation')"
		>
			<ListTodoIcon aria-hidden="true" />
			<span v-if="remaining > 0" aria-hidden="true" class="text-base font-bold leading-none">
				{{ remaining }}
			</span>
		</IconButton>
		<IconButton
			ref="threadTrigger"
			class="drawer-tab"
			:type="launcherColor ? 'colored' : 'base'"
			:color="launcherColor"
			size="xl"
			:circular="false"
			:label="formatMessage(messages.openThread)"
			:aria-controls="controls"
			:aria-expanded="controls ? false : undefined"
			@click="emit('open', 'thread')"
		>
			<MessagesSquareIcon aria-hidden="true" />
		</IconButton>
	</div>
</template>

<style scoped>
.drawer-tab {
	@apply h-14 w-auto min-w-14 gap-1.5 rounded-l-xl rounded-r-none !px-3 shadow-lg;
}
</style>
