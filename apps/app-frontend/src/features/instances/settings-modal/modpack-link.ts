import type { InstanceLink } from '@/helpers/types'

function presentId(id: string | null | undefined) {
	return id?.trim() ? id : null
}

export function getLinkedModpackIds(link: InstanceLink | null | undefined) {
	if (!link) return { projectId: null, versionId: null }
	if (link.type === 'shared_instance') {
		return {
			projectId: presentId(link.modpack_project_id),
			versionId: presentId(link.modpack_version_id),
		}
	}
	return { projectId: presentId(link.project_id), versionId: presentId(link.version_id) }
}
