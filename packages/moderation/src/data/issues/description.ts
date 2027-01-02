import { LibraryIcon } from '@modrinth/assets'

import clarity from '../messages/checklist/messages/description/clarity/clarity.md'
import clarityExternalContent from '../messages/checklist/messages/description/clarity/clarity-external-content.md'
import clarityExternalContentPaid from '../messages/checklist/messages/description/clarity/clarity-external-content-paid.md'
import clarityPerformance from '../messages/checklist/messages/description/clarity/clarity-performance.md'
import clarityUpcoming from '../messages/checklist/messages/description/clarity/clarity-upcoming.md'
import headersAsBody from '../messages/checklist/messages/description/headers-as-body.md'
import imageOnly from '../messages/checklist/messages/description/image-only.md'
import insufficientPacks from '../messages/checklist/messages/description/insufficient/default/packs.md'
import insufficientProjects from '../messages/checklist/messages/description/insufficient/default/projects.md'
import insufficientServers from '../messages/checklist/messages/description/insufficient/default/servers.md'
import insufficientHeader from '../messages/checklist/messages/description/insufficient/header.md'
import fork from '../messages/checklist/messages/description/insufficient/piece/fork.md'
import spoilerGuide from '../messages/checklist/messages/description/insufficient/piece/spoiler-guide.md'
import spoilers from '../messages/checklist/messages/description/insufficient/piece/spoilers.md'
import unfinished from '../messages/checklist/messages/description/insufficient/piece/unfinished.md'
import nonEnglish from '../messages/checklist/messages/description/non-english.md'
import nonEnglishServer from '../messages/checklist/messages/description/non-english-server.md'
import nonStandardText from '../messages/checklist/messages/description/non-standard-text.md'
import { issue, markdown, panel, section, toggle } from './component-builders/builders'
import { issueTargets } from './component-builders/targets'
import { rulesAiImagesIssue } from './rules'

export const insufficientDescriptionIssue = issue({
	id: 'description-insufficient',
	title: 'Insufficient description',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'flagged',
	message: ({ projectV3, selected, getMarkdownValue }) => {
		const { toggleIds } = selected
		const parts: string[] = []

		if (toggleIds.includes('description-custom')) {
			const custom = getMarkdownValue('description-explainer').trim()
			if (custom) parts.push(custom)
		}
		if (toggleIds.includes('description-fork')) parts.push(fork.trim())
		if (toggleIds.includes('description-unfinished')) parts.push(unfinished.trim())
		if (toggleIds.includes('description-spoilers')) parts.push(spoilers.trim())

		if (!parts.length) {
			if (projectV3.minecraft_java_server) {
				parts.push(insufficientServers.trim())
			} else if (projectV3.project_types.includes('modpack')) {
				parts.push(insufficientPacks.trim())
			} else {
				parts.push(insufficientProjects.trim())
			}
		}

		if (toggleIds.includes('description-spoilers')) parts.push(spoilerGuide.trim())

		return [insufficientHeader.trim(), ...parts].join('\n\n')
	},
})

export const nonEnglishDescriptionIssue = issue({
	id: 'description-non-english',
	title: 'Non-English description',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'flagged',
	message: ({ projectV3 }) => (projectV3.minecraft_java_server ? nonEnglishServer : nonEnglish),
})

export const descriptionHeadersAsBodyIssue = issue({
	id: 'description-headers-as-body',
	title: 'Headers used as body text',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'flagged',
	message: headersAsBody,
})

export const imageOnlyDescriptionIssue = issue({
	id: 'description-image-only',
	title: 'Image-only description',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'flagged',
	message: imageOnly,
})

export const nonStandardDescriptionTextIssue = issue({
	id: 'description-non-standard-text',
	title: 'Non-standard description text',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'flagged',
	message: nonStandardText,
})

export const unclearDescriptionIssue = issue({
	id: 'description-clarity',
	title: 'Unclear or misleading description',
	category: 'Description',
	actions: [issueTargets.modifyDescription()],
	suggestedStatus: 'rejected',
	message: ({ selected }) => {
		const toggleIds = selected.toggleIds
		let msg = clarity
		if (toggleIds.includes('description-clarity-external-content')) {
			msg = clarityExternalContent
			if (toggleIds.includes('description-clarity-external-content-paid')) {
				msg += '\n\n' + clarityExternalContentPaid
			}
		} else if (toggleIds.includes('description-clarity-upcoming')) {
			msg = clarityUpcoming
		}
		if (toggleIds.includes('description-clarity-performance-claims')) {
			msg += '\n\n' + clarityPerformance
		}
		return msg
	},
})

