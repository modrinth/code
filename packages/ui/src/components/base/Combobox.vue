<template>
	<div ref="containerRef" class="relative inline-block w-full">
		<!-- Searchable mode: input trigger -->
		<div v-if="searchable" class="relative w-full rounded-xl">
			<Input
				ref="searchTriggerRef"
				v-model="searchQuery"
				:icon="resolvedSearchIcon"
				:type="searchType"
				:name="searchName"
				:placeholder="searchPlaceholder || placeholder"
				:disabled="disabled"
				:clearable="clearable"
				:autocomplete="searchAutocomplete"
				:autocorrect="searchAutocorrect"
				:autocapitalize="searchAutocapitalize"
				:spellcheck="searchSpellcheck"
				:inputmode="searchInputmode"
				:input-attrs="{
					role: 'combobox',
					'aria-expanded': isOpen,
					'aria-labelledby': ariaLabelledby,
					...searchInputAttrs,
				}"
				:appearance="searchInputVariant"
				:size="searchInputSize"
				:wrapper-class="searchWrapperClass ? `w-full ${searchWrapperClass}` : 'w-full'"
				:input-class="resolvedSearchInputClass"
				class="relative z-[1]"
				@input="handleSearchInput"
				@keydown="handleSearchKeydown"
				@focusin="handleSearchFocus"
				@focusout="handleSearchFocusout"
				@click="handleSearchClick"
				@clear="handleSearchClear"
			>
				<template v-if="$slots.prefix" #prefix>
					<slot name="prefix" />
				</template>
				<template v-if="$slots.suffix" #suffix>
					<slot name="suffix" />
				</template>
				<template v-if="searchSelectionOverlayVisible" #control-overlay>
					<div class="flex min-w-0 items-center gap-2">
						<span class="min-w-0 truncate">{{ searchQuery }}</span>
						<slot name="search-selection-affix" :option="selectedOption" />
					</div>
				</template>
				<template v-if="showChevron" #trailing>
					<button
						type="button"
						tabindex="-1"
						class="flex size-7 -m-2 shrink-0 cursor-pointer items-center justify-center border-none bg-transparent p-0 text-secondary disabled:cursor-not-allowed"
						:disabled="disabled"
						:aria-expanded="isOpen"
						:aria-haspopup="listbox ? 'listbox' : 'menu'"
						aria-label="Toggle dropdown"
						@mousedown.prevent
						@click.stop="handleSearchChevronClick"
					>
						<ChevronLeftIcon
							class="pointer-events-none size-5 transition-transform duration-150"
							:class="
								isOpen ? (openDirection === 'down' ? 'rotate-90' : '-rotate-90') : '-rotate-90'
							"
							aria-hidden="true"
						/>
					</button>
				</template>
			</Input>
		</div>

		<!-- Standard mode: button trigger -->
		<ButtonFrame
			v-else
			:id="triggerId"
			ref="triggerRef"
			as="button"
			native-type="button"
			:type="triggerType"
			:size="triggerSize"
			:interaction="triggerInteraction"
			:disabled="disabled"
			:class="[
				'min-w-full w-full !justify-between overflow-hidden text-left',
				props.triggerClass,
				{ 'z-[100005]': isOpen },
			]"
			:aria-expanded="isOpen"
			:aria-haspopup="listbox ? 'listbox' : 'menu'"
			:aria-disabled="disabled || undefined"
			:aria-labelledby="ariaLabelledby ? `${ariaLabelledby} ${triggerId}` : undefined"
			@click="handleTriggerClick($event)"
			@keydown="handleTriggerKeydown"
		>
			<div class="flex min-w-0 items-center gap-2">
				<slot name="prefix"></slot>
				<component
					:is="selectedOption?.icon"
					v-if="showIconInSelected && selectedOption?.icon"
					class="h-5 w-5 shrink-0"
				/>
				<span
					v-if="selectedOption"
					class="min-w-0 truncate font-semibold leading-tight text-inherit"
				>
					<slot name="selected" :label="selectedTriggerText">{{ selectedTriggerText }}</slot>
				</span>
				<span v-else class="min-w-0 truncate text-secondary opacity-70 font-medium leading-tight">
					{{ placeholderText }}
				</span>
			</div>
			<div class="flex shrink-0 items-center gap-1">
				<slot name="suffix"></slot>
				<ChevronLeftIcon
					v-if="showChevron"
					class="size-5 shrink-0 text-primary transition-transform duration-150"
					:class="isOpen ? (openDirection === 'down' ? 'rotate-90' : '-rotate-90') : '-rotate-90'"
				/>
			</div>
		</ButtonFrame>

		<Teleport v-if="isClient" :to="teleportTarget">
			<Transition name="floating-expand" :css="animateDropdown">
				<div
					v-if="shouldRenderDropdown"
					ref="dropdownRef"
					class="fixed z-[100005] flex flex-col overflow-hidden rounded-[14px]"
					:class="[
						menuDropdown
							? 'bg-surface-3 shadow-lg ring-1 ring-surface-5'
							: 'border border-surface-5 bg-surface-4',
						props.dropdownClass,
						menuDropdown
							? ''
							: openDirection === 'up'
								? 'shadow-[0_-25px_50px_-12px_rgb(0,0,0,0.25)]'
								: 'shadow-2xl',
					]"
					:style="[dropdownStyle, { transformOrigin: dropdownTransformOrigin }]"
					:role="listbox ? 'listbox' : 'menu'"
					@pointerdown.stop
					@mousedown.stop
					@keydown="handleDropdownKeydown"
				>
					<div
						v-if="filteredOptions.length > 0"
						ref="optionsScrollbarRef"
						class="combobox-options-scrollbar"
						:class="menuDropdown ? 'bg-surface-3' : 'bg-surface-4'"
						data-overlayscrollbars-initialize
						@mousedown.prevent.stop
					>
						<div
							ref="optionsContainerRef"
							class="overflow-y-auto"
							:style="{ maxHeight: `${maxHeight}px` }"
							data-overlayscrollbars-viewport
						>
							<div
								ref="optionsListRef"
								class="relative flex flex-col"
								:class="{ 'p-2': menuDropdown }"
							>
								<template v-for="(item, index) in filteredOptions" :key="item.key">
									<div v-if="item.type === 'divider'" class="h-px bg-surface-5"></div>
									<component
										:is="item.type === 'link' ? 'a' : 'span'"
										v-else
										:ref="(el: HTMLElement) => setOptionRef(el as HTMLElement, index)"
										:href="item.type === 'link' && !item.disabled ? item.href : undefined"
										:target="item.type === 'link' && !item.disabled ? item.target : undefined"
										:role="listbox ? 'option' : 'menuitem'"
										:aria-selected="listbox && item.value === modelValue"
										:aria-disabled="item.disabled || undefined"
										:data-focused="focusedIndex === index"
										class="group/option flex items-center gap-2.5 cursor-pointer text-left transition-all duration-150"
										:class="[
											menuDropdown ? 'min-h-9 rounded-[10px] px-3 py-1.5' : 'px-4 py-3',
											getOptionClasses(item, index),
										]"
										tabindex="-1"
										@mousedown.prevent
										@click="handleOptionClick(item, index)"
										@mouseenter="handleOptionMouseEnter(item, index)"
									>
										<slot
											name="option"
											:item="item"
											:index="index"
											:is-selected="!!(listbox && item.value === modelValue)"
										>
											<div class="flex w-full items-center justify-between gap-2">
												<div class="flex items-center gap-2">
													<component
														:is="item.icon"
														v-if="item.icon"
														class="h-5 w-5"
														:class="item.value === modelValue ? 'text-green' : 'text-primary'"
													/>
													<div class="flex flex-col gap-1.5">
														<span
															class="font-semibold leading-tight"
															:class="item.value === modelValue ? 'text-green' : 'text-primary'"
														>
															{{ item.label }}
														</span>
														<span
															v-if="item.subLabel"
															class="text-sm"
															:class="item.value === modelValue ? 'text-green' : 'text-secondary'"
														>
															{{ item.subLabel }}
														</span>
													</div>
												</div>
												<slot name="option-suffix" :item="item"></slot>
											</div>
										</slot>
									</component>
								</template>
							</div>
						</div>
					</div>

					<div
						v-else-if="searchQuery"
						class="text-center text-sm text-secondary"
						:class="menuDropdown ? 'px-3 py-2.5' : 'p-4'"
					>
						{{ noOptionsMessage }}
					</div>

					<slot name="dropdown-footer"></slot>
				</div>
			</Transition>
		</Teleport>
	</div>
