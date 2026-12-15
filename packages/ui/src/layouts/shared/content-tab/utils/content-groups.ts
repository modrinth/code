import type { ContentItem } from '../types'

export const UNGROUPED_CONTENT_SECTION_ID = 'ungrouped'

export function getContentGroupItemKey(item: Pick<ContentItem, 'project' | 'file_name'>) {
	if (item.project?.id) return `project:${item.project.id}`
	return `file:${item.file_name.replace(/\.disabled$/i, '')}`
}

export function reorderContentGroups<T extends { id: string; content_type: string }>(
	groups: T[],
	contentType: string,
	groupIds: string[],
) {
	const order = new Map(groupIds.map((groupId, index) => [groupId, index]))
	const ordered = groups
		.filter((group) => group.content_type === contentType)
		.sort((a, b) => (order.get(a.id) ?? 0) - (order.get(b.id) ?? 0))
	let index = 0
	return groups.map((group) => (group.content_type === contentType ? ordered[index++] : group))
}
