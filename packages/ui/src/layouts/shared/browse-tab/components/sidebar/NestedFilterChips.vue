<script setup lang="ts">
import { BanIcon, CheckIcon, ChevronDownIcon } from '@modrinth/assets'
import { useMediaQuery } from '@vueuse/core'
import type { ComponentPublicInstance } from 'vue'
import { computed, nextTick, ref } from 'vue'

import Collapsible from '#ui/components/base/Collapsible.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import type { FilterOption, FilterType } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'
import { filterOptionIcon, filterOptionLabel } from './filter-kinds'

const props = defineProps<{
	type: FilterType
}>()

const { formatMessage } = useVIntl()
const filters = injectBrowseFilters()

const messages = defineMessages({
	showOptions: {
		id: 'browse.filters.show-options',
		defaultMessage: 'Show {option} options',
	},
	hideOptions: {
		id: 'browse.filters.hide-options',
		defaultMessage: 'Hide {option} options',
	},
})

const REWRAP_DURATION_MS = 200

const expandedId = ref<string | null>(null)
const container = ref<HTMLElement | null>(null)
const chipElements = new Map<string, HTMLElement>()
const prefersReducedMotion = useMediaQuery('(prefers-reduced-motion: reduce)')

type ChipPositions = Map<string, { x: number; y: number }>

let positionsBeforePanelEnd: ChipPositions | null = null

function setChipElement(optionId: string, el: Element | ComponentPublicInstance | null) {
	if (el instanceof HTMLElement) chipElements.set(optionId, el)
	else chipElements.delete(optionId)
}

function chipPositions(): ChipPositions {
	const origin = container.value?.getBoundingClientRect()
	return new Map(
		[...chipElements].map(([id, el]) => {
			const rect = el.getBoundingClientRect()
			return [id, { x: rect.left - (origin?.left ?? 0), y: rect.top - (origin?.top ?? 0) }]
		}),
	)
}

function animateFrom(before: ChipPositions) {
	for (const el of chipElements.values()) {
		el.getAnimations().forEach((animation) => animation.cancel())
	}
	const after = chipPositions()
	for (const [id, el] of chipElements) {
		const from = before.get(id)
		const to = after.get(id)
		if (!from || !to) continue
		const dx = from.x - to.x
		const dy = from.y - to.y
		if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue
		el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'translate(0, 0)' }], {
			duration: REWRAP_DURATION_MS,
			easing: 'cubic-bezier(0.4, 0, 0.2, 1)',
		})
	}
}

async function toggleExpanded(optionId: string) {
	if (expandedId.value === optionId) {
		expandedId.value = null
		return
	}
	const before = prefersReducedMotion.value ? null : chipPositions()
	expandedId.value = optionId
	await nextTick()
	if (before) animateFrom(before)
}

function isPanelResize(event: TransitionEvent) {
	return (
		event.propertyName === 'grid-template-rows' &&
		event.target instanceof HTMLElement &&
		event.target.parentElement === container.value
	)
}

function onPanelTransitionEndCapture(event: TransitionEvent) {
	if (isPanelResize(event) && !prefersReducedMotion.value) {
		positionsBeforePanelEnd = chipPositions()
	}
}

async function onPanelTransitionEnd(event: TransitionEvent) {
	const before = positionsBeforePanelEnd
	positionsBeforePanelEnd = null
	if (!before || !isPanelResize(event)) return
	await nextTick()
	animateFrom(before)
}

const negative = computed(() => !props.type.supports.includes('include'))
const activeState = computed(() => (negative.value ? 'excluded' : 'included'))

function isActive(option: FilterOption) {
	return filters.optionState(props.type, option) === activeState.value
}

function activeSubOptionCount(option: FilterOption) {
	const subOptions = option.sub_options ?? []
	if (isActive(option)) return subOptions.length
	return subOptions.filter(isActive).length
}

function replaceOptions(removeIds: string[], addIds: string[]) {
	filters.selected.value = [
		...filters.selected.value.filter(
			(filter) => filter.type !== props.type.id || !removeIds.includes(filter.option),
		),
		...addIds.map((option) => ({ type: props.type.id, option, negative: negative.value })),
	]
}

function toggleOption(option: FilterOption) {
	if (negative.value) filters.toggleExcluded(props.type, option)
	else filters.toggleOption(props.type, option)
}

function toggleParent(option: FilterOption) {
	const subOptionIds = option.sub_options?.map((subOption) => subOption.id) ?? []
	if (activeSubOptionCount(option) > 0) replaceOptions([option.id, ...subOptionIds], [])
	else replaceOptions(subOptionIds, [option.id])
}

function toggleSubOption(parent: FilterOption, subOption: FilterOption) {
	if (!isActive(parent)) {
		toggleOption(subOption)
		return
	}
	const remaining = (parent.sub_options ?? [])
		.filter((option) => option.id !== subOption.id)
		.map((option) => option.id)
	replaceOptions([parent.id], remaining)
}

function idleIcon(option: FilterOption) {
	return negative.value ? BanIcon : filterOptionIcon(option)
}

function chipClass(active: boolean) {
	if (!active) return 'border-surface-5 bg-transparent text-primary'
	return negative.value
		? 'border-brand-red bg-highlight-red text-brand-red'
		: 'border-brand bg-brand-highlight text-brand'
}

