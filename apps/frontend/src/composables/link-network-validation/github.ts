import { type AbstractModrinthClient, ModrinthApiError } from '@modrinth/api-client'
import type { QueryClient } from '@tanstack/vue-query'

import { fetchLinkMetadata } from './network.ts'

interface GithubRepository {
	private?: boolean
	disabled?: boolean
	archived?: boolean
	has_issues?: boolean
	html_url?: string
}

function parseGithubLink(value: string) {
	try {
		const url = new URL(value)
		if (
			url.protocol !== 'https:' ||
			url.username ||
			url.password ||
			url.port ||
			!['github.com', 'www.github.com'].includes(url.hostname)
		)
			return null
		const parts = url.pathname.split('/').filter(Boolean)
		const issueTracker = parts[2] === 'issues'
		if (parts.length !== 2 && !issueTracker) return null
		const [owner, name] = parts
		if (
			[
				'sponsors',
				'settings',
				'orgs',
				'users',
				'topics',
				'collections',
				'marketplace',
				'features',
				'enterprise',
				'login',
				'join',
				'explore',
				'search',
				'organizations',
			].includes(owner.toLowerCase())
		)
			return null
		const repository = name.replace(/\.git$/i, '')
		if (!/^[a-z\d-]+$/i.test(owner) || !/^[a-z\d_.-]+$/i.test(repository)) return null
		return { path: `/${owner}/${repository}`.toLowerCase(), issueTracker, hostname: url.hostname }
	} catch {
		return null
	}
}

export async function isGithubLinkUnavailable(
	queryClient: QueryClient,
	client: AbstractModrinthClient,
	url: string,
	isIssueTrackerField: boolean,
): Promise<boolean> {
	const link = parseGithubLink(url)
	if (!link) return false

	try {
		const repository = await fetchLinkMetadata(
			queryClient,
			['github', 'repository', link.path],
			(signal) =>
				client.request<GithubRepository>(link.path, {
					api: 'https://api.github.com',
					version: 'repos',
					skipAuth: true,
					headers: { 'Content-Type': '', Accept: 'application/vnd.github+json' },
					retry: false,
					signal,
				}),
		)
		const repositoryLink =
			typeof repository?.html_url === 'string' ? parseGithubLink(repository.html_url) : null
		if (
			!repository ||
			repository.private === true ||
			repository.disabled === true ||
			repositoryLink?.hostname !== 'github.com' ||
			repositoryLink.issueTracker
		)
			return true
		return (
			isIssueTrackerField &&
			link.issueTracker &&
			(repository.archived === true || repository.has_issues === false)
		)
	} catch (error) {
		return (
			error instanceof ModrinthApiError && (error.statusCode === 404 || error.statusCode === 410)
		)
	}
}
