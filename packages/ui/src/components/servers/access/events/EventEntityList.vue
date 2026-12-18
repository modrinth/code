<template>
	<span
		class="inline-flex max-w-full min-w-0 items-center gap-x-1 align-middle"
		:class="
			singleLine
				? 'flex-wrap gap-y-0.5 whitespace-normal @[800px]:flex-nowrap @[800px]:overflow-hidden @[800px]:whitespace-nowrap'
				: 'flex-wrap gap-y-0.5'
		"
	>
		<template v-for="(entity, index) in visibleEntities" :key="entity.id">
			<EventEntityLink
				:entity="entity"
				:text-weight="entityTextWeight"
				:class="singleLine ? 'min-w-0 shrink' : ''"
			/>
			<span v-if="index < visibleEntities.length - 1" class="shrink-0 text-secondary">,</span>
		</template>
		<Tooltip
			v-if="hiddenCount > 0"
			theme="dismissable-prompt"
			class="inline-flex shrink-0 items-center"
			placement="top"
			interactive
		>
			<button
				type="button"
				class="inline-flex min-w-0 cursor-help items-center rounded-full border border-surface-5 bg-surface-4 px-1.5 py-1 leading-none text-xs text-secondary"
				:aria-label="hiddenTooltip"
			>
				{{ formatMessage(messages.hiddenCount, { count: hiddenCount }) }}
			</button>
			<template #popper>
				<div class="max-w-[22rem] -mr-4">
					<ScrollFade
						class="flex flex-col gap-2 overscroll-contain py-0.5"
						:style="{ maxHeight: hiddenEntitiesMaxHeight }"
						size="0.75rem"
					>
						<EventEntityLink
							v-for="entity in hiddenEntities"
							:key="entity.id"
							:entity="entity"
							:text-weight="entityTextWeight"
							class="min-w-0 pr-4"
							stack-secondary
						/>
					</ScrollFade>
				</div>
			</template>
		</Tooltip>
	</span>
</template>

<script setup lang="ts">
import { computed } from 'vue'

import ScrollFade from '#ui/components/base/ScrollFade.vue'
import { Tooltip } from '#ui/components/floating'

import { defineMessages, useVIntl } from '../../../../composables/i18n'
import EventEntityLink from './EventEntityLink.vue'
import type { EventEntity } from './types'

const props = withDefaults(
	defineProps<{
		entities: EventEntity[]
		limit?: number
		singleLine?: boolean
		entityTextWeight?: 'medium' | 'semibold'
	}>(),
	{
		limit: 3,
		singleLine: true,
		entityTextWeight: 'medium',
	},
)

const { formatMessage, locale } = useVIntl()

const TOOLTIP_VISIBLE_ROWS = 8
const TOOLTIP_ENTITY_HEIGHT_REM = 1.75
const TOOLTIP_ENTITY_GAP_REM = 0.5
const hiddenEntitiesMaxHeight = `${
	TOOLTIP_VISIBLE_ROWS * TOOLTIP_ENTITY_HEIGHT_REM +
	(TOOLTIP_VISIBLE_ROWS - 1) * TOOLTIP_ENTITY_GAP_REM
}rem`

const messages = defineMessages({
	hiddenCount: {
		id: 'servers.audit-log.event.entity-list.hidden-count',
		defaultMessage: '+{count, number}',
	},
})

const visibleEntities = computed(() => props.entities.slice(0, props.limit))
const hiddenEntities = computed(() => props.entities.slice(props.limit))
const hiddenCount = computed(() => hiddenEntities.value.length)
const hiddenTooltip = computed(() => {
	void locale.value
	return new Intl.ListFormat(locale.value, {
		style: 'long',
		type: 'conjunction',
	}).format(hiddenEntities.value.map((entity) => entity.label))
})
</script>
