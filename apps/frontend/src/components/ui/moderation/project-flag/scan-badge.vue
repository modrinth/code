<template>
	<TagItem v-tooltip="tooltip" tabindex="0">
		<template v-if="typeof run.status === 'object'">
			<CircleAlertIcon v-if="numWorkers === 0" class="text-orange" aria-hidden="true" />
			<LoaderCircleIcon v-else class="animate-spin" aria-hidden="true" />
			{{ canceling ? 'Canceling…' : `${progress}% processed` }}
		</template>
		<template v-else>{{ formatRunStatus(run.status) }}</template>
	</TagItem>
</template>

<script setup lang="ts">
import type { ProjectFlagRun } from '@modrinth/api-client'
import { CircleAlertIcon, LoaderCircleIcon } from '@modrinth/assets'
import { TagItem } from '@modrinth/ui'

import { formatDuration, formatRunStatus } from './run-format'

const props = defineProps<{
	run: Pick<
		ProjectFlagRun,
		'status' | 'started_at' | 'completed_at' | 'total_projects' | 'num_scanned'
	>
	numWorkers?: number
	checks?: { completed: number; total: number }
	canceling?: boolean
}>()

const progress = computed(() => {
	const completed = props.checks?.completed ?? props.run.num_scanned
	const total = props.checks?.total ?? props.run.total_projects
	return total === 0 ? 0 : Math.min(100, Math.floor((completed / total) * 100))
})
const tooltip = computed(() => {
	const { run, numWorkers, checks, canceling } = props
	const scanned = run.num_scanned.toLocaleString('en-US')
	const total = run.total_projects.toLocaleString('en-US')
	const progress = `${scanned}/${total} projects processed`
	if (typeof run.status === 'string') {
		return run.completed_at
			? `${progress} in ${formatDuration(run.started_at, run.completed_at, true)}`
			: progress
	}
	if (checks) {
		const status = canceling ? 'Canceling…' : formatRunStatus(run.status)
		const checked = checks.completed.toLocaleString('en-US')
		const totalChecks = checks.total.toLocaleString('en-US')
		return `${progress} · ${status} · ${checked}/${totalChecks} rule checks processed`
	}
	const workers =
		numWorkers === undefined
			? 'Worker count unavailable'
			: `${numWorkers.toLocaleString('en-US')} ${numWorkers === 1 ? 'worker' : 'workers'} recently polled`
	return `${progress} · ${formatRunStatus(run.status)} · ${workers}`
})
</script>