</template>

<script setup lang="ts" generic="T">
import 'overlayscrollbars/overlayscrollbars.css'

import { ChevronLeftIcon, SearchIcon } from '@modrinth/assets'
import { onClickOutside } from '@vueuse/core'
import { OverlayScrollbars, type PartialOptions } from 'overlayscrollbars'
import {
	type Component,
	computed,
	nextTick,
	onMounted,
	onUnmounted,
	ref,
	shallowRef,
	useId,
	useSlots,
	watch,
} from 'vue'

import { dismissTooltip } from '../../providers/tooltip'
import ButtonFrame from './buttons/ButtonFrame.vue'
import type {
	ButtonElementHandle,
	ButtonInteraction,
	ButtonSize,
	ButtonType,
} from './buttons/types'
import Input from './inputs/Input.vue'
import type { InputSize } from './inputs/types'

export interface ComboboxOption<T> {
	value: T
	label: string
	subLabel?: string
	icon?: Component
	disabled?: boolean
	class?: string
	type?: 'button' | 'link' | 'divider'
	href?: string
	target?: string
	action?: () => void
	searchTerms?: string[]
}

export type ComboboxSearchInputVariant = 'surface' | 'button' | 'transparent'

type OverlayScrollbarsInstance = NonNullable<ReturnType<typeof OverlayScrollbars>>
type ViewportRect = {
	width: number
	height: number
	offsetTop: number
	offsetLeft: number
}

