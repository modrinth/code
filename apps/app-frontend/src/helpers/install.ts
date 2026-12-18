import type { IconConfig } from '@modrinth/api-client'
import { invoke } from '@tauri-apps/api/core'

import type { InstallErrorView } from '@/generated/app-events/InstallErrorView'
import type { InstallJavaStep } from '@/generated/app-events/InstallJavaStep'
import type { InstallJobSnapshot } from '@/generated/app-events/InstallJobSnapshot'
import type { InstallJobStatus } from '@/generated/app-events/InstallJobStatus'
import type { InstallPhaseId } from '@/generated/app-events/InstallPhaseId'
import type { InstallProgress } from '@/generated/app-events/InstallProgress'
import type { InstallProgressSecondary } from '@/generated/app-events/InstallProgressSecondary'
import type { AppEvents } from '@/providers/app-events'

import type { InstanceLink, InstanceLoader } from './types'

export type {
	InstallErrorView,
	InstallJavaStep,
	InstallJobSnapshot,
	InstallJobStatus,
	InstallPhaseId,
	InstallProgress,
	InstallProgressSecondary,
}

export type SharedInstanceUnavailableReason = 'deleted' | 'access_revoked' | 'quarantined'

export interface PackLocationVersionId {
	type: 'fromVersionId'
	project_id: string
	version_id: string
	title: string
	icon_url?: string | null
}

export interface PackLocationFile {
	type: 'fromFile'
	path: string
}

export type CreatePackLocation = PackLocationVersionId | PackLocationFile

export interface InstallModpackPreview {
	name: string
	gameVersion: string
	modloader: InstanceLoader
	loaderVersion: string | null
	icon?: string | null
	iconUrl?: string | null
	link?: InstanceLink | null
	unknownFile: boolean
	externalFilesInModpack: string[]
}

export interface InstallCreateInstanceRequest {
	name: string
	gameVersion: string
	loader: InstanceLoader
	loaderVersion: string | null
	iconPath: string | null
	iconConfig?: IconConfig | null
	link?: InstanceLink | null
}

export interface InstallPostInstallEdit {
	name?: string | null
	iconPath?: string | null
	link?: InstanceLink | null
}

export interface SharedInstanceInstallPreview {
	sharedInstanceId: string
	version: number
	name: string
	iconUrl?: string | null
	gameVersion: string
	loader: InstanceLoader
	modCount: number
	externalFileCount: number
	modpackVersionId?: string | null
	contentVersionIds: string[]
	externalFiles: SharedInstanceExternalFilePreview[]
}

export interface SharedInstanceInviteInstallPreview {
	sharedInstanceId: string
	inviter?: { id: string; name: string; avatar: string | null } | null
	managerId?: string | null
	serverManagerName?: string | null
	serverManagerIconUrl?: string | null
	instanceIconUrl?: string | null
	instanceIconConfig?: IconConfig | null
	preview: SharedInstanceInstallPreview
}

export interface SharedInstanceExternalFilePreview {
	fileName: string
	fileType: string
}

export interface SharedInstanceUpdatePreview {
	sharedInstanceId: string
	currentVersion?: number | null
	latestVersion: number
	updateAvailable: boolean
	diffs: SharedInstanceUpdateDiff[]
}

export interface SharedInstanceUpdateDiff {
	type:
		| 'added'
		| 'removed'
		| 'updated'
		| 'modpack_linked'
		| 'modpack_updated'
		| 'modpack_unlinked'
		| 'game_version_updated'
		| 'loader_updated'
		| 'config_files_updated'
	projectId?: string | null
	projectName?: string | null
	fileName?: string | null
	currentVersionName?: string | null
	newVersionName?: string | null
	configFileCount?: number | null
	configFileNames?: string[] | null
	disabled?: boolean
}

