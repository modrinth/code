<script setup lang="ts">
import { ArrowDownIcon, ArrowUpIcon, EditIcon, SquarePlusIcon, TrashIcon } from '@modrinth/assets'
import { groupingMessages, IconButton, useVIntl } from '@modrinth/ui'

import { libraryGroupMessages } from '@/features/library/messages'

withDefaults(
	defineProps<{
		deleting?: boolean
		canMoveDown: boolean
		canMoveUp: boolean
		onAddToGroup: () => void
		onDeleteGroup: () => void
		onEditGroupName: () => void
		onMoveDown: () => void
		onMoveUp: () => void
		showDelete?: boolean
		showEdit?: boolean
	}>(),
	{
		deleting: false,
		showDelete: true,
		showEdit: true,
	},
)

const { formatMessage } = useVIntl()
</script>

<template>
	<div class="instance-group-reorder-ignore flex items-center">
		<IconButton
			v-tooltip="formatMessage(groupingMessages.moveGroupUp)"
			:label="formatMessage(groupingMessages.moveGroupUp)"
			type="quiet"
			size="sm"
			:disabled="!canMoveUp"
			@click.stop="onMoveUp"
		>
			<ArrowUpIcon aria-hidden="true" />
		</IconButton>
		<IconButton
			v-tooltip="formatMessage(groupingMessages.moveGroupDown)"
			:label="formatMessage(groupingMessages.moveGroupDown)"
			type="quiet"
			size="sm"
			:disabled="!canMoveDown"
			@click.stop="onMoveDown"
		>
			<ArrowDownIcon aria-hidden="true" />
		</IconButton>
		<IconButton
			v-if="showEdit"
			v-tooltip="formatMessage(libraryGroupMessages.editName)"
			:label="formatMessage(libraryGroupMessages.editName)"
			type="quiet"
			size="sm"
			@click.stop="onEditGroupName"
		>
			<EditIcon aria-hidden="true" />
		</IconButton>
		<IconButton
			v-tooltip="formatMessage(libraryGroupMessages.addToGroup)"
			:label="formatMessage(libraryGroupMessages.addToGroup)"
			type="quiet"
			size="sm"
			@click.stop="onAddToGroup"
		>
			<SquarePlusIcon aria-hidden="true" />
		</IconButton>
		<IconButton
			v-if="showDelete"
			v-tooltip="formatMessage(groupingMessages.deleteGroup)"
			:label="formatMessage(groupingMessages.deleteGroup)"
			type="quiet"
			size="sm"
			:loading="deleting"
			@click.stop="onDeleteGroup"
		>
			<TrashIcon aria-hidden="true" />
		</IconButton>
	</div>
</template>