export const descriptionReviewPanel = panel({
	title: 'Description',
	hint: 'Is the description sufficient, accurate, and accessible?',
	icon: LibraryIcon,
	guidanceUrl:
		'https://www.notion.so/2e15ee711bf080e4a41df61bbab49892#2e15ee711bf080508042e70089dd787e',
}).content(
	toggle({
		label: 'Insufficient',
		issue: insufficientDescriptionIssue,
	}),
	toggle({
		label: 'Non-English',
		issue: nonEnglishDescriptionIssue,
		shown: ({ projectV3 }) =>
			!projectV3.minecraft_java_server || !!projectV3.minecraft_server?.languages?.includes('en'),
	}),
	toggle({
		label: 'Headers as body text',
		issue: descriptionHeadersAsBodyIssue,
	}),
	toggle({
		label: 'Image-only',
		issue: imageOnlyDescriptionIssue,
	}),
	toggle({
		label: 'Non-standard text',
		issue: nonStandardDescriptionTextIssue,
	}),
	toggle({
		label: 'Unclear / Misleading',
		issue: unclearDescriptionIssue,
		id: 'description-clarity',
	}),
	toggle({
		label: 'AI Images',
		issue: rulesAiImagesIssue,
		id: 'description-ai-images',
		issueCardDisplay: {
			group: 'AI images',
			label: 'Description',
		},
	}),
	section({
		label: 'Why is this Description Insufficient?',
		shown: ({ selected }) => selected.issueIds.includes(insufficientDescriptionIssue.id),
	}).content(
		toggle({
			label: 'Custom',
			id: 'description-custom',
			issueCardDisplay: { label: 'Custom' },
			issue: insufficientDescriptionIssue,
		}),
		toggle({
			label: 'Fork',
			id: 'description-fork',
			issueCardDisplay: { label: 'Fork' },
			issue: insufficientDescriptionIssue,
		}),
		toggle({
			label: 'Unfinished',
			id: 'description-unfinished',
			issueCardDisplay: { label: 'Unfinished' },
			issue: insufficientDescriptionIssue,
		}),
		toggle({
			label: 'Spoilers',
			id: 'description-spoilers',
			issueCardDisplay: { label: 'Spoilers' },
			issue: insufficientDescriptionIssue,
		}),
	),
	section({
		shown: ({ selected }) =>
			selected.issueIds.includes(insufficientDescriptionIssue.id) &&
			selected.toggleIds.includes('description-custom'),
	}).content(
		markdown({
			label: 'How can the author improve their description?',
			issue: insufficientDescriptionIssue,
			id: 'description-explainer',
			required: true,
		}),
	),
	section({
		label: 'Why is this Description misleading?',
		shown: ({ selected }) => selected.toggleIds.includes('description-clarity'),
	}).content(
		toggle({
			label: 'Performance Claims',
			id: 'description-clarity-performance-claims',
			issueCardDisplay: { group: 'Unclear Description', label: 'Performance Claims' },
			issue: unclearDescriptionIssue,
		}),
		toggle({
			label: 'Exclusive External Content',
			id: 'description-clarity-external-content',
			issueCardDisplay: { group: 'Unclear Description', label: 'External Content' },
			issue: unclearDescriptionIssue,
			unselectToggles: ['description-clarity-upcoming'],
		}),
		toggle({
			label: 'Upcoming Content',
			id: 'description-clarity-upcoming',
			issueCardDisplay: { group: 'Unclear Description', label: 'Upcoming' },
			issue: unclearDescriptionIssue,
			unselectToggles: ['description-clarity-external-content'],
		}),
		section({
			label: 'Nature of External Content?',
			shown: ({ selected }) => selected.toggleIds.includes('description-clarity-external-content'),
		}).content(
			toggle({
				label: 'Paid Content',
				id: 'description-clarity-external-content-paid',
				issueCardDisplay: { group: 'Unclear Description', label: 'Paid External Content' },
				issue: unclearDescriptionIssue,
			}),
		),
	),
)