const DROPDOWN_VIEWPORT_MARGIN = 8
const DROPDOWN_GAP = 8
const DEFAULT_MAX_HEIGHT = 300
const OPTIONS_OVERLAY_SCROLLBARS_OPTIONS = Object.freeze<PartialOptions>({
	overflow: {
		x: 'hidden',
		y: 'scroll',
	},
	scrollbars: {
		theme: 'os-theme-modrinth',
		autoHide: 'leave',
		autoHideSuspend: true,
	},
})

function isDropdownOption<T>(
	opt: ComboboxOption<T> | { type: 'divider' },
): opt is ComboboxOption<T> {
	return 'value' in opt
}

function isDivider<T>(opt: ComboboxOption<T> | { type: 'divider' }): opt is { type: 'divider' } {
	return opt.type === 'divider'
}

const props = withDefaults(
	defineProps<{
		modelValue?: T
		options: (ComboboxOption<T> | { type: 'divider' })[]
		/** Options to filter after the user types; defaults to options. */
		searchOptions?: (ComboboxOption<T> | { type: 'divider' })[]
		placeholder?: string
		disabled?: boolean
		searchable?: boolean
		clearable?: boolean
		closeOnSelect?: boolean
		searchPlaceholder?: string
		listbox?: boolean
		showChevron?: boolean
		showIconInSelected?: boolean
		maxHeight?: number
		displayValue?: string
		searchValue?: string
		triggerClass?: string
		/** Shared button frame style for non-searchable combobox triggers. */
		triggerType?: ButtonType
		triggerSize?: ButtonSize
		triggerInteraction?: ButtonInteraction
		dropdownClass?: string
		dropdownVariant?: 'default' | 'menu'
		animateDropdown?: boolean
		/** Additional selectors to ignore when detecting outside clicks */
		outsideClickIgnore?: string[]
		/** Width for the teleported dropdown; defaults to the trigger/input width */
		dropdownWidth?: string | number
		/** Minimum width for the teleported dropdown */
		dropdownMinWidth?: string | number
		/** Edge of the trigger to align the dropdown with before viewport clamping. */
		dropdownAlign?: 'left' | 'right'
		forceDirection?: 'up' | 'down'
		noOptionsMessage?: string
		disableSearchFilter?: boolean
		minSearchLengthToOpen?: number
		/** Keep the selected option's label in the input after selection, and show all options on focus */
		syncWithSelection?: boolean
		/** Select the searchable input text when the field receives focus */
		selectSearchTextOnFocus?: boolean
		/** Show a search icon in the searchable input */
		showSearchIcon?: boolean
		/** Custom leading icon for the searchable input */
		searchIcon?: Component
		searchType?: 'text' | 'search'
		searchName?: string
		searchInputmode?: 'text' | 'search'
		searchAutocomplete?: string
		searchAutocorrect?: 'on' | 'off'
		searchAutocapitalize?: 'none' | 'off' | 'sentences' | 'words' | 'characters'
		searchSpellcheck?: boolean
		searchInputAttrs?: Record<string, string | number | boolean | undefined>
		searchInputVariant?: ComboboxSearchInputVariant
		searchWrapperClass?: string
		searchInputSize?: InputSize
		ariaLabelledby?: string
	}>(),
	{
		placeholder: 'Select an option',
		disabled: false,
		searchable: false,
		clearable: false,
		closeOnSelect: true,
		searchPlaceholder: 'Search...',
		listbox: true,
		showChevron: true,
		showIconInSelected: false,
		maxHeight: DEFAULT_MAX_HEIGHT,
		noOptionsMessage: 'No results found',
		minSearchLengthToOpen: 0,
		syncWithSelection: true,
		selectSearchTextOnFocus: false,
		showSearchIcon: false,
		searchType: 'text',
		searchInputVariant: 'surface',
		searchInputSize: 'standard',
		triggerType: 'base',
		triggerSize: 'md',
		triggerInteraction: 'surface',
		animateDropdown: true,
		dropdownVariant: 'default',
		dropdownAlign: 'left',
		outsideClickIgnore: () => [],
		ariaLabelledby: undefined,
	},
)

const emit = defineEmits<{
	'update:modelValue': [value: T]
	select: [option: ComboboxOption<T>]
	'option-hover': [option: ComboboxOption<T>]
	open: []
	close: []
	searchInput: [query: string]
	searchBlur: [query: string]
}>()

const slots = useSlots()

