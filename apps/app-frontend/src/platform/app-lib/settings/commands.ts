import { invoke } from '@tauri-apps/api/core'

export function setMoveDeletedInstancesToTrash(enabled: boolean): Promise<void> {
	return invoke('plugin:settings|settings_set_move_deleted_instances_to_trash', { enabled })
}

export function getDefaultAppDirectory(): Promise<string> {
	return invoke('plugin:settings|default_app_directory')
}

export function getSandboxUnavailableReason(): Promise<string | null> {
	return invoke('plugin:settings|settings_sandbox_unavailable_reason')
}

/** Replaces the analytics installation ID with a new random one and returns it. */
export function resetAnalyticsInstallationId(): Promise<string> {
	return invoke('plugin:settings|reset_analytics_installation_id')
}
