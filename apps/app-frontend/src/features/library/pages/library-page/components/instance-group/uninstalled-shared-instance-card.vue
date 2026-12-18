<script setup lang="ts">
import { DownloadIcon, SpinnerIcon } from '@modrinth/assets'
import { Button, IconButton, useVIntl } from '@modrinth/ui'
import { computed } from 'vue'

import { libraryInstanceMessages } from '@/features/library/messages'
import { injectSharedInstanceActions } from '@/features/library/shared-instances/actions-context'
import InstanceSharedBadge from '@/features/library/shared-instances/InstanceSharedBadge.vue'
import type { UninstalledSharedInstance } from '@/features/library/shared-instances/types'

import {
	injectLibraryActions,
	injectLibrarySelection,
	injectLibraryView,
} from '../../library-context'
import { getLibraryInstanceSelectionKey } from '../../types'
import InstanceCardView from '../InstanceCardView.vue'
import InstanceSelectionButton from './instance-selection-button.vue'

const props = defineProps<{
	instance: UninstalledSharedInstance
	instanceGroupId: string
	isSelectionAnchor?: boolean
}>()

const emit = defineEmits<{
	(e: 'toggle-selection', shiftKey: boolean): void
}>()

const { formatMessage } = useVIntl()
const { getSharedInstanceOwner } = injectLibraryView()
const { selectedLibraryInstances, isLibraryInstanceSelectionActive, canSelectLibraryInstance } =
	injectLibrarySelection()
const { openSharedInstanceContextMenu } = injectLibraryActions()
const { install, prefetchInstall, pendingInstallIds } = injectSharedInstanceActions()

const selected = computed(() =>
	selectedLibraryInstances.value.has(
		getLibraryInstanceSelectionKey({
			instanceId: props.instance.id,
			groupId: props.instanceGroupId,
		}),
	),
)

const selectable = computed(() => selected.value || canSelectLibraryInstance(props.instance.id))
const owner = computed(() => getSharedInstanceOwner(props.instance))
const isOwner = computed(() => props.instance.role === 'owner')
const pendingInstall = computed(() =>
	pendingInstallIds.value.has(props.instance.shared_instance_id),
)

const toggleSelection = (event?: MouseEvent) => {
	emit('toggle-selection', event?.shiftKey ?? false)
}

const activateCard = (event: MouseEvent) => {
	if (isLibraryInstanceSelectionActive.value || event.shiftKey) {
		if (selectable.value) toggleSelection(event)
	} else if (!pendingInstall.value) {
		install(props.instance, { event })
	}
}

const handleKeydown = (event: KeyboardEvent) => {
	if (event.target !== event.currentTarget) return

	if (event.key === 'Enter') {
		event.preventDefault()
		if (isLibraryInstanceSelectionActive.value) {
			toggleSelection()
		} else if (!pendingInstall.value) {
			install(props.instance)
		}
	} else if (event.key === ' ' && isLibraryInstanceSelectionActive.value) {
		event.preventDefault()
		toggleSelection()
	}
}
</script>

<template>
	<InstanceCardView
		class="group/card cursor-pointer -outline-offset-2 focus-visible:!outline-2 hover:brightness-110"
		:instance="instance"
		:selected="selected"
		dimmed
		:class="{ '!cursor-default opacity-50': !selectable }"
		data-library-instance-card
		:data-instance-id="instance.id"
		:data-instance-group="instanceGroupId"
		role="button"
		tabindex="0"
		:aria-label="
			isLibraryInstanceSelectionActive
				? formatMessage(
						selected
							? libraryInstanceMessages.deselectWithName
							: libraryInstanceMessages.selectWithName,
						{
							name: instance.name,
						},
					)
				: pendingInstall
					? formatMessage(libraryInstanceMessages.pendingInstall)
					: formatMessage(libraryInstanceMessages.installWithName, { name: instance.name })
		"
		:aria-pressed="isLibraryInstanceSelectionActive ? selected : undefined"
		@click="activateCard"
		@keydown="handleKeydown"
		@mouseenter="prefetchInstall(instance)"
		@focus="prefetchInstall(instance)"
		@contextmenu.prevent.stop="
			(event: MouseEvent) => openSharedInstanceContextMenu(event, instance)
		"
	>
		<template #icon-overlay="{ compact }">
			<InstanceSharedBadge
				v-if="isOwner || owner"
				:owner="owner"
				:is-owner="isOwner"
				:compact="compact"
			/>
			<div
				v-if="!compact && !isLibraryInstanceSelectionActive && !pendingInstall"
				class="absolute bottom-2 right-2 z-[2] flex items-center gap-1.5 opacity-0 transition-opacity group-hover/card:opacity-100 group-focus-visible/card:opacity-100 group-has-[:focus-visible]/card:opacity-100"
			>
				<Button
					type="colored"
					color="brand"
					size="sm"
					@click.stop="(event: MouseEvent) => install(instance, { event })"
				>
					<DownloadIcon aria-hidden="true" />
					{{ formatMessage(libraryInstanceMessages.install) }}
				</Button>
			</div>
		</template>
		<template #loading="{ compact }">
			<div
				v-if="pendingInstall"
				class="pointer-events-none absolute inset-0 z-[1] flex items-center justify-center"
			>
				<div class="absolute inset-0 bg-surface-1 opacity-30" />
				<SpinnerIcon
					v-tooltip="formatMessage(libraryInstanceMessages.pendingInstall)"
					class="relative animate-spin text-contrast"
					:class="compact ? 'size-5' : 'size-[30%]'"
					tabindex="-1"
				/>
			</div>
		</template>
		<template #leading="{ compact }">
			<IconButton
				v-if="compact && !isLibraryInstanceSelectionActive && !pendingInstall"
				v-tooltip="formatMessage(libraryInstanceMessages.install)"
				:label="formatMessage(libraryInstanceMessages.install)"
				type="colored"
				color="brand"
				size="md"
				class="opacity-0 transition-opacity group-hover/card:opacity-100 group-focus-visible/card:opacity-100 group-has-[:focus-visible]/card:opacity-100"
				@click.stop="(event: MouseEvent) => install(instance, { event })"
			>
				<DownloadIcon aria-hidden="true" />
			</IconButton>
		</template>
		<template #overlay="{ compact }">
			<InstanceSelectionButton
				v-if="selectable"
				:selected="selected"
				:compact="compact"
				:is-selection-anchor="isSelectionAnchor"
				@toggle="toggleSelection"
			/>
		</template>
	</InstanceCardView>
</template>
