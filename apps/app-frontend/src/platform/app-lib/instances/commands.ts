import { invoke } from '@tauri-apps/api/core'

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

export type ContentListFormat = 'detailed' | 'names' | 'file-names' | 'urls' | 'markdown'

export interface ContentListOptions {
	format: ContentListFormat
}

export function getContentList(instanceId: string, options: ContentListOptions): Promise<string> {
	return invoke('plugin:instance|instance_get_content_list', { instanceId, options })
}

export type InstanceResource = 'content' | 'screenshots'

export function reconcileInstance(
	instanceId: string,
	resources: InstanceResource[],
	trigger: 'view' | 'manual' | 'mutation',
): Promise<InstanceResource[]> {
	return invoke('plugin:instance|instance_reconcile', { instanceId, resources, trigger })
}
