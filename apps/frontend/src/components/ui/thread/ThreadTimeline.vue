<template>
	<template v-for="entry in entries" :key="entry.id">
		<ThreadMessage
			v-if="entry.type === 'message'"
			:message="entry.message"
			:review-issue-count="reviewIssueCounts.get(entry.message) ?? 0"
			:project-owner-id="projectOwnerId ?? undefined"
			:members="members"
			:auth="auth"
			:report="report ?? undefined"
			:raised="raised"
			:image-previews="imagePreviews"
			:class="compact ? compactMessageClass : undefined"
			@update-thread="emit('update-thread')"
			@open-image="emit('open-image', $event)"
		/>
		<ThreadIssueHistory
			v-else
			:entry="entry"
			:raised="raised"
			:author="entry.authorId ? members[entry.authorId] : undefined"
			:class="compact ? compactMessageClass : undefined"
			@update-thread="emit('update-thread')"
		/>
	</template>
</template>

<script setup lang="ts" generic="T extends { id?: string | null; created: string }">
import type { Labrinth } from '@modrinth/api-client'
import { computed } from 'vue'

import { isStaff } from '~/helpers/users.js'

import ThreadIssueHistory from './ThreadIssueHistory.vue'
import ThreadMessage from './ThreadMessage.vue'
import { buildThreadTimeline, countThreadReviewIssues } from './timeline-utils'

const props = withDefaults(
	defineProps<{
		projectOwnerId?: string | null
		messages: readonly T[]
		issues?: readonly Labrinth.Threads.v3.ThreadIssue[]
		members: Record<string, { username: string; avatar_url?: string | null; role?: string }>
		auth: { user?: { role: string } | null }
		report?: object | null
		raised?: boolean
		imagePreviews?: boolean
		compact?: boolean
	}>(),
	{ issues: () => [], report: null, raised: false, imagePreviews: false, compact: false },
)

const emit = defineEmits<{
	'update-thread': []
	'open-image': [image: { src: string; alt: string; element: HTMLImageElement }]
}>()

const compactMessageClass = String.raw`shrink-0 !px-2 !py-2 !text-xs [&_.message\_\_date]:!text-xs`

const entries = computed(() =>
	buildThreadTimeline(props.messages, props.issues, !!isStaff(props.auth.user)),
)
const reviewIssueCounts = computed(() => countThreadReviewIssues(props.messages, props.issues))
</script>
