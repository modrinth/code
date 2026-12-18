<script setup lang="ts">
import { nextTick, useSlots, useTemplateRef, watch } from 'vue'

import PhotosensitivityWarningModal from '#ui/components/modal/PhotosensitivityWarningModal.vue'
import { useVIntl } from '#ui/composables/i18n'
import { useAdvancedPrefs } from '#ui/utils/advanced-filter-preferences'
import { commonMessages } from '#ui/utils/common-messages'

import BrowseToolbar from './components/BrowseToolbar.vue'
import BrowseResults from './components/results/index.vue'
import SelectedProjectsFloatingBar from './components/SelectedProjectsFloatingBar.vue'
import { useBrowseFilterManager } from './composables/use-browse-filter-manager'
import { provideBrowseFilters } from './providers/browse-filters'
import { injectBrowseManager } from './providers/browse-manager'

const PHOTOSENSITIVITY_FILTER_OPTION = 'epilepsy_triggers'

const props = withDefaults(
	defineProps<{
		dense?: boolean
		stacked?: boolean
		sidebarSide?: 'left' | 'right'
		sidebarTo?: string
	}>(),
	{
		sidebarSide: 'left',
		sidebarTo: undefined,
	},
)

defineOptions({ inheritAttrs: false })

const slots = useSlots()
const ctx = injectBrowseManager()
const { formatMessage } = useVIntl()
const advancedPrefs = useAdvancedPrefs()

provideBrowseFilters(useBrowseFilterManager(ctx))

const photosensitivityWarningModal = useTemplateRef('photosensitivityWarningModal')

watch(
	() => ({
		selected: ctx.view.filters.value.some(
			(filter) => filter.type === 'advanced' && filter.option === PHOTOSENSITIVITY_FILTER_OPTION,
		),
		saved: advancedPrefs.value.includes(PHOTOSENSITIVITY_FILTER_OPTION),
	}),
	(current, previous) => {
		if (!previous) return
		const newlySelected = current.selected && !previous.selected
		const dismissed = ctx.preferences?.dismissedPhotosensitivityWarning.value
		if (newlySelected && !previous.saved && !dismissed) {
			void nextTick(() => photosensitivityWarningModal.value?.show())
		}
	},
)

function onPhotosensitivityWarningDismiss(dontShowAgain: boolean) {
	if (dontShowAgain && ctx.preferences) {
		ctx.preferences.dismissedPhotosensitivityWarning.value = true
	}
}

function hasInlineSidebar() {
	return !!slots.sidebar && !props.sidebarTo
}
</script>

<template>
	<div
		v-bind="$attrs"
		class="grid min-w-0 gap-3 transition-[grid-template-columns] duration-200 ease-in-out motion-reduce:transition-none"
		:class="
			hasInlineSidebar() &&
			(sidebarSide === 'right'
				? 'lg:grid-cols-[minmax(0,1fr)_var(--browse-sidebar-width,18.75rem)]'
				: 'lg:grid-cols-[var(--browse-sidebar-width,18.75rem)_minmax(0,1fr)]')
		"
	>
		<section
			class="flex min-w-0 flex-col gap-2"
			:class="hasInlineSidebar() && (sidebarSide === 'right' ? 'lg:order-1' : 'lg:order-2')"
		>
			<SelectedProjectsFloatingBar v-if="ctx.selection" :selection="ctx.selection" />
			<BrowseToolbar :stacked="stacked" />
			<BrowseResults :dense="dense" />
			<slot name="after" />
		</section>
		<aside
			v-if="hasInlineSidebar()"
			class="min-w-0"
			:class="sidebarSide === 'right' ? 'lg:order-2' : 'lg:order-1'"
			:aria-label="formatMessage(commonMessages.filtersLabel)"
		>
			<slot name="sidebar" />
		</aside>
		<Teleport v-else-if="$slots.sidebar && sidebarTo" :to="sidebarTo">
			<slot name="sidebar" />
		</Teleport>
	</div>
	<PhotosensitivityWarningModal
		ref="photosensitivityWarningModal"
		@dismiss="onPhotosensitivityWarningDismiss"
	/>
</template>
