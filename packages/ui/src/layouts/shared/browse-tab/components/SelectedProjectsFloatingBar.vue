<template>
	<FloatingActionBar
		:shown="shown"
		:aria-label="formatMessage(messages.ariaLabel)"
		hide-when-modal-open
		:selected-count="selectedCount"
		:selected-label="selectedCountText"
		:clear-disabled="isInstallingSelected"
		@clear="clearSelected"
	>
		<template #selection-prefix>
			<AvatarStack :items="selectedProjects" />
		</template>

		<div class="ml-auto shrink-0">
			<Button
				type="colored"
				color="green"
				native-type="button"
				:disabled="isInstallingSelected"
				@click="installSelected"
			>
				<PlusIcon aria-hidden="true" />
				{{ installButtonText }}
			</Button>
		</div>
	</FloatingActionBar>
</template>

<script setup lang="ts">
import { PlusIcon } from '@modrinth/assets'
import { computed } from 'vue'

import AvatarStack from '#ui/components/base/AvatarStack.vue'
import { Button } from '#ui/components/base/buttons'
import FloatingActionBar from '#ui/components/base/FloatingActionBar.vue'
import { defineMessages, useVIntl } from '#ui/composables/i18n'

import type { BrowseSelection } from '../types'

const { formatMessage } = useVIntl()

const messages = defineMessages({
	ariaLabel: {
		id: 'browse.selected-projects-floating-bar.aria-label',
		defaultMessage: 'Selected projects',
	},
	selectedCount: {
		id: 'browse.selected-projects-floating-bar.selected-count',
		defaultMessage: '{count, plural, one {# project selected} other {# projects selected}}',
	},
	installButton: {
		id: 'browse.selected-projects-floating-bar.install',
		defaultMessage: 'Install {count, plural, one {# project} other {# projects}}',
	},
})

const props = defineProps<{
	selection: BrowseSelection
}>()

const selectedProjects = computed(() => props.selection.projects.value)
const selectedCount = computed(() => selectedProjects.value.length)
const isInstallingSelected = computed(() => props.selection.installing.value)
const shown = computed(() => selectedCount.value > 0 && !isInstallingSelected.value)
const selectedCountText = computed(() =>
	formatMessage(messages.selectedCount, { count: selectedCount.value }),
)
const installButtonText = computed(() =>
	formatMessage(messages.installButton, { count: selectedCount.value }),
)

function clearSelected() {
	if (isInstallingSelected.value) return
	props.selection.clear()
}

function installSelected() {
	if (isInstallingSelected.value) return
	void props.selection.installAndBack()
}
</script>
