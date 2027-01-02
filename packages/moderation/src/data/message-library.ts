import type { Labrinth } from '@modrinth/api-client'

import { flattenProjectVariables, flattenStaticVariables } from '../utils'
import warning from './messages/checklist/messages/post-approval/issue-warning.md'
import deadline from './messages/checklist/messages/post-approval/missed-deadline.md'
import account from './messages/checklist/messages/status-alerts/account-issues.md'
import correctionsApplied from './messages/checklist/messages/status-alerts/corrections-applied.md'
import correctionsAppliedApproved from './messages/checklist/messages/status-alerts/corrections-applied-approved.md'
import demonetized from './messages/checklist/messages/status-alerts/demonetized.md'
import demonetizedModpack from './messages/checklist/messages/status-alerts/demonetized-modpack.md'
import sharedInstances from './messages/checklist/messages/status-alerts/private-use/note/shared-instance.md'
import privateProject from './messages/checklist/messages/status-alerts/private-use/project.md'
import privateServer from './messages/checklist/messages/status-alerts/private-use/server.md'
import serverUse from './messages/checklist/messages/status-alerts/server-use.md'
import suspensionMalicious from './messages/checklist/messages/tech-review/malware.md'
import aiAppealDenied from './messages/library/ai-denied.md'
import aiOnModrinth from './messages/library/ai-on-modrinth.md'
import suspiciousDownloads from './messages/library/downloads.md'
import multiplatformSupport from './messages/library/multiplatform-support.md'
import referencesToSelfHarm from './messages/library/references-to-self-harm.md'
import suspensionMisconduct from './messages/library/suspension/severe-misconduct.md'
import suspensionUnderage from './messages/library/suspension/underage.md'

export interface MessageTemplate {
	label: string
	body: string
	fields?: { token: string; label: string }[]
}

export interface MessageLibraryContext {
	project: Labrinth.Projects.v3.Project
	projectV2: Labrinth.Projects.v2.Project
}

export interface MessageLibraryEntry extends MessageTemplate {
	shown?: (context: MessageLibraryContext) => boolean
}

export const messageLibrary: readonly MessageLibraryEntry[] = [
	{
		label: 'AI on Modrinth',
		body: aiOnModrinth,
		shown: ({ project }) => project.status === 'approved',
	},
	{
		label: 'AI appeal denied',
		body: aiAppealDenied,
	},
	{
		label: 'Corrections applied',
		body: correctionsApplied,
		shown: ({ project }) => project.status !== 'approved',
	},
	{
		label: 'Corrections applied',
		body: correctionsAppliedApproved,
		shown: ({ project }) => project.status === 'approved',
	},
	{
		label: 'Private-use project',
		body: privateProject,
		shown: ({ project }) => !project.minecraft_server && !project.project_types.includes('modpack'),
	},
	{
		label: 'Private-use modpack',
		body: [privateProject.trimEnd(), sharedInstances.trimStart()].join('\n\n'),
		shown: ({ project }) => !project.minecraft_server && project.project_types.includes('modpack'),
	},
	{
		label: 'Private-use server',
		body: privateServer,
		shown: ({ project }) => !!project.minecraft_server,
	},
	{
		label: 'Server-use project',
		body: serverUse,
		shown: ({ project }) => project.project_types.includes('modpack') && !project.minecraft_server,
	},
	{
		label: 'Demonetized project',
		body: demonetized,
		shown: ({ project }) =>
			project.monetization_status === 'force-demonetized' &&
			!project.project_types.includes('modpack') &&
			!project.minecraft_server,
	},
	{
		label: 'Demonetized modpack',
		body: demonetizedModpack,
		shown: ({ project }) =>
			project.monetization_status === 'force-demonetized' &&
			project.project_types.includes('modpack') &&
			!project.minecraft_server,
	},
	{
		label: 'Post-approval issue warning',
		body: warning,
		shown: ({ project }) => project.status === 'approved',
	},
	{
		label: 'Missed review deadline',
		body: deadline,
		shown: ({ project }) => project.status === 'approved',
		fields: [{ token: '%STATUS%', label: 'What status is the project being set to?' }],
	},
	{ label: 'Projects separated by loader', body: multiplatformSupport },
	{ label: 'Account issues', body: account },
	{ label: 'Suspicious analytics', body: suspiciousDownloads },
	{ label: 'Suspension / Underage', body: suspensionUnderage },
	{ label: 'Suspension / Malicious', body: suspensionMalicious },
	{ label: 'Suspension / Misconduct', body: suspensionMisconduct },
	{ label: 'References to self harm', body: referencesToSelfHarm },
]

export function getMessageTemplates(context: MessageLibraryContext): MessageTemplate[] {
	const variables = { ...flattenStaticVariables(), ...flattenProjectVariables(context.projectV2) }
	return messageLibrary
		.filter((template) => template.shown?.(context) ?? true)
		.map((template) => ({
			label: template.label,
			fields: template.fields,
			body: Object.entries(variables)
				.reduce((result, [key, value]) => result.replaceAll(`%${key}%`, () => value), template.body)
				.trim(),
		}))
}
