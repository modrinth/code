import { AbstractModule } from '../../../core/abstract-module'
import type { Labrinth } from '../types'

export class LabrinthModerationInternalModule extends AbstractModule {
	public getModuleID(): string {
		return 'labrinth_moderation_internal'
	}

	public async cancelProjectAutoApprove(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.AutoApprovalStatus> {
		return this.client.request<Labrinth.Moderation.Internal.AutoApprovalStatus>(
			`/moderation/project-auto-approve/${projectId}/cancel`,
			{ api: 'labrinth', version: 'internal', method: 'POST', timeout: 65 * 1000, retry: false },
		)
	}

	public async getAutoApproveQueue(): Promise<
		Labrinth.Moderation.Internal.AutoApprovalQueueEntry[]
	> {
		return this.client.request<Labrinth.Moderation.Internal.AutoApprovalQueueEntry[]>(
			'/moderation/project-auto-approve',
			{ api: 'labrinth', version: 'internal', method: 'GET' },
		)
	}

	public async getProjectAutoApprove(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.AutoApprovalDiagnostics> {
		return this.client.request<Labrinth.Moderation.Internal.AutoApprovalDiagnostics>(
			`/moderation/project-auto-approve/${projectId}`,
			{ api: 'labrinth', version: 'internal', method: 'GET' },
		)
	}

	public async getProjects(
		params: Labrinth.Moderation.Internal.ProjectsRequest = {},
	): Promise<Labrinth.Moderation.Internal.ProjectsResponse> {
		return this.client.request<Labrinth.Moderation.Internal.ProjectsResponse>(
			'/moderation/projects',
			{
				api: 'labrinth',
				version: 'internal',
				method: 'GET',
				params,
				timeout: 20 * 1000,
			},
		)
	}

	public async getProjectIds(
		params: Omit<Labrinth.Moderation.Internal.ProjectsRequest, 'count' | 'offset'> = {},
	): Promise<Labrinth.Moderation.Internal.ProjectIdsResponse> {
		return this.client.request<Labrinth.Moderation.Internal.ProjectIdsResponse>(
			'/moderation/projects/ids',
			{
				api: 'labrinth',
				version: 'internal',
				method: 'GET',
				params,
			},
		)
	}

	public async queryQueue(
		body: Labrinth.Moderation.Internal.QueueRequest,
		signal?: AbortSignal,
	): Promise<Labrinth.Moderation.Internal.QueueResponse> {
		return this.client.request<Labrinth.Moderation.Internal.QueueResponse>('/moderation/queue', {
			api: 'labrinth',
			version: 'internal',
			method: 'QUERY',
			body,
			signal,
			timeout: 20 * 1000,
		})
	}

	public async getAllQueueProjectIds(
		selection: Omit<Labrinth.Moderation.Internal.QueueRequest, 'limit' | 'offset'>,
		onProgress?: (loaded: number, total: number) => void,
	): Promise<string[]> {
		const ids = new Set<string>()
		let offset = 0
		while (true) {
			const { projects, total } = await this.queryQueue({ ...selection, limit: 200, offset })
			for (const project of projects) ids.add(project.id)
			offset += projects.length
			onProgress?.(ids.size, total)
			if (offset >= total) return [...ids]
			if (!projects.length) {
				throw new Error('The moderation queue returned an empty page before its end.')
			}
		}
	}

	public async acquireLock(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.LockAcquireResponse> {
		return this.client.request<Labrinth.Moderation.Internal.LockAcquireResponse>(
			`/moderation/lock/${projectId}`,
			{
				api: 'labrinth',
				version: 'internal',
				method: 'POST',
			},
		)
	}

	public async overrideLock(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.LockAcquireResponse> {
		return this.client.request<Labrinth.Moderation.Internal.LockAcquireResponse>(
			`/moderation/lock/${projectId}/override`,
			{
				api: 'labrinth',
				version: 'internal',
				method: 'POST',
			},
		)
	}

	public async releaseLock(
		projectId: string,
		token?: string,
	): Promise<Labrinth.Moderation.Internal.ReleaseLockResponse> {
		return this.client.request<Labrinth.Moderation.Internal.ReleaseLockResponse>(
			`/moderation/lock/${projectId}`,
			{
				api: 'labrinth',
				version: 'internal',
				method: 'DELETE',
				headers: token ? { Authorization: `Bearer ${token}` } : undefined,
			},
		)
	}

	public async checkLock(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.LockStatusResponse> {
		return this.client.request<Labrinth.Moderation.Internal.LockStatusResponse>(
			`/moderation/lock/${projectId}`,
			{
				api: 'labrinth',
				version: 'internal',
				method: 'GET',
			},
		)
	}

	/** Lists all existing locks, including expired records, keyed by canonical project ID. */
	public async checkLocks(): Promise<Labrinth.Moderation.Internal.LocksStatusResponse> {
		return this.client.request<Labrinth.Moderation.Internal.LocksStatusResponse>(
			'/moderation/locks',
			{
				api: 'labrinth',
				version: 'internal',
				method: 'GET',
			},
		)
	}

	public async lockUser(userId: string, reason: string): Promise<void> {
		return this.client.request<void>(`/admin/user/${userId}/lock`, {
			api: 'labrinth',
			version: 'internal',
			method: 'PUT',
			body: { reason },
		})
	}

	public async unlockUser(userId: string): Promise<void> {
		return this.client.request<void>(`/admin/user/${userId}/lock`, {
			api: 'labrinth',
			version: 'internal',
			method: 'DELETE',
		})
	}

	public async setUserRestrictions(
		userId: string,
		restriction: Labrinth.Moderation.Internal.RestrictUserRequest,
	): Promise<void> {
		return this.client.request<void>(`/moderation/user/${userId}/restrictions`, {
			api: 'labrinth',
			version: 'internal',
			method: 'PUT',
			body: restriction,
		})
	}

	public async clearUserRestrictions(userId: string): Promise<void> {
		return this.client.request<void>(`/moderation/user/${userId}/restrictions`, {
			api: 'labrinth',
			version: 'internal',
			method: 'DELETE',
		})
	}

	public async revokeUserSessions(userId: string): Promise<void> {
		return this.client.request<void>(`/admin/user/${userId}/sessions`, {
			api: 'labrinth',
			version: 'internal',
			method: 'DELETE',
		})
	}

	public async forceUserPasswordReset(userId: string, email?: string): Promise<void> {
		return this.client.request<void>(`/admin/user/${userId}/password-reset`, {
			api: 'labrinth',
			version: 'internal',
			method: 'POST',
			body: { email },
		})
	}

	public async resetUser2fa(userId: string): Promise<void> {
		return this.client.request<void>(`/admin/user/${userId}/2fa`, {
			api: 'labrinth',
			version: 'internal',
			method: 'DELETE',
		})
	}

	public async setProjectJudgements(
		judgements: Labrinth.Moderation.Internal.ProjectJudgements,
	): Promise<void> {
		return this.client.request<void>('/moderation/project', {
			api: 'labrinth',
			version: 'internal',
			method: 'POST',
			body: judgements,
		})
	}
}
