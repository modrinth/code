<template>
	<button
		type="button"
		class="flex w-full cursor-pointer items-center justify-center gap-1.5 border-0 border-t border-solid border-surface-5 bg-transparent py-3 text-center text-sm font-semibold text-secondary transition-colors hover:text-contrast"
		:disabled="disabled"
		@mousedown.prevent
		@click="showAll = !showAll"
	>
		<EyeOffIcon v-if="showAll" class="size-4" aria-hidden="true" />
		<EyeIcon v-else class="size-4" aria-hidden="true" />
		{{
			formatMessage(
				showAll ? commonMessages.hideSnapshotsButton : commonMessages.showAllVersionsButton,
			)
		}}
	</button>
</template>

<script setup lang="ts">
import { EyeIcon, EyeOffIcon } from '@modrinth/assets'

import { useVIntl } from '../../composables/i18n'
import { commonMessages } from '../../utils/common-messages'

defineProps<{
	disabled?: boolean
}>()

const showAll = defineModel<boolean>({ required: true })

const { formatMessage } = useVIntl()
</script>
