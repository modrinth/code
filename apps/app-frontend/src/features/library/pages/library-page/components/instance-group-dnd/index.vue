<script setup lang="ts">
import {
	DragDropProvider,
	type DragEndEvent,
	type DragMoveEvent,
	type DragOverEvent,
	DragOverlay,
	type DragStartEvent,
} from '@dnd-kit/vue'
import { DragGather, DragPreviewStack, useDragGather } from '@modrinth/ui'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'

import type { GameInstance } from '@/helpers/types'

import { injectInstanceGroupDrag, injectLibraryView } from '../../library-context'
import InstanceCardView from '../InstanceCardView.vue'

type InstanceDragData = {
	instanceId: string
	fromGroup: string
}

type InstanceGroupDndDropData = {
	groupId: string
}

const GROUP_HOVER_OPEN_DELAY = 750

const { instances, isSectionCollapsed, setSectionCollapsed } = injectLibraryView()
const {
	activeInstanceGroupDrag,
	instanceGroupDragPointer,
	instanceGroupDragStatus,
	instanceGroupDragTarget,
	startInstanceGroupDrag,
	updateInstanceGroupDrag,
	finishInstanceGroupDrag,
	setInstanceGroupDragTarget,
	getInstanceGroupDropState,
	moveDraggedInstancesToGroup,
} = injectInstanceGroupDrag()

const draggedInstances = computed(() => {
	const drag = activeInstanceGroupDrag.value
	if (!drag) return []

	const draggedInstanceIds = new Set(drag.instances.map((selection) => selection.instanceId))
	return instances.value.filter((instance) => draggedInstanceIds.has(instance.id))
})
const draggedInstance = computed(() => {
	const drag = activeInstanceGroupDrag.value
	return drag
		? instances.value.find((instance) => instance.id === drag.primaryInstanceId)
		: undefined
})
const {
	items: gatherItems,
	target: gatherTarget,
	isGathering,
	start: startGather,
	updateTarget: updateGatherTarget,
	clear: clearGather,
	finish: finishGather,
} = useDragGather<GameInstance>()

const instanceGroupDragStatusPopover = ref<HTMLElement>()
let statusPopoverFrame: number | undefined
let groupHoverOpenTimeout: ReturnType<typeof setTimeout> | undefined

const instanceGroupDragStatusStyle = computed(() => ({
	left: `${Math.min(instanceGroupDragPointer.value.x + 4, window.innerWidth - 220)}px`,
	top: `${Math.min(instanceGroupDragPointer.value.y + 4, window.innerHeight - 48)}px`,
}))

const hoveredCollapsedGroupId = computed(() => {
	const target = instanceGroupDragTarget.value
	if (
		!activeInstanceGroupDrag.value ||
		!target ||
		!isSectionCollapsed(target) ||
		!getInstanceGroupDropState(target).canDrop
	) {
		return null
	}

	return target
})

watch(
	activeInstanceGroupDrag,
	(drag) => {
		if (statusPopoverFrame !== undefined) {
			cancelAnimationFrame(statusPopoverFrame)
			statusPopoverFrame = undefined
		}

		const popover = instanceGroupDragStatusPopover.value
		if (!drag) {
			if (popover?.matches(':popover-open')) {
				popover.hidePopover()
			}
			return
		}

		statusPopoverFrame = requestAnimationFrame(() => {
			statusPopoverFrame = undefined
			const currentPopover = instanceGroupDragStatusPopover.value
			if (activeInstanceGroupDrag.value && !currentPopover?.matches(':popover-open')) {
				currentPopover?.showPopover()
			}
		})
	},
	{ flush: 'sync' },
)

function clearGroupHoverOpenTimeout() {
	if (groupHoverOpenTimeout !== undefined) {
		clearTimeout(groupHoverOpenTimeout)
	}
	groupHoverOpenTimeout = undefined
}

watch(hoveredCollapsedGroupId, (target) => {
	clearGroupHoverOpenTimeout()
	if (!target) return

	groupHoverOpenTimeout = setTimeout(() => {
		groupHoverOpenTimeout = undefined
		if (hoveredCollapsedGroupId.value === target) {
			setSectionCollapsed(target, false)
		}
	}, GROUP_HOVER_OPEN_DELAY)
})

onBeforeUnmount(() => {
	if (statusPopoverFrame !== undefined) {
		cancelAnimationFrame(statusPopoverFrame)
	}
	clearGroupHoverOpenTimeout()
})

