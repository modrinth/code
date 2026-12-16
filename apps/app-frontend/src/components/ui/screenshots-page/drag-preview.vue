<script setup lang="ts">
import { DragPreviewStack } from '@modrinth/ui'

import { useImageThumbnail } from '@/composables/use-image-thumbnail'
import type { InstanceScreenshot } from '@/helpers/instance'

const props = withDefaults(
	defineProps<{
		screenshot: InstanceScreenshot
		count?: number
	}>(),
	{
		count: 1,
	},
)

const thumbnail = useImageThumbnail(
	() => props.screenshot.path,
	512,
	() => props.screenshot.modified_at,
)
</script>

<template>
	<DragPreviewStack :count="count" rounded="rounded-xl" class="w-full">
		<div
			class="card-surface relative aspect-video w-full overflow-hidden rounded-xl border-surface-5 bg-surface-2 opacity-90 shadow-lg"
		>
			<img :src="thumbnail" alt="" class="h-full w-full object-cover" />
		</div>
	</DragPreviewStack>
</template>