const menuDropdown = computed(() => props.dropdownVariant === 'menu')
const isOpen = ref(false)
const searchQuery = ref('')
const userHasTyped = ref(false)
const focusedIndex = ref(-1)
const containerRef = ref<HTMLElement>()
const triggerRef = ref<ButtonElementHandle>()
const triggerId = useId()
const searchTriggerRef = ref<InstanceType<typeof Input>>()
const dropdownRef = ref<HTMLElement>()
const dropdownDocument = shallowRef<Document>()
const teleportTarget = computed(
	() =>
		dropdownDocument.value?.body ??
		containerRef.value?.ownerDocument.body ??
		(typeof document !== 'undefined' ? document.body : 'body'),
)
const optionsScrollbarRef = ref<HTMLElement>()
const optionsContainerRef = ref<HTMLElement>()
const optionsListRef = ref<HTMLElement>()
const optionRefs = ref<(HTMLElement | null)[]>([])
const rafId = ref<number | null>(null)
const optionsOverlayScrollbars = ref<OverlayScrollbarsInstance | null>(null)
let listenerWindow: Window | undefined
let stopOutsideClick: (() => void) | undefined

function getDropdownDocument() {
	return dropdownDocument.value ?? containerRef.value?.ownerDocument ?? document
}

function getDropdownWindow() {
	return getDropdownDocument().defaultView ?? window
}

const effectiveTriggerEl = computed(() => {
	if (props.searchable && searchTriggerRef.value) {
		return (searchTriggerRef.value as unknown as { $el: HTMLElement }).$el as HTMLElement
	}

	return triggerRef.value?.element ?? undefined
})
const outsideClickIgnoreTargets = computed(() => [
	effectiveTriggerEl,
	containerRef,
	...props.outsideClickIgnore,
])

const dropdownStyle = ref({
	top: '0px',
	left: '0px',
	width: '0px',
	minWidth: '0px',
})

const openDirection = ref<'down' | 'up'>('down')
const dropdownTransformOrigin = computed(() =>
	openDirection.value === 'up' ? 'bottom center' : 'top center',
)

const selectedOption = computed<ComboboxOption<T> | undefined>(() => {
	return [...props.options, ...(props.searchOptions ?? [])].find(
		(opt): opt is ComboboxOption<T> => isDropdownOption(opt) && opt.value === props.modelValue,
	)
})

/** Extra content (e.g. channel pill) next to the label while the search field is idle */
const searchSelectionOverlayVisible = computed(() => {
	if (!props.searchable || !props.syncWithSelection || !selectedOption.value) return false
	if (!slots['search-selection-affix']) return false
	if (isOpen.value || userHasTyped.value) return false
	return true
})

const resolvedSearchIcon = computed(
	() => props.searchIcon ?? (props.showSearchIcon ? SearchIcon : undefined),
)

const resolvedSearchInputClass = computed(() => {
	const parts: string[] = []
	if (searchSelectionOverlayVisible.value) {
		parts.push('!text-transparent [caret-color:var(--color-text-primary)] selection:bg-transparent')
	}
	return parts.join(' ')
})

const selectedTriggerText = computed(() => {
	if (props.displayValue !== undefined) return props.displayValue
	return selectedOption.value?.label ?? ''
})

const placeholderText = computed(() => {
	if (props.displayValue !== undefined) return props.displayValue
	return props.placeholder
})

const hasMinimumSearchLength = computed(
	() => !props.searchable || searchQuery.value.trim().length >= props.minSearchLengthToOpen,
)

const optionsWithKeys = computed(() => {
	return props.options.map((opt, index) => ({
		...opt,
		key: isDivider(opt) ? `divider-${index}` : `option-${opt.value}`,
	}))
})

const searchOptionsWithKeys = computed(() => {
	return (props.searchOptions ?? props.options).map((opt, index) => ({
		...opt,
		key: isDivider(opt) ? `divider-${index}` : `option-${opt.value}`,
	}))
})

const filteredOptions = computed(() => {
	if (!searchQuery.value || !props.searchable || !userHasTyped.value) {
		return optionsWithKeys.value
	}
	if (props.disableSearchFilter) return searchOptionsWithKeys.value

	const query = searchQuery.value.toLowerCase()
	return searchOptionsWithKeys.value.filter((opt) => {
		if (isDivider(opt)) return false
		if (opt.label.toLowerCase().includes(query)) return true
		if (opt.searchTerms?.some((term) => term.toLowerCase().includes(query))) return true
		return false
	})
})

const hasDropdownContent = computed(() => {
	return filteredOptions.value.length > 0 || !!searchQuery.value || !!slots['dropdown-footer']
})

const shouldRenderDropdown = computed(() => {
	return isOpen.value && hasDropdownContent.value
})

function getOptionClasses(item: ComboboxOption<T> & { key: string }, _index: number) {
	const isSelected = props.listbox && item.value === props.modelValue

	if (menuDropdown.value) {
		return [
			item.class,
			{
				'text-contrast hover:bg-surface-4 focus:bg-surface-4 data-[focused=true]:bg-surface-4':
					!isSelected,
				'bg-highlight-green text-green': isSelected,
				'cursor-not-allowed opacity-50 pointer-events-none': item.disabled,
			},
		]
	}

	return [
		item.class,
		{
			'bg-surface-4 text-contrast hover:brightness-[115%] focus:brightness-[115%]': !isSelected,
			'bg-highlight-green text-green hover:bg-highlight-green focus:bg-highlight-green': isSelected,
			'cursor-not-allowed opacity-50 pointer-events-none': item.disabled,
		},
	]
}

