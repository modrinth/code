<script setup lang="ts">
import { RefreshCwIcon, SquarePlusIcon } from '@modrinth/assets'
import {
	Button,
	commonMessages,
	defineMessages,
	groupingMessages,
	GroupMenu,
	type GroupOption,
	ListToolbar,
	type SortField,
	SortMenu,
	type SortMode,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

import type { ScreenshotGroupBy, ScreenshotSortField } from './types'

const props = defineProps<{
	refreshing: boolean
	heading?: string
	screenshotCount: number
	showInstanceGrouping: boolean
}>()

const search = defineModel<string>('search', { required: true })
const sort = defineModel<SortMode<ScreenshotSortField>>('sort', { required: true })
const group = defineModel<ScreenshotGroupBy>('group', { required: true })

const emit = defineEmits<{
	newGroup: []
	refresh: []
}>()

const { formatMessage } = useVIntl()
const messages = defineMessages({
	searchLabel: { id: 'app.screenshots.search.label', defaultMessage: 'Search screenshots' },
	searchPlaceholder: {
		id: 'app.screenshots.search.placeholder',
		defaultMessage: 'Search {count, plural, one {# screenshot} other {# screenshots}}...',
	},
	sortDate: { id: 'app.screenshots.sort.date', defaultMessage: 'Date taken' },
	sortName: { id: 'app.screenshots.sort.name', defaultMessage: 'Name' },
	groupCustom: { id: 'app.screenshots.group.custom', defaultMessage: 'Custom group' },
	groupInstance: { id: 'app.screenshots.group.instance', defaultMessage: 'Instance' },
	groupDate: { id: 'app.screenshots.group.date', defaultMessage: 'Date' },
})

const groupLabels = {
	none: groupingMessages.noGrouping,
	custom: messages.groupCustom,
	instance: messages.groupInstance,
	date: messages.groupDate,
} satisfies Record<ScreenshotGroupBy, (typeof messages)[keyof typeof messages]>

const sortFields = computed<SortField<ScreenshotSortField>[]>(() => [
	{ value: 'date', label: formatMessage(messages.sortDate), kind: 'date' },
	{ value: 'name', label: formatMessage(messages.sortName), kind: 'alphabetical' },
])

const groupOptions = computed<GroupOption<ScreenshotGroupBy>[]>(() =>
	(Object.keys(groupLabels) as ScreenshotGroupBy[])
		.filter((option) => option !== 'instance' || props.showInstanceGrouping)
		.map((option) => ({ value: option, label: formatMessage(groupLabels[option]) })),
)

const searchPlaceholder = computed(() =>
	formatMessage(messages.searchPlaceholder, { count: props.screenshotCount }),
)
</script>

<template>
	<div class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h1 v-if="heading" class="m-0 text-2xl font-semibold text-contrast">
				{{ heading }}
			</h1>
			<Button
				type="outlined"
				size="lg"
				class="ml-auto"
				:class="{ '-my-1': heading }"
				@click="emit('newGroup')"
			>
				<SquarePlusIcon aria-hidden="true" />
				{{ formatMessage(groupingMessages.newGroup) }}
			</Button>
		</div>
		<ListToolbar
			v-model:search="search"
			:search-label="formatMessage(messages.searchLabel)"
			:search-placeholder="searchPlaceholder"
		>
			<template #controls>
				<Button type="quiet" :disabled="refreshing" @click="emit('refresh')">
					<RefreshCwIcon :class="refreshing ? 'animate-spin' : ''" />
					{{ formatMessage(commonMessages.refreshButton) }}
				</Button>
				<SortMenu v-model="sort" :fields="sortFields" />
				<GroupMenu v-model="group" :options="groupOptions" />
			</template>
		</ListToolbar>
	</div>
</template>
