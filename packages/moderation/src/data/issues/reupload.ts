import { CopyrightIcon } from '@modrinth/assets'

import { projectHasCustomServerModpack } from '../../utils'
import customPackProhibitedMessage from '../messages/checklist/messages/reupload/custom-pack-prohibited.md'
import customPackVerificationMessage from '../messages/checklist/messages/reupload/custom-pack-verification.md'
import customPackVerificationListMessage from '../messages/checklist/messages/reupload/custom-pack-verification/list.md'
import forkMonetizationMessage from '../messages/checklist/messages/reupload/fork-monetization.md'
import identityVerificationMessage from '../messages/checklist/messages/reupload/identity-verification.md'
import identityVerificationServerMessage from '../messages/checklist/messages/reupload/identity-verification-server.md'
import insufficientForkMessage from '../messages/checklist/messages/reupload/insufficient-fork.md'
import missingAttributionMessage from '../messages/checklist/messages/reupload/missing-attribution.md'
import requestProofMessage from '../messages/checklist/messages/reupload/request-proof.md'
import requestProofServerMessage from '../messages/checklist/messages/reupload/request-proof-server.md'
import reuploadMessage from '../messages/checklist/messages/reupload/reupload.md'
import selfReuploadMessage from '../messages/checklist/messages/reupload/self-reupload.md'
import unclearForkMessage from '../messages/checklist/messages/reupload/unclear-fork.md'
import { issue, markdown, panel, section, text, toggle } from './component-builders/builders'
import { issueLocation } from './component-builders/locations'
import { issueTargets } from './component-builders/targets'

export const reuploadReuploadIssue = issue({
	id: 'reupload-reupload',
	title: 'Reuploads are forbidden',
	category: 'Project wide',
	message: ({ getTextValue }) => {
		const msg = reuploadMessage

		if (!getTextValue('reupload-original-project') && !getTextValue('reupload-original-author')) {
			return msg.replaceAll('%ORIGINAL_PROJECT%%ORIGINAL_AUTHOR%', 'from other creators')
		} else if (
			getTextValue('reupload-original-project') &&
			!getTextValue('reupload-original-author')
		) {
			return msg
				.replaceAll('%ORIGINAL_PROJECT%', () => `from ${getTextValue('reupload-original-project')}`)
				.replaceAll('%ORIGINAL_AUTHOR%', '')
		} else if (
			!getTextValue('reupload-original-project') &&
			getTextValue('reupload-original-author')
		) {
			return msg
				.replaceAll('%ORIGINAL_PROJECT%', '')
				.replaceAll('%ORIGINAL_AUTHOR%', () => `by ${getTextValue('reupload-original-author')}`)
		} else {
			return msg
				.replaceAll('%ORIGINAL_PROJECT%', () => `from ${getTextValue('reupload-original-project')}`)
				.replaceAll('%ORIGINAL_AUTHOR%', () => ` by ${getTextValue('reupload-original-author')}`)
		}
	},
	suggestedStatus: 'rejected',
})

export const reuploadUnclearForkIssue = issue({
	id: 'reupload-unclear-fork',
	title: 'Unclear fork',
	category: 'Project wide',
	message: unclearForkMessage,
	suggestedStatus: 'rejected',
	actions: [issueTargets.acknowledge('reply')],
})

export const reuploadInsufficientForkIssue = issue({
	id: 'reupload-insufficient-fork',
	title: 'Insufficient fork',
	category: 'Project wide',
	message: insufficientForkMessage,
	suggestedStatus: 'rejected',
})

export const reuploadRequestProofIssue = issue({
	id: 'reupload-request-proof',
	title: 'Proof of permissions',
	category: 'Project wide',
	message: requestProofMessage,
	suggestedStatus: 'rejected',
	actions: [issueTargets.acknowledge('reply')],
})

export const reuploadIdentityVerificationIssue = issue({
	id: 'reupload-identity-verification',
	title: 'Identity verification',
	category: 'Project wide',
	message: ({ getTextValue }) =>
		identityVerificationMessage.replaceAll('%PLATFORM%', () => getTextValue('reupload-platform')),
	suggestedStatus: 'rejected',
})

export const reuploadIdentityVerificationServerIssue = issue({
	id: 'reupload-identity-verification-server',
	title: 'Server identity verification',
	category: 'Project wide',
	message: ({ getTextValue }) => {
		const msg = identityVerificationServerMessage
		const contact = getTextValue('server-contact') || getTextValue('reupload-contact')
		if (contact.length > 0) {
			return msg.replaceAll('%CONTACT%', () => `, such as \`${contact}\``)
		}
		return msg.replaceAll('%CONTACT%', '')
	},
	suggestedStatus: 'rejected',
})

export const reuploadRequestProofServerIssue = issue({
	id: 'reupload-request-proof-server',
	title: 'Server proof of permissions',
	category: 'Project wide',
	message: requestProofServerMessage,
	suggestedStatus: 'rejected',
})

export const reuploadCustomPackProhibitedIssue = issue({
	id: 'reupload-custom-pack-prohibited',
	title: 'Prohibited custom modpack',
	category: 'Project wide',
	message: ({ getMarkdownValue }) =>
		customPackProhibitedMessage.replaceAll(
			'%OVERRIDES%',
			() => getMarkdownValue('server-overrides') || getMarkdownValue('reupload-overrides'),
		),
	suggestedStatus: 'rejected',
})

export const reuploadMissingAttributionIssue = issue({
	id: 'reupload-missing-attribution',
	locations: [issueLocation('disclosures')],
	title: 'Missing attribution',
	category: 'Project wide',
	message: missingAttributionMessage,
	suggestedStatus: 'rejected',
})

