<template>
	<TagItem v-if="run.num_errors > 0" v-tooltip="errors.tooltip" style="--_color: var(--color-red)">
		<XCircleIcon aria-hidden="true" />
		<span aria-hidden="true">{{ errors.label }}</span>
		<span class="sr-only">{{ errors.accessibleLabel }}</span>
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
import { BadgeCheckIcon, TagCategoryFlagIcon, XCircleIcon } from '@modrinth/assets'
import { TagItem } from '@modrinth/ui'

const props = defineProps<{
	run: Pick<ProjectFlagRun, 'num_scanned' | 'num_errors' | 'num_flagged' | 'num_no_flags'>
	approvedCount?: number
	flaggedCount?: number
}>()

const percentFormatter = new Intl.NumberFormat('en-US', { style: 'percent' })

function formatBadge(count: number, singular: string, plural: string) {
	const formattedCount = count.toLocaleString('en-US')
	const scanned = props.run.num_scanned
	const percentage = percentFormatter.format(scanned === 0 ? 0 : count / scanned)
	const tooltip = `${formattedCount} ${count === 1 ? singular : plural}`
	return {
		label: `${formattedCount} (${percentage})`,
		tooltip,
		accessibleLabel: `${tooltip} (${percentage})`,
	}
}

const errors = computed(() =>
	formatBadge(props.run.num_errors, 'project with scan errors', 'projects with scan errors'),
)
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