function setOptionRef(el: HTMLElement | null, index: number) {
	optionRefs.value[index] = el
}

function setInitialFocus() {
	focusedIndex.value = props.listbox
		? filteredOptions.value.findIndex(
				(opt) => isDropdownOption(opt) && opt.value === props.modelValue,
			)
		: -1

	if (focusedIndex.value >= 0) {
		scrollOptionIntoView(focusedIndex.value, 'center')
	}
}

function getOptionsViewport(): HTMLElement | undefined {
	return optionsOverlayScrollbars.value?.elements().viewport ?? optionsContainerRef.value
}

function scrollOptionIntoView(index: number, block: 'center' | 'nearest') {
	const option = optionRefs.value[index]
	const viewport = getOptionsViewport()
	if (!option || !viewport) return

	const optionTop = option.offsetTop
	const optionHeight = option.offsetHeight
	const viewHeight = viewport.clientHeight
	const current = viewport.scrollTop

	if (block === 'center') {
		viewport.scrollTop = Math.max(0, optionTop - (viewHeight - optionHeight) / 2)
		return
	}

	if (optionTop < current) {
		viewport.scrollTop = optionTop
	} else if (optionTop + optionHeight > current + viewHeight) {
		viewport.scrollTop = optionTop + optionHeight - viewHeight
	}
}

function estimateDropdownHeight(): number {
	const optionHeight = menuDropdown.value ? 36 : 44
	const optionWithSubLabelHeight = menuDropdown.value ? 60 : 68
	const dividerHeight = 1
	let height = menuDropdown.value && filteredOptions.value.length > 0 ? 16 : 0

	if (filteredOptions.value.length === 0) {
		if (searchQuery.value) {
			height += 52
		}
	} else {
		for (const item of filteredOptions.value) {
			if (isDivider(item)) {
				height += dividerHeight
			} else {
				height += item.subLabel ? optionWithSubLabelHeight : optionHeight
			}
		}

		height = Math.min(height, props.maxHeight)
	}

	if (slots['dropdown-footer']) {
		height += 48
	}

	return height
}

function previewOpenDirection() {
	if (!effectiveTriggerEl.value) return

	const triggerRect = getTriggerRect(effectiveTriggerEl.value)
	const viewport = getViewportRect()
	const dropdownRect = { width: triggerRect.width, height: estimateDropdownHeight() }
	const direction = determineOpenDirection(triggerRect, dropdownRect, viewport)
	openDirection.value = direction
	dropdownStyle.value = {
		top: `${calculateVerticalPosition(triggerRect, dropdownRect, direction, viewport)}px`,
		left: `${calculateHorizontalPosition(triggerRect, dropdownRect, viewport)}px`,
		width: resolveDropdownWidth(triggerRect.width),
		minWidth: resolveCssSize(props.dropdownMinWidth) ?? '0px',
	}
}

function determineOpenDirection(
	triggerRect: DOMRect,
	dropdownRect: { width: number; height: number },
	viewport: ViewportRect,
): 'up' | 'down' {
	if (props.forceDirection) {
		return props.forceDirection
	}

	const triggerTop = triggerRect.top + viewport.offsetTop
	const triggerBottom = triggerRect.bottom + viewport.offsetTop
	const viewportTop = viewport.offsetTop
	const viewportBottom = viewport.offsetTop + viewport.height
	const hasSpaceBelow =
		triggerBottom + dropdownRect.height + DROPDOWN_GAP + DROPDOWN_VIEWPORT_MARGIN <= viewportBottom
	const hasSpaceAbove =
		triggerTop - dropdownRect.height - DROPDOWN_GAP - DROPDOWN_VIEWPORT_MARGIN > viewportTop

	return !hasSpaceBelow && hasSpaceAbove ? 'up' : 'down'
}

function calculateVerticalPosition(
	triggerRect: DOMRect,
	dropdownRect: { width: number; height: number },
	direction: 'up' | 'down',
	viewport: ViewportRect,
): number {
	const top =
		direction === 'up'
			? triggerRect.top - dropdownRect.height - DROPDOWN_GAP
			: triggerRect.bottom + DROPDOWN_GAP

	return top + viewport.offsetTop
}

function calculateHorizontalPosition(
	triggerRect: DOMRect,
	dropdownRect: { width: number; height: number },
	viewport: ViewportRect,
): number {
	const minLeft = viewport.offsetLeft + DROPDOWN_VIEWPORT_MARGIN
	const maxRight = viewport.offsetLeft + viewport.width - DROPDOWN_VIEWPORT_MARGIN
	const left =
		(props.dropdownAlign === 'right' ? triggerRect.right - dropdownRect.width : triggerRect.left) +
		viewport.offsetLeft

	return Math.max(minLeft, Math.min(left, maxRight - dropdownRect.width))
}

