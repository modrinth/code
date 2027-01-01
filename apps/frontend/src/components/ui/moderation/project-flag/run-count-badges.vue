<template>
	<ScanErrorBadge
		:count="run.num_errors"
		:scanned="hideScanErrorPercentage ? undefined : run.num_scanned"
	/>
	<TagItem v-if="withheld" v-tooltip="withheld.tooltip" style="--_color: var(--color-orange)">
		<EyeOffIcon aria-hidden="true" />
		<span>{{ withheld.label }}</span>
	</TagItem>
	<TagItem v-tooltip="flagged.tooltip" style="--_color: var(--color-purple)">
		<TagCategoryFlagIcon aria-hidden="true" />
		<span aria-hidden="true">{{ flagged.label }}</span>
		<span class="sr-only">{{ flagged.accessibleLabel }}</span>
	</TagItem>
	<TagItem v-tooltip="approvable.tooltip" style="--_color: var(--color-green)">
		<BadgeCheckIcon aria-hidden="true" />
		<span aria-hidden="true">{{ approvable.label }}</span>
		<span class="sr-only">{{ approvable.accessibleLabel }}</span>
	</TagItem>
</template>

<script setup lang="ts">
import type { ProjectFlagRun } from '@modrinth/api-client'
import { BadgeCheckIcon, EyeOffIcon, TagCategoryFlagIcon } from '@modrinth/assets'
import { TagItem } from '@modrinth/ui'

import ScanErrorBadge from './scan-error-badge.vue'

const props = defineProps<{
	run: Pick<ProjectFlagRun, 'num_scanned' | 'num_errors' | 'num_flagged' | 'num_no_flags'>
	hideScanErrorPercentage?: boolean
	approvedCount?: number
	flaggedCount?: number
	withheldCount?: number
}>()

const percentFormatter = new Intl.NumberFormat('en-US', { style: 'percent' })

function formatBadge(count: number, singular: string, plural: string, label = '') {
	const formattedCount = count.toLocaleString('en-US')
	const scanned = props.run.num_scanned
	const percentage = percentFormatter.format(scanned === 0 ? 0 : count / scanned)
	const tooltip = `${formattedCount} ${count === 1 ? singular : plural}`
	return {
		label: `${formattedCount}${label} (${percentage})`,
		tooltip,
		accessibleLabel: `${tooltip} (${percentage})`,
	}
}

const withheld = computed(() => {
	const count = props.withheldCount
	if (count === undefined) return
	return formatBadge(count, 'project would be withheld', 'projects would be withheld', ' withheld')
})
const flagged = computed(() =>
	formatBadge(props.flaggedCount ?? props.run.num_flagged, 'flagged project', 'flagged projects'),
)
const approvable = computed(() =>
	formatBadge(
		props.approvedCount ?? props.run.num_no_flags,
		'approvable project',
		'approvable projects',
	),
)
</script>
