<script setup lang="ts">
import type { Archon } from '@modrinth/api-client'

import ScrollFade from '../../base/ScrollFade.vue'
import BackupItem from './BackupItem.vue'

defineProps<{
	backups: Archon.BackupsQueue.v1.BackupQueueBackup[]
	label: string
}>()
</script>

<template>
	<div class="flex min-w-0 flex-col gap-2">
		<span class="font-semibold text-contrast">{{ label }}</span>
		<ScrollFade class="flex max-h-[240px] flex-col gap-2" size="0.5rem">
			<BackupItem v-for="backup in backups" :key="backup.id" class="shadow-none" :backup="backup" />
		</ScrollFade>
	</div>
</template>