function getViewportRect(): ViewportRect {
	const dropdownWindow = getDropdownWindow()
	const visualViewport = dropdownWindow.visualViewport

	return {
		width: visualViewport?.width ?? dropdownWindow.innerWidth,
		height: visualViewport?.height ?? dropdownWindow.innerHeight,
		offsetTop: visualViewport?.offsetTop ?? 0,
		offsetLeft: visualViewport?.offsetLeft ?? 0,
	}
}

function getTriggerRect(el: HTMLElement): DOMRect {
	const rect = el.getBoundingClientRect()
	const transform = getDropdownWindow().getComputedStyle(el).transform
	if (!transform || transform === 'none') return rect

	const matrix = new DOMMatrixReadOnly(transform)
	const scaleX = Math.hypot(matrix.a, matrix.b) || 1
	const scaleY = Math.hypot(matrix.c, matrix.d) || 1
	if (Math.abs(scaleX - 1) < 0.001 && Math.abs(scaleY - 1) < 0.001) return rect

	const width = rect.width / scaleX
	const height = rect.height / scaleY
	return new DOMRect(
		rect.left + (rect.width - width) / 2,
		rect.top + (rect.height - height) / 2,
		width,
		height,
	)
}

function resolveDropdownWidth(triggerWidth: number): string {
	if (props.dropdownWidth === undefined) return `${triggerWidth}px`
	if (typeof props.dropdownWidth === 'number') return `${props.dropdownWidth}px`
	return props.dropdownWidth
}

function resolveCssSize(size: string | number | undefined): string | undefined {
	if (size === undefined) return undefined
	if (typeof size === 'number') return `${size}px`
	return size
}

async function updateDropdownPosition() {
	if (!effectiveTriggerEl.value || !dropdownRef.value) return

	await nextTick()
	if (!isOpen.value || !effectiveTriggerEl.value || !dropdownRef.value) return

	const trigger = effectiveTriggerEl.value
	let triggerRect = getTriggerRect(trigger)
	const width = resolveDropdownWidth(triggerRect.width)
	const minWidth = resolveCssSize(props.dropdownMinWidth) ?? '0px'

	dropdownStyle.value = {
		...dropdownStyle.value,
		width,
		minWidth,
	}

	await nextTick()
	if (!isOpen.value || !dropdownRef.value) return

	triggerRect = getTriggerRect(trigger)
	const dropdownRect = {
		width: dropdownRef.value.offsetWidth,
		height: dropdownRef.value.offsetHeight,
	}
	const viewport = getViewportRect()

	const direction = determineOpenDirection(triggerRect, dropdownRect, viewport)
	const top = calculateVerticalPosition(triggerRect, dropdownRect, direction, viewport)
	const left = calculateHorizontalPosition(triggerRect, dropdownRect, viewport)

	dropdownStyle.value = {
		top: `${top}px`,
		left: `${left}px`,
		width,
		minWidth,
	}

	openDirection.value = direction
}

async function initializeOptionsOverlayScrollbars() {
	await nextTick()

	if (!isOpen.value || filteredOptions.value.length === 0) {
		destroyOptionsOverlayScrollbars()
		return
	}

	if (!optionsScrollbarRef.value || !optionsContainerRef.value || !optionsListRef.value) {
		return
	}

	if (optionsOverlayScrollbars.value) {
		optionsOverlayScrollbars.value.update(true)
		return
	}

	optionsOverlayScrollbars.value = OverlayScrollbars(
		{
			target: optionsScrollbarRef.value,
			elements: {
				viewport: optionsContainerRef.value,
				content: optionsListRef.value,
			},
		},
		OPTIONS_OVERLAY_SCROLLBARS_OPTIONS,
	)
}

function updateOptionsOverlayScrollbars() {
	nextTick(() => {
		optionsOverlayScrollbars.value?.update(true)
	})
}

function destroyOptionsOverlayScrollbars() {
	optionsOverlayScrollbars.value?.destroy()
	optionsOverlayScrollbars.value = null
}

async function openDropdown() {
	if (props.disabled || isOpen.value || !hasMinimumSearchLength.value || !hasDropdownContent.value)
		return

	dropdownDocument.value = containerRef.value?.ownerDocument ?? document
	dismissTooltip()
	previewOpenDirection()
	isOpen.value = true
	emit('open')

	await nextTick()
	await initializeOptionsOverlayScrollbars()
	if (!isOpen.value) return
	await updateDropdownPosition()
	if (!isOpen.value) return
	startPositionTracking()
	setInitialFocus()
}

function closeDropdown(restoreFocus = true) {
	if (!isOpen.value) return

	stopPositionTracking()
	destroyOptionsOverlayScrollbars()
	isOpen.value = false
	userHasTyped.value = false
	focusedIndex.value = -1
	emit('close')

	if (!props.searchable && restoreFocus) {
		nextTick(() => {
			effectiveTriggerEl.value?.focus({ preventScroll: true })
		})
	}
}

