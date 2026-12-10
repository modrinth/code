<script lang="ts">
import type { ProjectFlag } from '@modrinth/api-client'

/** A flag's evidence, without the issues it applies, which are displayed separately. */
export function flagEvidence<T extends ProjectFlag>(flag: T): Omit<T, 'apply_issues'> {
	const { apply_issues: _applyIssues, ...evidence } = flag
	return evidence
}
</script>

<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'

import { issueTargetLabels } from '~/providers/project-review/review-target-labels'

defineProps<{ issues: Labrinth.Threads.v3.NewThreadIssue[] }>()
</script>

<template>
	<section class="flex min-w-0 flex-col gap-2" aria-label="Applied issues">
		<h4 class="m-0 text-sm font-semibold text-contrast">Applied issues ({{ issues.length }})</h4>
		<p class="m-0 text-sm text-secondary">
			Added to the project's thread when this flag withholds or rejects the project.
		</p>
		<article
			v-for="(issue, index) in issues"
			:key="index"
			class="flex min-w-0 flex-col gap-1 rounded-lg bg-surface-2 p-3 text-sm"
		>
			<p v-if="issue.why.title" class="m-0 font-semibold text-contrast">{{ issue.why.title }}</p>
			<p v-if="issue.why.message" class="m-0 whitespace-pre-wrap break-words">
				{{ issue.why.message }}
			</p>
			<ul class="m-0 flex flex-wrap gap-1 p-0">
				<li
					v-for="(facet, facetIndex) in issue.facets"
					:key="facetIndex"
					class="list-none rounded-full bg-surface-4 px-2 py-0.5 text-xs font-semibold"
				>
					{{ issueTargetLabels[facet.what.type] ?? facet.what.type }}
				</li>
			</ul>
			<details>
				<summary class="cursor-pointer text-secondary">Issue JSON</summary>
				<pre class="m-0 overflow-auto whitespace-pre-wrap break-words font-mono text-xs">{{
					JSON.stringify(issue, null, 2)
				}}</pre>
			</details>
		</article>
	</section>
</template>
