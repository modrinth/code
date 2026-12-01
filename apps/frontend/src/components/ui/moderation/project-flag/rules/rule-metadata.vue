<template>
	<div class="flex flex-wrap items-center gap-1 text-sm text-secondary">
		<RuleTimestamp
			label="Last edited"
			:timestamp="rule.updated_at"
			:user-id="rule.updated_by"
			lazy
		/>
		<BulletDivider aria-hidden="true" />
		<RuleTimestamp label="Created" :timestamp="rule.created_at" :user-id="rule.created_by" lazy />
		<BulletDivider aria-hidden="true" />
		<CopyCode
			v-tooltip="`Rule ID: ${rule.id}`"
			:text="String(rule.id)"
			title=""
			:aria-label="`Copy rule ID ${rule.id}`"
			@click.stop
		/>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagRule } from '@modrinth/api-client'
import { BulletDivider, CopyCode } from '@modrinth/ui'

import RuleTimestamp from './rule-timestamp.vue'

defineProps<{ rule: ProjectFlagRule }>()
</script>
