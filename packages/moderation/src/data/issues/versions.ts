import { VersionIcon } from '@modrinth/assets'

import dependenciesMessage from '../messages/checklist/messages/metadata/dependencies.md'
import unsupportedPaidMessage from '../messages/checklist/messages/rules/paid-access-project.md'
import alternateVersionsAdditionalMessage from '../messages/checklist/messages/versions/alternate-versions/additional.md'
import alternateVersionsMonoMessage from '../messages/checklist/messages/versions/alternate-versions/mono.md'
import alternateVersionsPrimaryMessage from '../messages/checklist/messages/versions/alternate-versions/primary.md'
import alternateVersionsServerMessage from '../messages/checklist/messages/versions/alternate-versions/server.md'
import alternateVersionsServerAdditionalMessage from '../messages/checklist/messages/versions/alternate-versions/server-additional.md'
import alternateVersionsZipMessage from '../messages/checklist/messages/versions/alternate-versions/zip.md'
import incorrectAdditionalFilesMessage from '../messages/checklist/messages/versions/incorrect-additional-files.md'
import incorrectProjectTypeDatapackMessage from '../messages/checklist/messages/versions/incorrect-project-type/datapack.md'
import incorrectProjectTypeDatapackWithRpPrimaryMessage from '../messages/checklist/messages/versions/incorrect-project-type/datapack-with-rp-primary.md'
import incorrectProjectTypeModpackMessage from '../messages/checklist/messages/versions/incorrect-project-type/modpack.md'
import incorrectProjectTypeResourcepackMessage from '../messages/checklist/messages/versions/incorrect-project-type/resourcepack.md'
import redistLibsMessage from '../messages/checklist/messages/versions/redist-libs.md'
import unsupportedMessage from '../messages/checklist/messages/versions/unsupported/unsupported.md'
import unsupportedFakeFpsMessage from '../messages/checklist/messages/versions/unsupported/unsupported-fake-fps.md'
import unsupportedNonFunctionalMessage from '../messages/checklist/messages/versions/unsupported/unsupported-non-functional.md'
import vanillaAssetsMessage from '../messages/checklist/messages/versions/vanilla-assets.md'
import { issue, panel, section, select, text, toggle } from './component-builders/builders'
import { issueLocation } from './component-builders/locations'
import { sourceRequiredExtrasSection, sourceRequiredToggle } from './license'

export const versionsIncorrectAdditionalFilesIssue = issue({
	id: 'versions-incorrect-additional-files',
	title: 'Incorrect additional files',
	category: 'Versions',
	locations: [issueLocation('versions')],
	message: incorrectAdditionalFilesMessage,
	suggestedStatus: 'flagged',
})

export const versionsVanillaAssetsIssue = issue({
	id: 'versions-vanilla-assets',
	title: 'Vanilla assets',
	category: 'Versions',
	locations: [issueLocation('versions')],
	message: vanillaAssetsMessage,
	suggestedStatus: 'rejected',
})

export const versionsRedistLibsIssue = issue({
	id: 'versions-redist-libs',
	title: 'Redistributed libraries',
	category: 'Versions',
	locations: [issueLocation('versions')],
	message: redistLibsMessage,
	suggestedStatus: 'rejected',
})

const incorrectProjectTypeMessages: Record<string, string> = {
	modpack: incorrectProjectTypeModpackMessage,
	resourcepack: incorrectProjectTypeResourcepackMessage,
	datapack: incorrectProjectTypeDatapackMessage,
	'datapack-with-rp-primary': incorrectProjectTypeDatapackWithRpPrimaryMessage,
}

export const versionsIncorrectProjectTypeIssue = issue({
	id: 'versions-incorrect-project-type',
	title: 'Incorrect project type',
	category: 'Versions',
	locations: [issueLocation('versions')],
	message: ({ getSelectValue }) =>
		incorrectProjectTypeMessages[getSelectValue('versions-type')] ?? '',
	suggestedStatus: 'rejected',
})