function hoverClass(active: boolean) {
	if (!active) return 'hover:bg-surface-4 hover:text-contrast'
	return negative.value ? 'hover:bg-highlight-red' : 'hover:bg-brand-highlight'
}
</script>

<template>
	<div
		ref="container"
		class="flex flex-wrap gap-1.5"
		@transitionend.capture="onPanelTransitionEndCapture"
		@transitionend="onPanelTransitionEnd"
	>
		<template v-for="option in type.options" :key="option.id">
			<template v-if="option.sub_options?.length">
				<span
					:ref="(el) => setChipElement(option.id, el)"
					class="inline-flex h-7 max-w-full items-stretch overflow-hidden rounded-lg border text-sm font-semibold transition-colors duration-150"
					:class="chipClass(activeSubOptionCount(option) > 0)"
				>
					<button
						type="button"
						class="flex min-w-0 cursor-pointer items-center gap-1.5 border-none bg-transparent py-0 pl-2 pr-1.5 text-inherit transition-[background-color] duration-150"
						:class="hoverClass(activeSubOptionCount(option) > 0)"
						:aria-pressed="
							isActive(option) ? true : activeSubOptionCount(option) > 0 ? 'mixed' : false
						"
						@click="toggleParent(option)"
					>
						<component
							:is="negative ? BanIcon : CheckIcon"
							v-if="activeSubOptionCount(option) > 0"
							class="size-4 shrink-0"
							aria-hidden="true"
						/>
						<component
							:is="idleIcon(option)"
							v-else-if="idleIcon(option)"
							class="size-4 shrink-0 text-secondary"
							aria-hidden="true"
						/>
						<span class="truncate" :class="negative && isActive(option) && 'line-through'">
							{{ filterOptionLabel(option) }}
						</span>
						<Transition
							enter-active-class="transition-[max-width,opacity] duration-200 ease-out"
							leave-active-class="transition-[max-width,opacity] duration-200 ease-out"
							enter-from-class="max-w-0 opacity-0"
							enter-to-class="max-w-12"
							leave-from-class="max-w-12"
							leave-to-class="max-w-0 opacity-0"
						>
							<span
								v-if="!isActive(option) && activeSubOptionCount(option) > 0"
								class="-ml-1.5 shrink-0 overflow-hidden"
							>
								<span class="block whitespace-nowrap pl-1.5 tabular-nums opacity-80">
									{{ activeSubOptionCount(option) }}/{{ option.sub_options?.length }}
								</span>
							</span>
						</Transition>
					</button>
					<button
						type="button"
						class="grid w-7 shrink-0 cursor-pointer place-items-center border-0 border-l border-inherit bg-transparent p-0 text-inherit transition-[background-color] duration-150"
						:class="
							activeSubOptionCount(option) > 0
								? hoverClass(true)
								: 'text-secondary hover:bg-surface-4 hover:text-contrast'
						"
						:aria-expanded="expandedId === option.id"
						:aria-label="
							formatMessage(
								expandedId === option.id ? messages.hideOptions : messages.showOptions,
								{
									option: filterOptionLabel(option),
								},
							)
						"
						@click="toggleExpanded(option.id)"
					>
						<ChevronDownIcon
							class="size-4 transition-transform"
							:class="expandedId === option.id && 'rotate-180'"
							aria-hidden="true"
						/>
					</button>
				</span>
				<Collapsible
					:collapsed="expandedId !== option.id"
					:duration-ms="200"
					fade
					base-class="-mt-1.5 basis-full"
					class="pb-1 pl-3 pt-1.5"
				>
					<div
						role="group"
						class="flex flex-wrap gap-1.5 border-0 border-l-2 border-surface-5 py-0.5 pl-3"
					>
						<button
							v-for="subOption in option.sub_options"
							:key="subOption.id"
							type="button"
							class="inline-flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-lg border px-2 text-sm font-semibold transition-colors duration-150"
							:class="[
								chipClass(isActive(option) || isActive(subOption)),
								!(isActive(option) || isActive(subOption)) && hoverClass(false),
							]"
							:aria-pressed="isActive(option) || isActive(subOption)"
							@click="toggleSubOption(option, subOption)"
						>
							<component
								:is="negative ? BanIcon : CheckIcon"
								v-if="isActive(option) || isActive(subOption)"
								class="size-4 shrink-0"
								aria-hidden="true"
							/>
							<span
								class="truncate"
								:class="negative && (isActive(option) || isActive(subOption)) && 'line-through'"
							>
								{{ filterOptionLabel(subOption) }}
							</span>
						</button>
					</div>
				</Collapsible>
			</template>
			<button
				v-else
				:ref="(el) => setChipElement(option.id, el)"
				type="button"
				class="inline-flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-lg border px-2 text-sm font-semibold transition-colors duration-150"
				:class="[chipClass(isActive(option)), !isActive(option) && hoverClass(false)]"
				:aria-pressed="isActive(option)"
				@click="toggleOption(option)"
			>
				<component
					:is="negative ? BanIcon : CheckIcon"
					v-if="isActive(option)"
					class="size-4 shrink-0"
					aria-hidden="true"
				/>
				<component
					:is="idleIcon(option)"
					v-else-if="idleIcon(option)"
					class="size-4 shrink-0 text-secondary"
					aria-hidden="true"
				/>
				<span class="truncate" :class="negative && isActive(option) && 'line-through'">
					{{ filterOptionLabel(option) }}
				</span>
			</button>
		</template>
	</div>
</template>