function handleTriggerClick(event: MouseEvent) {
	// Ignore synthetic clicks generated by keyboard (Enter/Space on role="button")
	// since handleTriggerKeydown already handles keyboard interaction
	if (event.detail === 0) return

	if (isOpen.value) {
		closeDropdown()
	} else {
		openDropdown()
	}
}

function handleOptionClick(option: ComboboxOption<T>, index: number) {
	if (option.disabled || option.type === 'divider') return
	const isSelected = props.listbox && option.value === props.modelValue
	if (isSelected) {
		focusedIndex.value = index
		if (option.type !== 'link') closeDropdown()
		return
	}

	focusedIndex.value = index

	if (option.action) {
		option.action()
	}

	if (props.listbox && option.value !== undefined) {
		emit('update:modelValue', option.value)
	}

	emit('select', option)

	if (option.type !== 'link' && props.closeOnSelect) {
		if (props.searchable) {
			searchQuery.value = props.syncWithSelection ? option.label : ''
		}
		closeDropdown()
	}
}

function handleOptionMouseEnter(option: ComboboxOption<T>, index: number) {
	if (option.disabled) return
	focusedIndex.value = index
	emit('option-hover', option)
}

function findNextFocusableOption(currentIndex: number, direction: 'next' | 'previous'): number {
	const length = filteredOptions.value.length
	if (length === 0) return -1

	let index = currentIndex

	for (let i = 0; i < length; i++) {
		index = direction === 'next' ? (index + 1) % length : (index - 1 + length) % length
		const option = filteredOptions.value[index]

		if (!isDivider(option) && !option.disabled) {
			return index
		}
	}

	return -1
}

function focusOption(index: number) {
	if (index < 0 || index >= filteredOptions.value.length) return

	const option = filteredOptions.value[index]
	if (isDivider(option) || option.disabled) return

	focusedIndex.value = index
	scrollOptionIntoView(index, 'nearest')
}

function focusNextOption() {
	const nextIndex = findNextFocusableOption(focusedIndex.value, 'next')
	focusOption(nextIndex)
}

function focusPreviousOption() {
	const prevIndex = findNextFocusableOption(focusedIndex.value, 'previous')
	focusOption(prevIndex)
}

function handleTriggerKeydown(event: KeyboardEvent) {
	if (isOpen.value) {
		handleDropdownKeydown(event)
		return
	}
	switch (event.key) {
		case 'Enter':
		case ' ':
		case 'ArrowDown':
		case 'ArrowUp':
			event.preventDefault()
			openDropdown()
			break
	}
}

function handleDropdownKeydown(event: KeyboardEvent) {
	switch (event.key) {
		case 'Escape':
			event.preventDefault()
			closeDropdown()
			break
		case 'ArrowDown':
			event.preventDefault()
			focusNextOption()
			break
		case 'ArrowUp':
			event.preventDefault()
			focusPreviousOption()
			break
		case 'Enter':
		case ' ':
			event.preventDefault()
			if (focusedIndex.value >= 0) {
				const option = filteredOptions.value[focusedIndex.value]
				if (!isDivider(option)) {
					handleOptionClick(option, focusedIndex.value)
				}
			}
			break
		case 'Tab':
			event.preventDefault()
			if (event.shiftKey) {
				focusPreviousOption()
			} else {
				focusNextOption()
			}
			break
	}
}

function handleSearchKeydown(event: KeyboardEvent) {
	if (event.key === 'Escape') {
		if (!isOpen.value) return
		event.preventDefault()
		closeDropdown()
	} else if (event.key === 'ArrowDown') {
		event.preventDefault()
		if (!isOpen.value) {
			openDropdown()
		}
		focusNextOption()
	} else if (event.key === 'ArrowUp') {
		event.preventDefault()
		if (!isOpen.value) {
			openDropdown()
		}
		focusPreviousOption()
	} else if (event.key === 'Enter') {
		event.preventDefault()
		if (focusedIndex.value >= 0) {
			const option = filteredOptions.value[focusedIndex.value]
			if (option && !isDivider(option)) {
				handleOptionClick(option, focusedIndex.value)
			}
		}
	} else if (event.key === 'Tab' && isOpen.value) {
		event.preventDefault()
		if (event.shiftKey) {
			focusPreviousOption()
		} else {
			focusNextOption()
		}
	}
}

function handleSearchInput() {
	userHasTyped.value = true
	emit('searchInput', searchQuery.value)
	if (!hasMinimumSearchLength.value) {
		closeDropdown()
		return
	}
	if (!isOpen.value) {
		openDropdown()
	}
}

function handleSearchClear() {
	userHasTyped.value = true
	emit('searchInput', searchQuery.value)
	closeDropdown()
}

function handleSearchFocus(event: FocusEvent) {
	const target = event.target
	if (props.selectSearchTextOnFocus && target instanceof HTMLInputElement) {
		getDropdownWindow().setTimeout(() => {
			if (target.ownerDocument.activeElement === target) {
				target.select()
			}
		})
	}

	if (!isOpen.value) {
		openDropdown()
	}
}

