import type { AbstractModrinthClient, Labrinth } from '@modrinth/api-client'
import type { QueryClient } from '@tanstack/vue-query'

import { isDiscordInviteInvalid } from './discord.ts'
import { isGithubLinkUnavailable } from './github.ts'
import type { LinkTarget } from './targets.ts'

type ProjectNag = Labrinth.Projects.v3.ProjectNag

function linkNag(target: LinkTarget, reason: string, severity: ProjectNag['severity']): ProjectNag {
	return {
		kind: 'link_validation',
		severity,
		details: { field: target.field, url: target.url, reason },
	}
}

async function mapConcurrent<T, R>(
	items: T[],
	signal: AbortSignal,
	run: (item: T) => Promise<R>,
): Promise<R[]> {
	signal.throwIfAborted()
	return new Promise((resolve, reject) => {
		const abort = () => reject(signal.reason)
		signal.addEventListener('abort', abort, { once: true })

		let next = 0
		const results = new Array<R>(items.length)
		const workers = Array.from({ length: Math.min(8, items.length) }, async () => {
			while (next < items.length) {
				signal.throwIfAborted()
				const index = next++
				results[index] = await run(items[index])
			}
		})
		void Promise.all(workers)
			.then(() => resolve(results), reject)
			.finally(() => signal.removeEventListener('abort', abort))
	})
}

export async function validateProjectLinkNetwork(
	queryClient: QueryClient,
	client: AbstractModrinthClient,
	checks: LinkTarget[],
	signal: AbortSignal,
): Promise<ProjectNag[]> {
	const results = await mapConcurrent(checks, signal, async (check) => {
		if (check.field === 'discord') {
			const invalid = await isDiscordInviteInvalid(queryClient, client, check.url)
			return invalid ? linkNag(check, 'discord_invite', 'required') : undefined
		}
		if (check.image) return

		const unavailable = await isGithubLinkUnavailable(
			queryClient,
			client,
			check.url,
			check.field === 'issues',
		)
		return unavailable ? linkNag(check, 'unverifiable', 'warning') : undefined
	})
	return results.filter((nag) => nag !== undefined)
}
