<script setup lang="ts">
import { OrganizationIcon } from '@modrinth/assets'
import { Avatar, ButtonLink, useVIntl } from '@modrinth/ui'

import { projectCreatorMessages } from './messages'
import type { ProjectCreatorOrganization } from './types'

defineProps<{
	organization: ProjectCreatorOrganization
	link: string
}>()

const { formatMessage } = useVIntl()
</script>

<template>
	<div
		role="dialog"
		:aria-label="
			formatMessage(projectCreatorMessages.organizationCardLabel, { name: organization.name })
		"
		class="p-4"
	>
		<div class="flex items-center gap-3">
			<Avatar :src="organization.icon_url" :alt="organization.name" size="44px" />
			<div class="flex min-w-0 flex-col">
				<span class="truncate text-lg font-bold leading-tight text-contrast">
					{{ organization.name }}
				</span>
				<span class="flex items-center gap-1 text-secondary">
					<OrganizationIcon class="size-4 shrink-0" aria-hidden="true" />
					{{ formatMessage(projectCreatorMessages.organization) }}
				</span>
			</div>
		</div>
		<p
			v-if="organization.description"
			class="m-0 mt-3 whitespace-pre-line break-words text-primary"
		>
			{{ organization.description }}
		</p>
		<ButtonLink :href="link" target="_blank" type="colored" color="brand" class="mt-4 w-full">
			<OrganizationIcon />
			{{ formatMessage(projectCreatorMessages.viewOrganization) }}
		</ButtonLink>
	</div>
</template>
