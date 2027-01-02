import { AlignLeftIcon } from '@modrinth/assets'

import { messageWithOptionalSuggestion } from '../../utils'
import clarity from '../messages/checklist/messages/summary/clarity/clarity.md'
import clarityPerformanceMessage from '../messages/checklist/messages/summary/clarity/clarity-performance.md'
import formatting from '../messages/checklist/messages/summary/formatting.md'
import insufficient from '../messages/checklist/messages/summary/insufficient.md'
import insufficientUnfinishedMessage from '../messages/checklist/messages/summary/insufficient/unfinished.md'
import nonEnglish from '../messages/checklist/messages/summary/non-english.md'
import repeatIp from '../messages/checklist/messages/summary/repeat-ip.md'
import { issue, panel, section, textarea, toggle } from './component-builders/builders'
import { issueTargets } from './component-builders/targets'

const panelCategory = 'Summary'

export const issueTargetModifySummaryWithOptionalSuggestion = issueTargets.modifySummary(
	({ getTextValue }) => {
		const suggestion = getTextValue('summary-suggestion')
		return suggestion.trim() ? suggestion : undefined
	},
)

export const insufficientSummaryIssue = issue({
	id: 'summary-insufficient',
	title: 'Insufficient summary',
	category: panelCategory,
	actions: [issueTargetModifySummaryWithOptionalSuggestion],
	suggestedStatus: 'flagged',
	message: ({ getTextValue, selected }) => {
		let msg = insufficient

		if (selected.toggleIds.includes('summary-unfinished')) {
			msg += insufficientUnfinishedMessage
		}

		return messageWithOptionalSuggestion(msg, panelCategory, getTextValue('summary-suggestion'))
	},
})

export const summaryFormattingIssue = issue({
	id: 'summary-formatting',
	title: 'Invalid summary formatting',
	category: panelCategory,
	actions: [issueTargetModifySummaryWithOptionalSuggestion],
	suggestedStatus: 'flagged',
	message: ({ getTextValue }) =>
		messageWithOptionalSuggestion(formatting, panelCategory, getTextValue('summary-suggestion')),
})

export const nonEnglishSummaryIssue = issue({
	id: 'summary-non-english',
	title: 'Non-English summary',
	category: panelCategory,
	actions: [issueTargetModifySummaryWithOptionalSuggestion],
	suggestedStatus: 'flagged',
	message: ({ getTextValue }) =>
		messageWithOptionalSuggestion(nonEnglish, panelCategory, getTextValue('summary-suggestion')),
})

export const summaryClarityIssue = issue({
	id: 'summary-clarity',
	title: 'Unclear summary',
	category: panelCategory,
	actions: [issueTargetModifySummaryWithOptionalSuggestion],
	suggestedStatus: 'flagged',
	message: ({ getTextValue, selected }) => {
		let msg = clarity

		if (selected.toggleIds.includes('summary-clarity-performance-claims')) {
			msg += `\n\n${clarityPerformanceMessage}`
		}

		return messageWithOptionalSuggestion(msg, panelCategory, getTextValue('summary-suggestion'))
	},
})

export const summaryRepeatsIpIssue = issue({
	id: 'summary-repeat-ip',
	title: 'Summary repeats the server address',
	category: panelCategory,
	actions: [issueTargetModifySummaryWithOptionalSuggestion],
	suggestedStatus: 'flagged',
	message: ({ getTextValue }) =>
		messageWithOptionalSuggestion(repeatIp, panelCategory, getTextValue('summary-suggestion')),
})

export const summaryReviewPanel = panel({
	title: panelCategory,
	hint: "Is the project's summary sufficient?",
	icon: AlignLeftIcon,
	guidanceUrl:
		'https://www.notion.so/2e15ee711bf080e4a41df61bbab49892#2e15ee711bf080bfb5e5c7c6211c693b',
}).content(
	section().content(
		toggle({
			label: 'Insufficient',
			issue: insufficientSummaryIssue,
		}),
		toggle({
			label: 'Formatting',
			issue: summaryFormattingIssue,
		}),
		toggle({
			label: 'Non-english',
			issue: nonEnglishSummaryIssue,
			shown: (ctx) =>
				!ctx.projectV3.minecraft_java_server ||
				!!ctx.projectV3.minecraft_server?.languages?.includes('en'),
		}),
		toggle({
			label: 'Repeat of IP',
			issue: summaryRepeatsIpIssue,
			shown: (ctx) => !!ctx.projectV3.minecraft_server,
		}),
		toggle({
			label: 'Clarity',
			issue: summaryClarityIssue,
		}),
	),
	section({
		label: 'Why is this Summary Insufficient?',
		shown: ({ selected }) => selected.issueIds.includes(insufficientSummaryIssue.id),
	}).content(
		toggle({
			label: 'Unfinished',
			id: 'summary-unfinished',
			issueCardDisplay: { label: 'Unfinished' },
			issue: insufficientSummaryIssue,
		}),
	),
	section({
		label: 'Why is this Summary misleading?',
		shown: ({ selected }) => selected.issueIds.includes(summaryClarityIssue.id),
	}).content(
		toggle({
			label: 'Performance Claims',
			id: 'summary-clarity-performance-claims',
			issueCardDisplay: { group: 'Unclear Summary', label: 'Performance Claims' },
			issue: summaryClarityIssue,
		}),
	),
	section({
		shown: ({ selected }) =>
			selected.issueIds.some((id) =>
				[
					insufficientSummaryIssue.id,
					summaryFormattingIssue.id,
					nonEnglishSummaryIssue.id,
					summaryRepeatsIpIssue.id,
					summaryClarityIssue.id,
				].includes(id),
			),
	}).content(
		textarea({
			id: 'summary-suggestion',
			label: 'Suggestion',
			maxlength: 256,
			rows: 3,
		}),
	),
)