function isAltKeyPressed(event?: Event) {
	return event instanceof MouseEvent || event instanceof KeyboardEvent ? event.altKey : false
}

function handleDragStart(event: DragStartEvent) {
	const sourceData = event.operation.source?.data as InstanceDragData | undefined
	if (!sourceData) return

	const pointer = event.operation.position.current
	startInstanceGroupDrag(
		sourceData.instanceId,
		sourceData.fromGroup,
		pointer,
		isAltKeyPressed(event.nativeEvent),
	)
	startInstanceGather(sourceData, pointer)
}

function startInstanceGather(source: InstanceDragData, pointer: { x: number; y: number }) {
	startGather(pointer, () => {
		const drag = activeInstanceGroupDrag.value
		if (!drag || drag.instances.length < 2) return null

		const instanceCards = Array.from(
			document.querySelectorAll<HTMLElement>('[data-library-instance-card]'),
		)
		return {
			source: instanceCards.find(
				(card) =>
					card.dataset.instanceId === source.instanceId &&
					card.dataset.instanceGroup === source.fromGroup,
			),
			entries: drag.instances.flatMap(({ instanceId, groupId }) => {
				const instance = instances.value.find((candidate) => candidate.id === instanceId)
				if (!instance) return []
				const matchingCards = instanceCards.filter(
					(card) => card.dataset.instanceId === instanceId && card.getClientRects().length > 0,
				)
				const element =
					matchingCards.find((candidate) => candidate.dataset.instanceGroup === groupId) ??
					matchingCards[0]
				return [{ key: instance.id, data: instance, element }]
			}),
		}
	})
}

function handleDragMove(event: DragMoveEvent) {
	const pointer = event.to ?? event.operation.position.current
	updateInstanceGroupDrag(pointer, isAltKeyPressed(event.nativeEvent))
	if (gatherItems.value.length > 0) {
		updateGatherTarget(pointer)
	}
}

function handleDragOver(event: DragOverEvent) {
	const targetData = event.operation.target?.data as InstanceGroupDndDropData | undefined
	setInstanceGroupDragTarget(targetData?.groupId ?? null)
}

async function handleDragEnd(event: DragEndEvent) {
	clearGroupHoverOpenTimeout()
	const targetData = event.operation.target?.data as InstanceGroupDndDropData | undefined
	let isMovingInstances = false
	if (!event.canceled && targetData) {
		const dropState = getInstanceGroupDropState(targetData.groupId)
		if (dropState.canDrop) {
			void moveDraggedInstancesToGroup(targetData.groupId, dropState.operation === 'add')
			isMovingInstances = true
		}
	}
	if (isMovingInstances) {
		await nextTick()
	}

	clearGather()
	finishInstanceGroupDrag()
}
</script>

<template>
	<DragDropProvider
		@drag-start="handleDragStart"
		@drag-move="handleDragMove"
		@drag-over="handleDragOver"
		@drag-end="handleDragEnd"
	>
		<slot />
		<Teleport to="body">
			<div class="pointer-events-none fixed inset-0 z-[9999]">
				<DragOverlay :drop-animation="null">
					<div
						v-if="draggedInstance"
						class="w-full transition-all duration-150 ease-out"
						:class="isGathering ? 'scale-[0.975]' : 'scale-100'"
					>
						<DragPreviewStack
							:count="draggedInstances.length"
							rounded="rounded-[20px]"
							class="w-full"
						>
							<InstanceCardView :instance="draggedInstance" class="opacity-90 shadow-lg" />
						</DragPreviewStack>
					</div>
				</DragOverlay>
			</div>
		</Teleport>
	</DragDropProvider>
	<DragGather
		v-if="gatherItems.length > 0"
		:items="gatherItems"
		:target="gatherTarget"
		match-source-size
		@complete="finishGather"
	>
		<template #default="{ item }">
			<DragPreviewStack rounded="rounded-[20px]" class="w-full">
				<InstanceCardView :instance="item.data" class="opacity-90 shadow-lg" />
			</DragPreviewStack>
		</template>
	</DragGather>
	<Teleport to="body">
		<div
			ref="instanceGroupDragStatusPopover"
			popover="manual"
			class="pointer-events-none fixed inset-auto z-[9999] m-0 rounded-xl border border-surface-5 bg-surface-4 px-2 py-1.5 text-sm font-semibold text-contrast empty:hidden"
			:style="instanceGroupDragStatusStyle"
		>
			{{ instanceGroupDragStatus }}
		</div>
	</Teleport>
</template>
