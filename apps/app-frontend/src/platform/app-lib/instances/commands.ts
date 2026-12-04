import { invoke } from '@tauri-apps/api/core'

export function restoreTrashedInstances(): Promise<string[]> {
	return invoke('plugin:instance|instance_restore_trashed')
}

export type LinkedModpackContentCounts = Partial<
	Record<'mod' | 'datapack' | 'resourcepack' | 'shaderpack', number>
>

export function getRecommendedJavaVersion(instanceId: string): Promise<number> {
	return invoke('plugin:instance|instance_get_recommended_java_version', { instanceId })
}

export function getLinkedModpackContentCounts(
	instanceId: string,
): Promise<LinkedModpackContentCounts> {
	return invoke('plugin:instance|instance_get_linked_modpack_content_counts', { instanceId })
}