export const reuploadForkMonetizationIssue = issue({
	id: 'reupload-fork-monetization',
	locations: [issueLocation('disclosures')],
	title: 'Fork monetization',
	category: 'Project wide',
	message: forkMonetizationMessage,
	suggestedStatus: 'rejected',
})

export const reuploadCustomPackVerificationIssue = issue({
	id: 'reupload-custom-pack-verification',
	title: 'Custom modpack verification',
	category: 'Project wide',
	message: ({ selected, getMarkdownValue }) =>
		[
			customPackVerificationMessage,
			selected.toggleIds.includes('reupload-list') || selected.toggleIds.includes('server-list')
				? customPackVerificationListMessage.replaceAll(
						'%OVERRIDES%',
						() => getMarkdownValue('server-overrides') || getMarkdownValue('reupload-overrides'),
					)
				: '',
		].join('\n'),
	suggestedStatus: 'rejected',
})

export const reuploadSelfReuploadIssue = issue({
	id: 'reupload-self-reupload',
	title: 'Duplicate Content',
	category: 'Project wide',
	message: selfReuploadMessage,
	suggestedStatus: 'rejected',
})

export const reuploadReviewPanel = panel({
	title: 'Reupload',
	hint: 'Does the author have proper permissions to post this project?',
	icon: CopyrightIcon,
	guidanceUrl:
		'https://www.notion.so/2e15ee711bf080e4a41df61bbab49892#2e35ee711bf080d1a0a2cda3ff2ce997',
}).content(
	toggle({
		issue: reuploadReuploadIssue,
		label: 'Re-upload',
		shown: (ctx) => !ctx.projectV3.minecraft_server,
	}),
	toggle({
		issue: reuploadUnclearForkIssue,
		label: 'Unclear Fork',
		shown: (ctx) => !ctx.projectV3.minecraft_server,
	}),
	toggle({
		issue: reuploadInsufficientForkIssue,
		label: 'Insufficient Fork',
		shown: (ctx) => !ctx.projectV3.minecraft_server,
	}),
	toggle({
		issue: reuploadRequestProofIssue,
		label: 'Proof of permissions',
	}),
	toggle({
		issue: reuploadIdentityVerificationIssue,
		label: 'Verify Identity',
		shown: (ctx) => !ctx.projectV3.minecraft_server,
	}),
	toggle({
		issue: reuploadIdentityVerificationServerIssue,
		label: 'Verify Identity',
		shown: (ctx) => !!ctx.projectV3.minecraft_server,
	}),
	toggle({
		issue: reuploadRequestProofServerIssue,
		label: 'Reuploaded pack',
		shown: (ctx) => projectHasCustomServerModpack(ctx.projectV3),
	}),
	toggle({
		issue: reuploadCustomPackProhibitedIssue,
		label: 'Forbidden Overrides',
		shown: (ctx) => projectHasCustomServerModpack(ctx.projectV3),
	}),
	toggle({
		issue: reuploadMissingAttributionIssue,
		label: 'Missing Attribution',
	}),
	toggle({
		issue: reuploadForkMonetizationIssue,
		label: 'Fork Monetization',
	}),
	toggle({
		issue: reuploadCustomPackVerificationIssue,
		label: 'Override verification',
		shown: (ctx) => projectHasCustomServerModpack(ctx.projectV3),
	}),
	toggle({
		issue: reuploadSelfReuploadIssue,
		label: 'Duplicate Content',
		shown: (ctx) => !ctx.projectV3.minecraft_server,
	}),
	section({
		shown: (ctx) =>
			ctx.selected.issueIds.includes(reuploadReuploadIssue.id) && !ctx.projectV3.minecraft_server,
	}).content(
		text({
			issue: reuploadReuploadIssue,
			id: 'reupload-original-project',
			label: 'Original Project Title',
			required: false,
		}),
		text({
			issue: reuploadReuploadIssue,
			id: 'reupload-original-author',
			label: 'Original project Author',
			required: false,
		}),
	),
	section({
		shown: (ctx) =>
			ctx.selected.issueIds.includes(reuploadIdentityVerificationIssue.id) &&
			!ctx.projectV3.minecraft_server,
	}).content(
		text({
			issue: reuploadIdentityVerificationIssue,
			id: 'reupload-platform',
			label: 'Where else can the project be found?',
			required: true,
		}),
	),
	section({
		shown: (ctx) =>
			ctx.selected.issueIds.includes(reuploadIdentityVerificationServerIssue.id) &&
			!!ctx.projectV3.minecraft_server,
	}).content(
		text({
			issue: reuploadIdentityVerificationServerIssue,
			id: 'reupload-contact',
			label: 'Known public contact method',
			required: false,
		}),
	),

	section({
		shown: (ctx) =>
			ctx.selected.issueIds.includes(reuploadCustomPackProhibitedIssue.id) &&
			projectHasCustomServerModpack(ctx.projectV3),
	}).content(
		markdown({
			issue: reuploadCustomPackProhibitedIssue,
			id: 'reupload-overrides',
			label: 'Forbidden overrides list',
			required: true,
		}),
	),

	section({
		shown: (ctx) =>
			ctx.selected.issueIds.includes(reuploadCustomPackVerificationIssue.id) &&
			projectHasCustomServerModpack(ctx.projectV3),
	}).content(
		toggle({
			issue: reuploadCustomPackVerificationIssue,
			label: 'List overrides?',
			id: 'reupload-list',
			issueCardDisplay: {
				label: 'Reupload: List overrides?',
			},
		}),
		section({
			shown: ({ selected }) => selected.toggleIds.includes('reupload-list'),
		}).content(
			markdown({
				issue: reuploadCustomPackVerificationIssue,
				id: 'reupload-overrides',
				label: 'Add list of overrides.',
				required: false,
			}),
		),
	),
)