const alternateVersionsMessages: Record<string, string> = {
	primary: alternateVersionsPrimaryMessage,
	additional: alternateVersionsAdditionalMessage,
	mono: alternateVersionsMonoMessage,
	server: alternateVersionsServerMessage,
	'server-additional': alternateVersionsServerAdditionalMessage,
	zip: alternateVersionsZipMessage,
}

export const versionsAlternateVersionsIssue = issue({
	id: 'versions-alternate-versions',
	title: 'Alternate versions',
	category: 'Versions',
	locations: [issueLocation('versions')],
	message: ({ getSelectValue }) =>
		alternateVersionsMessages[getSelectValue('versions-distribution')] ?? '',
	suggestedStatus: 'rejected',
})

export const versionsUnsupportedIssue = issue({
	id: 'versions-unsupported',
	title: 'Unsupported versions',
	category: 'Versions',
	locations: [issueLocation('versions')],

	message: ({ getTextValue, selected }) => {
		const { toggleIds } = selected
		if (
			toggleIds.includes('versions-unsupported-invalid-type') &&
			getTextValue('versions-invalid-type') != ''
		) {
			return unsupportedMessage.replaceAll('%INVALID_TYPE%', () =>
				getTextValue('versions-invalid-type'),
			)
		}
		if (toggleIds.includes('versions-unsupported-paid')) {
			return unsupportedPaidMessage
		}
		if (toggleIds.includes('versions-unsupported-fake-fps')) {
			return unsupportedFakeFpsMessage
		}
		if (toggleIds.includes('versions-unsupported-non-functional')) {
			return unsupportedNonFunctionalMessage
		}
		return unsupportedMessage.replaceAll('%INVALID_TYPE%', 'this type of content')
	},
	suggestedStatus: ({ selected }) =>
		selected.toggleIds.includes('versions-unsupported-fake-fps') ? 'flagged' : 'rejected',
})

export const metadataDependenciesIssue = issue({
	id: 'metadata-dependencies',
	title: 'Incorrect dependencies',
	category: 'Metadata',
	locations: [issueLocation('versions')],
	message: dependenciesMessage,
	suggestedStatus: 'flagged',
})

