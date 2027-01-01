<script setup lang="ts">
import { Avatar, CopyCode, truncatedTooltip } from '@modrinth/ui'

export type ModerationOwner = {
	kind: 'user' | 'organization'
	id: string
	name: string
	icon_url?: string | null
}

const nameEl = useTemplateRef<HTMLSpanElement>('nameEl')

withDefaults(
	defineProps<{
		owner: ModerationOwner
		/** Shows a button that copies the owner's ID. */
		copyId?: boolean
	}>(),
	{ copyId: true },
)
</script>

<template>
	<div class="flex min-w-0 items-center gap-2">
		<NuxtLink
			:to="`/${owner.kind}/${owner.id}`"
			target="_blank"
			class="flex min-w-0 items-center gap-1 text-sm font-medium text-secondary hover:underline"
		>
			<Avatar
				:src="owner.icon_url"
				:circle="owner.kind === 'user'"
				size="1.5rem"
				no-shadow
				class="shrink-0"
			/>
			<span ref="nameEl" v-tooltip="truncatedTooltip(nameEl, owner.name)" class="truncate">
				{{ owner.name }}
			</span>
		</NuxtLink>
		<ClientOnly v-if="copyId">
			<CopyCode
				v-tooltip="owner.kind === 'organization' ? 'Copy organization ID' : 'Copy user ID'"
				:text="owner.id"
			/>
		</ClientOnly>
	</div>
</template>
