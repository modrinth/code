<script setup lang="ts">
import { BanIcon, CheckIcon, ChevronDownIcon } from '@modrinth/assets'
import type { Component } from 'vue'
import { computed, ref } from 'vue'

import Collapsible from '#ui/components/base/Collapsible.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'
import type { FilterOption, FilterType } from '#ui/utils/search'

import { injectBrowseFilters } from '../../providers/browse-filters'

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

const expandedId = ref<string | null>(null)

const negative = computed(() => !props.type.supports.includes('include'))
const activeState = computed(() => (negative.value ? 'excluded' : 'included'))

function optionLabel(option: FilterOption) {
	return option.formatted_name ?? option.id
}

function optionIcon(option: FilterOption): Component | undefined {
	return option.icon && typeof option.icon !== 'string' ? option.icon : undefined
}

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
	<div class="flex flex-wrap gap-1.5">
		<template v-for="option in type.options" :key="option.id">
			<template v-if="option.sub_options?.length">
				<span
					class="inline-flex h-7 max-w-full items-stretch overflow-hidden rounded-lg border border-solid text-sm font-semibold transition-colors duration-150"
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
							:is="optionIcon(option)"
							v-else-if="optionIcon(option)"
							class="size-4 shrink-0 text-secondary"
							aria-hidden="true"
						/>
						<span class="truncate" :class="negative && isActive(option) && 'line-through'">
							{{ optionLabel(option) }}
						</span>
						<span
							v-if="!isActive(option) && activeSubOptionCount(option) > 0"
							class="tabular-nums opacity-80"
						>
							{{ activeSubOptionCount(option) }}/{{ option.sub_options?.length }}
						</span>
					</button>
					<button
						type="button"
						class="grid w-7 shrink-0 cursor-pointer place-items-center border-0 border-l border-solid border-inherit bg-transparent p-0 text-inherit transition-[background-color] duration-150"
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
									option: optionLabel(option),
								},
							)
						"
						@click="expandedId = expandedId === option.id ? null : option.id"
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
						class="flex flex-wrap gap-1.5 border-0 border-l-2 border-solid border-surface-5 py-0.5 pl-3"
					>
						<button
							v-for="subOption in option.sub_options"
							:key="subOption.id"
							type="button"
							class="inline-flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-lg border border-solid px-2 text-sm font-semibold transition-colors duration-150"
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
								{{ optionLabel(subOption) }}
							</span>
						</button>
					</div>
				</Collapsible>
			</template>
			<button
				v-else
				type="button"
				class="inline-flex h-7 max-w-full cursor-pointer items-center gap-1.5 rounded-lg border border-solid px-2 text-sm font-semibold transition-colors duration-150"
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
					:is="optionIcon(option)"
					v-else-if="optionIcon(option)"
					class="size-4 shrink-0 text-secondary"
					aria-hidden="true"
				/>
				<span class="truncate" :class="negative && isActive(option) && 'line-through'">
					{{ optionLabel(option) }}
				</span>
			</button>
		</template>
	</div>
</template>