function handleSearchFocusout(event: FocusEvent) {
	const nextTarget = event.relatedTarget
	if (nextTarget instanceof Node && containerRef.value?.contains(nextTarget)) return
	if (nextTarget instanceof Node && dropdownRef.value?.contains(nextTarget)) return

	emit('searchBlur', searchQuery.value)
	if (props.searchValue !== undefined) {
		searchQuery.value = props.searchValue
	}
	closeDropdown()
}

function handleSearchClick() {
	if (!isOpen.value) {
		openDropdown()
	}
}

function handleSearchChevronClick() {
	if (props.disabled) return

	const wasOpen = isOpen.value
	searchTriggerRef.value?.focus()
	if (wasOpen) {
		closeDropdown()
	} else {
		openDropdown()
	}
}

function handleWindowResize() {
	if (isOpen.value) {
		scheduleDropdownPositionUpdate()
	}
}

function scheduleDropdownPositionUpdate() {
	if (rafId.value !== null) return

	rafId.value = getDropdownWindow().requestAnimationFrame(() => {
		rafId.value = null
		updateDropdownPosition()
	})
}

function handleViewportChange() {
	if (isOpen.value) {
		scheduleDropdownPositionUpdate()
	}
}

function startPositionTracking() {
	stopPositionTracking()
	listenerWindow = getDropdownWindow()
	listenerWindow.addEventListener('resize', handleWindowResize)
	listenerWindow.addEventListener('scroll', handleViewportChange, true)
	listenerWindow.addEventListener('beforeunload', handleWindowClose)
	listenerWindow.visualViewport?.addEventListener('scroll', handleViewportChange)
	listenerWindow.visualViewport?.addEventListener('resize', handleViewportChange)
	stopOutsideClick = onClickOutside(
		dropdownRef,
		(event) => {
			if (containerRef.value && event.composedPath().includes(containerRef.value)) return
			closeDropdown(false)
		},
		{
			window: listenerWindow,
			ignore: outsideClickIgnoreTargets,
		},
	)
}

function stopPositionTracking() {
	listenerWindow?.removeEventListener('resize', handleWindowResize)
	listenerWindow?.removeEventListener('scroll', handleViewportChange, true)
	listenerWindow?.removeEventListener('beforeunload', handleWindowClose)
	listenerWindow?.visualViewport?.removeEventListener('scroll', handleViewportChange)
	listenerWindow?.visualViewport?.removeEventListener('resize', handleViewportChange)
	stopOutsideClick?.()
	stopOutsideClick = undefined

	if (rafId.value !== null) {
		getDropdownWindow().cancelAnimationFrame(rafId.value)
		rafId.value = null
	}
	listenerWindow = undefined
}

function handleWindowClose() {
	closeDropdown(false)
}

const isClient = ref(false)

onMounted(() => {
	isClient.value = true
})

onUnmounted(() => {
	stopPositionTracking()
	destroyOptionsOverlayScrollbars()
})

watch(filteredOptions, () => {
	if (focusedIndex.value >= filteredOptions.value.length) {
		focusedIndex.value = filteredOptions.value.length - 1
	}
	if (isOpen.value) {
		updateDropdownPosition()
		if (filteredOptions.value.length > 0) {
			initializeOptionsOverlayScrollbars()
		} else {
			destroyOptionsOverlayScrollbars()
		}
	}
})

watch(hasDropdownContent, (value) => {
	if (!value && isOpen.value) {
		closeDropdown()
	}
})

watch(hasMinimumSearchLength, (canOpen) => {
	if (!canOpen) {
		closeDropdown()
	}
})

watch(
	[() => props.modelValue, () => props.options, () => props.searchOptions],
	() => {
		if (props.searchable && props.syncWithSelection && !isOpen.value && !userHasTyped.value) {
			searchQuery.value = selectedOption.value?.label ?? ''
		}
		if (isOpen.value) {
			updateOptionsOverlayScrollbars()
		}
	},
	{ immediate: true },
)

watch(
	() => props.dropdownAlign,
	() => {
		if (isOpen.value) void updateDropdownPosition()
	},
)

watch(
	() => props.maxHeight,
	() => {
		if (isOpen.value) {
			updateOptionsOverlayScrollbars()
		}
	},
)
</script>

<style scoped>
.combobox-options-scrollbar :deep(.os-theme-modrinth) {
	--os-size: 8px;
	--os-padding-perpendicular: 0px;
	--os-padding-axis: 0px;
	--os-track-bg: transparent;
	--os-track-bg-hover: transparent;
	--os-track-bg-active: transparent;
	--os-handle-border-radius: 9999px;
	--os-handle-border: 2px solid var(--color-surface-4);
	--os-handle-border-hover: 2px solid var(--color-surface-4);
	--os-handle-border-active: 2px solid var(--color-surface-4);
	--os-handle-bg: var(--color-scrollbar, var(--color-surface-5));
	--os-handle-bg-hover: var(--color-scrollbar, var(--color-surface-5));
	--os-handle-bg-active: var(--color-scrollbar, var(--color-surface-5));
}
</style>