export const versionsReviewPanel = panel({
	title: 'Versions',
	hint: "Are this project's files correct?",
	icon: VersionIcon,
	guidanceUrl:
		'https://www.notion.so/2e15ee711bf080e4a41df61bbab49892#2e25ee711bf0804bad38e9055951ff31',
	shown: (ctx) => !ctx.projectV3.minecraft_server,
}).content(
	toggle({
		issue: versionsIncorrectAdditionalFilesIssue,
		label: 'Incorrect additional files',
		shown: ({ versionsV3 }) => versionsV3?.some((version) => version.files.length > 1),
	}),
	toggle({
		issue: versionsVanillaAssetsIssue,
		label: 'Vanilla Assets',
		shown: ({ projectV3 }) => projectV3.project_types.includes('resourcepack'),
	}),
	toggle({
		issue: versionsRedistLibsIssue,
		label: 'Packed Libs',
		shown: ({ projectV3 }) =>
			projectV3.project_types.includes('mod') || projectV3.project_types.includes('plugin'),
	}),
	toggle({
		issue: versionsIncorrectProjectTypeIssue,
		label: 'Incorrect Project Type',
	}),
	toggle({
		issue: versionsAlternateVersionsIssue,
		label: 'Alternate Versions',
		shown: ({ projectV3, versionsV3 }) =>
			versionsV3.length > 1 ||
			versionsV3?.some((version) => version.files.length > 1) ||
			projectV3.project_types.includes('resourcepack') ||
			projectV3.loaders.includes('datapack'),
	}),
	toggle({
		issue: versionsUnsupportedIssue,
		label: 'Unsupported',
	}),
	toggle({
		issue: metadataDependenciesIssue,
		label: 'Dependencies',
	}),
	sourceRequiredToggle,
	sourceRequiredExtrasSection,
	section({
		shown: (ctx) => ctx.selected.issueIds.includes(versionsIncorrectProjectTypeIssue.id),
	}).content(
		select({
			issue: versionsIncorrectProjectTypeIssue,
			id: 'versions-type',
			label: 'Correct Project Type',
			required: true,
			placeholder: 'Unknown',
			options: [
				{ value: 'modpack', label: 'Modpack' },
				{ value: 'resourcepack', label: 'Resource Pack' },
				{ value: 'datapack', label: 'Data Pack' },
				{ value: 'datapack-with-rp-primary', label: 'DP with RP Primary File' },
			],
		}),
	),
	section({
		shown: (ctx) => ctx.selected.issueIds.includes(versionsAlternateVersionsIssue.id),
	}).content(
		select({
			issue: versionsAlternateVersionsIssue,
			id: 'versions-distribution',
			label: 'Distribution Type',
			required: true,
			placeholder: 'Unknown',
			options: [
				{
					value: 'primary',
					label: 'Primary Files',
					shown: ({ versionsV3 }) => versionsV3.length > 1,
				},
				{
					value: 'additional',
					label: 'Additional Files',
					shown: ({ versionsV3 }) => versionsV3?.some((version) => version.files.length > 1),
				},
				{
					value: 'mono',
					label: 'Monofile',
					shown: ({ projectV3 }) =>
						projectV3.project_types.includes('resourcepack') ||
						projectV3.loaders.includes('datapack'),
				},
				{
					value: 'server',
					label: 'Server Files (Primary Files)',
					shown: ({ projectV3, versionsV3 }) =>
						projectV3.project_types.includes('modpack') && versionsV3.length > 1,
				},
				{
					value: 'server-additional',
					label: 'Server Files (Additional Files)',
					shown: ({ projectV3, versionsV3 }) =>
						projectV3.project_types.includes('modpack') &&
						versionsV3?.some((version) => version.files.length > 1),
				},
				{
					value: 'zip',
					label: 'mods.zip',
					shown: ({ projectV3, versionsV3 }) =>
						projectV3.project_types.includes('modpack') &&
						versionsV3?.some((version) => version.files.length > 1),
				},
			],
		}),
	),
	section({
		label: 'Why is this content unsupported?',
		shown: (ctx) => ctx.selected.issueIds.includes(versionsUnsupportedIssue.id),
	}).content(
		toggle({
			issue: versionsUnsupportedIssue,
			id: 'versions-unsupported-paid',
			label: 'Paid Content',
			unselectToggles: [
				'versions-unsupported-non-functional',
				'versions-unsupported-fake-fps',
				'versions-unsupported-invalid-type',
			],
			issueCardDisplay: {
				label: 'Paid Content',
				group: 'versions-unsupported',
			},
		}),
		toggle({
			issue: versionsUnsupportedIssue,
			id: 'versions-unsupported-non-functional',
			label: 'Non-Functional',
			unselectToggles: [
				'versions-unsupported-paid',
				'versions-unsupported-fake-fps',
				'versions-unsupported-invalid-type',
			],
			issueCardDisplay: {
				label: 'Non-Functional',
				group: 'versions-unsupported',
			},
		}),
		toggle({
			issue: versionsUnsupportedIssue,
			id: 'versions-unsupported-fake-fps',
			label: 'Fake FPS',
			unselectToggles: [
				'versions-unsupported-paid',
				'versions-unsupported-non-functional',
				'versions-unsupported-invalid-type',
			],
			issueCardDisplay: {
				label: 'Fake FPS',
				group: 'versions-unsupported',
			},
		}),
		toggle({
			issue: versionsUnsupportedIssue,
			id: 'versions-unsupported-invalid-type',
			label: 'Invalid Type',
			unselectToggles: [
				'versions-unsupported-paid',
				'versions-unsupported-non-functional',
				'versions-unsupported-fake-fps',
			],
			issueCardDisplay: {
				label: 'Invalid Type',
				group: 'versions-unsupported',
			},
		}),
		section({
			shown: (ctx) => ctx.selected.toggleIds.includes('versions-unsupported-invalid-type'),
		}).content(
			text({
				issue: versionsUnsupportedIssue,
				id: 'versions-invalid-type',
				label: 'Unsupported Type',
			}),
		),
	),
)