const SHARED_INSTANCE_UNAVAILABLE_ERROR_CODES: Record<string, SharedInstanceUnavailableReason> = {
	shared_instance_deleted: 'deleted',
	shared_instance_access_revoked: 'access_revoked',
	shared_instance_quarantined: 'quarantined',
}
export const SHARED_INSTANCES_API_ERROR_CODE = 'shared_instances_api_error'
export const SHARED_INSTANCE_FILE_NOT_ALLOWED_ERROR_CODE = 'shared_instance_file_not_allowed'
export const SHARED_INSTANCE_OWNER_BEHIND_ERROR_CODE = 'shared_instance_owner_behind'
export const SHARED_INSTANCE_LIMIT_REACHED_ERROR_CODE = 'shared_instance_limit_reached'

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null
}

export function isSharedInstanceUnavailableError(error: unknown) {
	return getSharedInstanceUnavailableReason(error) !== null
}

export function isSharedInstancesApiError(error: unknown) {
	return isRecord(error) && error.code === SHARED_INSTANCES_API_ERROR_CODE
}

export function isSharedInstanceFileNotAllowedError(error: unknown) {
	return isRecord(error) && error.code === SHARED_INSTANCE_FILE_NOT_ALLOWED_ERROR_CODE
}

export function isSharedInstanceOwnerBehindError(error: unknown) {
	return isRecord(error) && error.code === SHARED_INSTANCE_OWNER_BEHIND_ERROR_CODE
}

export function isSharedInstanceLimitReachedError(error: unknown) {
	return isRecord(error) && error.code === SHARED_INSTANCE_LIMIT_REACHED_ERROR_CODE
}

export function getSharedInstanceUnavailableReason(
	error: unknown,
): SharedInstanceUnavailableReason | null {
	if (!isRecord(error) || typeof error.code !== 'string') return null
	return SHARED_INSTANCE_UNAVAILABLE_ERROR_CODES[error.code] ?? null
}

export function getErrorMessage(error: unknown): string {
	if (typeof error === 'string') return error
	if (error instanceof Error) return error.message || 'Unknown error'
	if (isRecord(error) && typeof error.message === 'string') return error.message
	return 'Unknown error'
}

export async function install_get_modpack_preview(location: CreatePackLocation) {
	return await invoke<InstallModpackPreview>('plugin:install|install_get_modpack_preview', {
		location,
	})
}

export async function install_create_instance(request: InstallCreateInstanceRequest) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_create_instance', { request })
}

export async function install_create_modpack_instance(
	location: CreatePackLocation,
	postInstallEdit?: InstallPostInstallEdit | null,
) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_create_modpack_instance', {
		location,
		postInstallEdit,
	})
}

export async function install_get_shared_instance_preview(sharedInstanceId: string, name: string) {
	return await invoke<SharedInstanceInstallPreview>(
		'plugin:install|install_get_shared_instance_preview',
		{
			sharedInstanceId,
			name,
		},
	)
}

export async function install_get_shared_instance_invite_preview(inviteId: string) {
	return await invoke<SharedInstanceInviteInstallPreview>(
		'plugin:install|install_get_shared_instance_invite_preview',
		{ inviteId },
	)
}

export async function install_accept_shared_instance_invite(
	sharedInstanceId: string,
	inviteId: string,
) {
	return await invoke<void>('plugin:install|install_accept_shared_instance_invite', {
		sharedInstanceId,
		inviteId,
	})
}

export async function install_accept_pending_shared_instance_invite(sharedInstanceId: string) {
	return await invoke<void>('plugin:install|install_accept_pending_shared_instance_invite', {
		sharedInstanceId,
	})
}

export async function install_get_shared_instance_update_preview(instanceId: string) {
	return await invoke<SharedInstanceUpdatePreview | null>(
		'plugin:install|install_get_shared_instance_update_preview',
		{
			instanceId,
		},
	)
}

export async function install_shared_instance(
	sharedInstanceId: string,
	name: string,
	managerId?: string | null,
	serverManagerName?: string | null,
	serverManagerIconUrl?: string | null,
	instanceIconUrl?: string | null,
	instanceIconConfig?: IconConfig | null,
) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_shared_instance', {
		sharedInstanceId,
		name,
		managerId,
		serverManagerName,
		serverManagerIconUrl,
		instanceIconUrl,
		instanceIconConfig,
	})
}

