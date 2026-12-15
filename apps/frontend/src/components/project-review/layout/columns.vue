<template>
	<SplitviewVue
		class="project-review-columns"
		:orientation="Orientation.HORIZONTAL"
		:proportional-layout="false"
		:components="{ ProjectReviewCenter, ProjectReviewPanel }"
		@ready="onColumnsReady"
	/>
</template>

<script setup lang="ts">
import { Orientation, SplitviewVue } from 'dockview-vue'

import ProjectReviewCenter from './center.vue'
import { injectProjectReviewContext } from './context'
import ProjectReviewPanel from './panel.vue'

const { onColumnsReady } = injectProjectReviewContext()
</script>
