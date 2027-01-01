<template>
	<PageHeaderBadgeItem
		v-if="instance.launch_blocked"
		:icon="LockIcon"
		:aria-label="formatMessage(messages.lockedLabel)"
		class="!border-orange !bg-highlight-orange !text-orange"
	>
		{{ formatMessage(messages.locked) }}
	</PageHeaderBadgeItem>
	<PageHeaderBadgeItem
		v-else-if="instance.shared_instance && !instance.quarantined"
		:tooltip="sharedInstanceTooltip"
		:aria-label="formatMessage(messages.sharedLabel)"
		class="!border-blue !bg-highlight-blue !text-blue"
	>
		{{ formatMessage(messages.shared) }}
		<UnknownIcon class="block size-4 shrink-0 text-current" aria-hidden="true" />
	</PageHeaderBadgeItem>
</template>

<script setup lang="ts">
import { LockIcon, UnknownIcon } from '@modrinth/assets'
import { defineMessages, PageHeaderBadgeItem, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

import type { GameInstance } from '@/helpers/types'

const props = defineProps<{
	instance: GameInstance
}>()

const { formatMessage } = useVIntl()

const messages = defineMessages({
	locked: {
		id: 'instance.header-badge.locked',
		defaultMessage: 'Locked',
	},
	lockedLabel: {
		id: 'instance.header-badge.locked-label',
		defaultMessage: 'Locked instance information',
	},
	shared: {
		id: 'instance.header-badge.shared',
		defaultMessage: 'Shared',
	},
	sharedLabel: {
		id: 'instance.header-badge.shared-label',
		defaultMessage: 'Shared instance information',
	},
	sharedInstanceTooltip: {
		id: 'instance.shared-instance.tooltip',
		defaultMessage: "This instance's content is being managed by someone else.",
	},
	sharedInstanceOwnerTooltip: {
		id: 'instance.shared-instance.owner-tooltip',
		defaultMessage: "This instance's content is being shared to other users.",
	},
})

const sharedInstanceTooltip = computed(() =>
	formatMessage(
		props.instance.shared_instance?.role === 'owner'
			? messages.sharedInstanceOwnerTooltip
			: messages.sharedInstanceTooltip,
	),
)
</script>