export async function install_update_shared_instance(instanceId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_update_shared_instance', {
		instanceId,
	})
}

export async function install_import_instance(
	launcherType: string,
	basePath: string,
	instanceFolder: string,
) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_import_instance', {
		launcherType,
		basePath,
		instanceFolder,
	})
}

export interface InstallDuplicateInstanceIcon {
	path?: string | null
	config?: IconConfig | null
}

export interface InstallDuplicateInstanceRequest {
	sourceInstanceId: string
	name?: string | null
	icon?: InstallDuplicateInstanceIcon | null
}

export async function install_duplicate_instance(
	sourceInstanceIdOrRequest: string | InstallDuplicateInstanceRequest,
	options?: Omit<InstallDuplicateInstanceRequest, 'sourceInstanceId'>,
) {
	const request: InstallDuplicateInstanceRequest =
		typeof sourceInstanceIdOrRequest === 'string'
			? { sourceInstanceId: sourceInstanceIdOrRequest, ...options }
			: sourceInstanceIdOrRequest

	return await invoke<InstallJobSnapshot>('plugin:install|install_duplicate_instance', {
		request,
	})
}

export async function install_existing_instance(instanceId: string, force: boolean) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_existing_instance', {
		instanceId,
		force,
	})
}

export async function install_pack_to_existing_instance(
	instanceId: string,
	location: CreatePackLocation,
	postInstallEdit?: InstallPostInstallEdit | null,
) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_pack_to_existing_instance', {
		instanceId,
		location,
		postInstallEdit,
	})
}

export async function install_bulk_update_content(
	instanceId: string,
	updates: { project_path: string; version_id: string }[],
) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_bulk_update_content', {
		instanceId,
		updates,
	})
}

export async function install_job_list(includeFinished: boolean) {
	return await invoke<InstallJobSnapshot[]>('plugin:install|install_job_list', { includeFinished })
}

export async function install_job_get(jobId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_job_get', { jobId })
}

export async function install_job_retry(jobId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_job_retry', { jobId })
}

export async function install_job_cancel(jobId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_job_cancel', { jobId })
}

export async function install_job_pause(jobId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_job_pause', { jobId })
}

export async function install_job_resume(jobId: string) {
	return await invoke<InstallJobSnapshot>('plugin:install|install_job_resume', { jobId })
}

export async function install_job_dismiss(jobId: string) {
	return await invoke<void>('plugin:install|install_job_dismiss', { jobId })
}

export function installJobInstanceId(job: InstallJobSnapshot): string | null {
	return job.instance_id ?? job.target.instance_id ?? null
}

export function isInstallJobFinished(status: InstallJobStatus) {
	return (
		status === 'succeeded' ||
		status === 'failed' ||
		status === 'interrupted' ||
		status === 'canceled'
	)
}

function settleInstallJob(job: InstallJobSnapshot) {
	if (job.status === 'succeeded') return job

	if (job.error) throw job.error
	throw new Error(`Install job ${job.job_id} ${job.status}`)
}

export async function wait_for_install_job(events: AppEvents, jobId: string) {
	const current = await install_job_get(jobId)
	if (isInstallJobFinished(current.status)) return settleInstallJob(current)

	return await new Promise<InstallJobSnapshot>((resolve, reject) => {
		let finished = false
		let unlisten: (() => void) | null = null

		const cleanup = () => {
			if (unlisten) {
				unlisten()
				unlisten = null
			}
		}

		const resolveJob = (job: InstallJobSnapshot) => {
			if (finished || job.job_id !== jobId || !isInstallJobFinished(job.status)) return

			finished = true
			cleanup()

			try {
				resolve(settleInstallJob(job))
			} catch (err) {
				reject(err)
			}
		}

		const rejectWait = (err: unknown) => {
			if (finished) return
			finished = true
			cleanup()
			reject(err)
		}

		unlisten = events.on('install_job', resolveJob)
		install_job_get(jobId).then(resolveJob).catch(rejectWait)
	})
}
