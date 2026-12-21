import { AbstractModule } from '../../../core/abstract-module'
import type { Labrinth } from '../types'

export class LabrinthModerationInternalModule extends AbstractModule {
	public getModuleID(): string {
		return 'labrinth_moderation_internal'
	}

	public async cancelProjectAutoApprove(
		projectId: string,
	): Promise<Labrinth.Moderation.Internal.OutcomeSchedule> {
		return this.client.request<Labrinth.Moderation.Internal.OutcomeSchedule>(
			`/moderation/project-auto-approve/${projectId}/cancel`,
			{ api: 'labrinth', version: 'internal', method: 'POST', retry: false },
		)
	}

	public async getAutoApproveQueue(): Promise<Labrinth.Moderation.Internal.OutcomeSchedule[]> {
		return this.client.request<Labrinth.Moderation.Internal.OutcomeSchedule[]>(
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

	/** Queries the moderation queue for matching project IDs instead of full project cards. */
	public async queryQueueIds(
		body: Labrinth.Moderation.Internal.QueueRequest,
		signal?: AbortSignal,
	): Promise<Labrinth.Moderation.Internal.QueueIdsResponse> {
		return this.client.request<Labrinth.Moderation.Internal.QueueIdsResponse>('/moderation/queue', {
			api: 'labrinth',
			version: 'internal',
			method: 'QUERY',
			body: { ...body, only_ids: true },
			signal,
			timeout: 20 * 1000,
		})
	}

	/** Queries projects whose review outcome changed recently, newest first by default. */
	public async queryRecentlyChanged(
		body: Labrinth.Moderation.Internal.RecentlyChangedRequest,
		signal?: AbortSignal,
	): Promise<Labrinth.Moderation.Internal.RecentlyChangedResponse> {
		return this.client.request<Labrinth.Moderation.Internal.RecentlyChangedResponse>(
			'/moderation/recently-changed',
			{
				api: 'labrinth',
				version: 'internal',
				method: 'QUERY',
				body,
				signal,
				timeout: 20 * 1000,
			},
		)
	}

	/** Queries recently changed projects for matching project IDs instead of full project cards. */
	public async queryRecentlyChangedIds(
		body: Labrinth.Moderation.Internal.RecentlyChangedRequest,
		signal?: AbortSignal,
	): Promise<Labrinth.Moderation.Internal.QueueIdsResponse> {
		return this.client.request<Labrinth.Moderation.Internal.QueueIdsResponse>(
			'/moderation/recently-changed',
			{
				api: 'labrinth',
				version: 'internal',
				method: 'QUERY',
				body: { ...body, only_ids: true },
				signal,
				timeout: 20 * 1000,
			},
		)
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

	public async lookupPat(token: string): Promise<Labrinth.Pats.Internal.PatLookup> {
		return this.client.request<Labrinth.Pats.Internal.PatLookup>('/admin/pat/lookup', {
			api: 'labrinth',
			version: 'internal',
			method: 'POST',
			body: { token },
		})
	}

	public async revokePat(patId: string): Promise<void> {
		return this.client.request<void>(`/admin/pat/${patId}`, {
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
