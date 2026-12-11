import type { Labrinth } from '@modrinth/api-client'
import { moderationSettings } from '@modrinth/moderation'
import { IssuePriority } from '@modrinth/moderation/src/data/issues'
import { injectModrinthClient, injectNotificationManager } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'
import { computed, nextTick, onScopeDispose, ref, watch } from 'vue'

import {
	flattenFileReports,
	getTechReviewState,
} from '~/components/project-review/tech-review/helpers'
import type MaliciousSummaryModal from '~/components/ui/moderation/MaliciousSummaryModal.vue'
import type { UnsafeFile } from '~/components/ui/moderation/MaliciousSummaryModal.vue'
import { useAuthState } from '~/composables/auth'
import { useModerationSettings } from '~/composables/moderation'
import { sendThreadReply, type ThreadReply } from '~/helpers/thread-issues'
import { isStaff } from '~/helpers/users.js'

import { injectProjectReviewPageContext } from './index'
import {
	applyReviewDecision,
	type ReviewDecision,
	type ReviewDecisionAction,
	reviewDecisionStates,
	ReviewIssuesError,
} from './review-decision'
import { ReviewLockError } from './review-lock'
import type { createReviewMessages } from './review-messages'
import type { createReviewPanels } from './review-panels'
import type { createReviewPreviousIssues } from './review-previous-issues'
import type { createReviewSession } from './review-session'

type ReviewEditorMode = 'reply' | 'note'
type NewThreadIssues = Labrinth.Threads.v3.NewThreadIssues

export { injectReviewSubmission, provideReviewSubmission } from './review-submission-context'

export function createReviewSubmission(
	messages: ReturnType<typeof createReviewMessages>,
	panels: ReturnType<typeof createReviewPanels>,
	session: ReturnType<typeof createReviewSession>,
	previousIssues: ReturnType<typeof createReviewPreviousIssues>,
) {
	const client = injectModrinthClient()
	const queryClient = useQueryClient()

	const { addNotification } = injectNotificationManager()
	const auth = useAuthState()
	const settings = useModerationSettings()
	const sendIssuesAsThreadMessage = computed(() =>
		settings.value.get(moderationSettings.General.SendIssuesAsThreadMessage),
	)
	const {
		project,
		organization,
		members,
		threadQuery,
		disclosures,
		lock,
		reportsQuery,
		reports,
		decisions,
	} = injectProjectReviewPageContext()
	const maliciousSummaryModal = ref<InstanceType<typeof MaliciousSummaryModal>>()
	const maliciousSummaryFiles = ref<UnsafeFile[]>([])
	const maliciousFiles = computed<UnsafeFile[]>(() => {
		const current = project.value
		const owner = organization.value
			? { id: organization.value.id, name: organization.value.name }
			: members.value.find((member) => member.is_owner)?.user
		if (!current || !owner) return []
		return reports.value
			.filter((report) =>
				report.issues.some((issue) =>
					issue.details.some(
						(detail) =>
							detail.severity !== 'hidden' &&
							decisions.getDetailDecision(detail.id, detail.status) === 'malware',
					),
				),
			)
			.map((file) => ({
				file,
				projectName: current.name,
				projectId: current.id,
				userId: owner.id,
				username: 'username' in owner ? owner.username : owner.name,
			}))
	})

	async function showMaliciousSummary(files = maliciousFiles.value) {
		if (!files.length) return
		maliciousSummaryFiles.value = [...files]
		await nextTick()
		await maliciousSummaryModal.value?.show()
	}

	const techReviewState = computed(() =>
		getTechReviewState(
			reports.value,
			reportsQuery.data.value?.in_tech_review ?? false,
			decisions.getDetailDecision,
		),
	)
	const inTechReview = computed(() => techReviewState.value.inTechReview)
	const techReviewMode = computed(() =>
		settings.value.get(moderationSettings.General.TechReviewMode),
	)
	const techReviewIssueIds = computed(
		() =>
			new Set(
				panels.availableIssues.value
					.filter(({ category }) => category === 'Tech review')
					.map(({ id }) => id),
			),
	)
	const draft = ref('')
	const uploadedImages = ref<string[]>([])
	let disposed = false
	watch(
		() => project.value?.id,
		() => {
			draft.value = ''
			uploadedImages.value = []
		},
		{ flush: 'sync' },
	)
	onScopeDispose(() => {
		disposed = true
	})

	function assertCurrent(id: string) {
		if (disposed || project.value?.id !== id)
			throw new Error('The selected project changed. Review it again.')
	}

	function selectedIssues(): NewThreadIssues | undefined {
		const selected: Labrinth.Threads.v3.NewThreadIssue[] = [...previousIssues.recreatedIssues.value]
		const previousIds = previousIssues.associatedIssueIds.value
		const titles = new Map(panels.availableIssues.value.map(({ id, title }) => [id, title]))
		for (const { id, facets, locations } of panels.activeIssues.value) {
			if (previousIds.has(id)) continue
			const custom = panels.customIssues.value.find((issue) => issue.id === id)?.custom
			selected.push({
				why: {
					issue_id: custom?.id.trim() ?? id,
					...(custom ? { custom: { priority: custom.priority } } : {}),
					locations,
					title: titles.get(id) ?? id,
					message: messages.issueMessage(id),
					selection: panels.issueSelection(id),
				},
				facets,
			})
		}
		const [first, ...rest] = selected
		return first ? { issues: [first, ...rest] } : undefined
	}

	const issuesMessage = computed(() => {
		const previousIds = previousIssues.associatedIssueIds.value
		return [
			...previousIssues.appliedIssues.value.map((issue) => ({
				priority: previousIssues.cardIssue(issue).priority ?? IssuePriority.Default,
				message: previousIssues.reviewMessage(issue),
			})),
			...panels.activeIssues.value
				.filter(({ id }) => !previousIds.has(id))
				.map(({ id, issue }) => ({
					priority: issue.priority ?? IssuePriority.Default,
					message: messages.issueMessage(id),
				})),
		]
			.sort((a, b) => a.priority - b.priority)
			.map(({ message }) => message.trim())
			.filter(Boolean)
			.join('\n\n')
	})

	const submission = useMutation({
		mutationFn: async ({
			id,
			action,
			decision,
			reply,
			clearIssues,
			passTechReview,
		}: {
			id: string
			threadId: string
			action?: ReviewDecisionAction
			decision?: ReviewDecision
			reply?: ThreadReply
			clearIssues?: boolean
			passTechReview?: boolean
		}) => {
			assertCurrent(id)
			if (passTechReview || decision?.techReviewVerdict) {
				await lock.ensureEligible(id)
				const result = await reportsQuery.refetch()
				assertCurrent(id)
				lock.assertEligible(id)
				if (result.isError || !result.data)
					throw new Error('Could not verify technical-review reports.')
				const state = getTechReviewState(
					flattenFileReports(result.data.project_report?.versions ?? []),
					result.data.in_tech_review,
				)
				if (passTechReview && state.unsafe)
					throw new Error('Projects with unsafe traces cannot pass technical review.')
				if (state.pending)
					throw new Error('Review all pending traces before submitting technical review.')
			}
			const clearMessage = () => {
				assertCurrent(id)
				draft.value = ''
				uploadedImages.value = []
			}
			if (passTechReview) {
				const assertPass = () => {
					assertCurrent(id)
					lock.assertEligible(id)
					if (techReviewPassDisabledReason.value)
						throw new Error(techReviewPassDisabledReason.value)
				}
				assertPass()
				const facetIds = new Set(
					previousIssues.issues.value
						.filter((issue) => techReviewIssueIds.value.has(previousIssues.cardIssue(issue).id))
						.flatMap((issue) => issue.facets.map(({ id }) => id)),
				)
				const facetUpdates = previousIssues.facetUpdates.value.filter(
					({ id, data }) => facetIds.has(id) && data.moderator_verified,
				)
				for (const facet of facetUpdates) {
					assertPass()
					await client.labrinth.threads_v3.editIssueFacet(facet.id, facet.data)
				}
				assertPass()
				client.labrinth.tech_review_internal
					.submitProject(id, { verdict: 'safe' })
					.catch((error) => {
						addNotification({
							title: 'An error occurred',
							text: error instanceof Error ? error.message : String(error),
							type: 'error',
						})
					})
				if (reply) {
					await sendThreadReply(reply, client, () => {
						assertCurrent(id)
						lock.assertEligible(id)
					})
					clearMessage()
				}
				return
			}
			if (decision) {
				await lock.ensureEligible(id)
				const assertReview = () => {
					assertCurrent(id)
					lock.assertEligible(id)
				}
				await applyReviewDecision(decision, client, assertReview, clearMessage)
				if (action !== 'withdraw-from-review') session.clearProject(id)
			} else if (reply) {
				const issueIds = clearIssues ? panels.activeIssues.value.map(({ id }) => id) : []
				const appliedIssues = clearIssues ? [...previousIssues.appliedIssues.value] : []
				await sendThreadReply(reply, client, () => assertCurrent(id))
				clearMessage()
				for (const issue of appliedIssues) previousIssues.markNoLongerApplicable(issue)
				for (const issueId of issueIds) panels.removeIssue(issueId)
			}
		},
		onError: (error) => {
			addNotification({
				title:
					error instanceof ReviewIssuesError
						? error.mode === 'message'
							? 'Failed to send issues thread message'
							: 'Failed to create issues'
						: error instanceof ReviewLockError
							? 'Failed to submit review'
							: 'An error occurred',
				text: error instanceof Error ? error.message : String(error),
				type: 'error',
			})
		},
		onSettled: async (_, __, { id, threadId, passTechReview, decision }) => {
			await Promise.all([
				queryClient.invalidateQueries({ queryKey: ['project', 'v3', id] }),
				queryClient.invalidateQueries({ queryKey: ['project', 'v2', id] }),
				queryClient.invalidateQueries({ queryKey: ['project', id] }),
				queryClient.invalidateQueries({ queryKey: ['thread', threadId] }),
				...(passTechReview || decision?.techReviewVerdict
					? [
							queryClient.invalidateQueries({ queryKey: ['tech-review-project-report', id] }),
							queryClient.invalidateQueries({ queryKey: ['tech-reviews'] }),
						]
					: []),
			])
		},
	})

	const upload = useMutation({
		mutationFn: async ({ file, id }: { file: File; id: string }) => {
			const ext = file.type.split('/')[1]
			if (!['image/png', 'image/jpeg', 'image/gif', 'image/webp'].includes(file.type))
				throw new Error('Choose a PNG, JPEG, GIF, or WebP image.')
			if (file.size > 1024 * 1024) throw new Error('Images must be smaller than 1 MiB.')
			const response = await client.upload<{ id: string; url: string }>('/image', {
				api: 'labrinth',
				version: 3,
				file,
				params: { context: 'thread_message', ext },
			}).promise
			assertCurrent(id)
			uploadedImages.value = [...uploadedImages.value, response.id].slice(-10)
			return response.url
		},
		onError: (error) =>
			addNotification({
				title: 'An error occurred',
				text: error instanceof Error ? error.message : String(error),
				type: 'error',
			}),
	})
	const pending = computed(() => submission.isPending.value || upload.isPending.value)
	const submissionDisabledReason = computed(() => {
		if (!isStaff(auth.value.user)) return 'Only staff can submit project reviews.'
		if (!project.value) return 'Select a project before submitting a review.'
		if (threadQuery.data.value?.id !== project.value.thread_id)
			return 'Wait for the project thread to load.'
		if (submission.isPending.value) return 'Wait for the current submission to finish.'
		if (upload.isPending.value) return 'Wait for image uploads to finish.'
		return undefined
	})
	const canSubmit = computed(() => !submissionDisabledReason.value)
	const loadingAction = computed(() =>
		submission.isPending.value
			? submission.variables.value?.passTechReview
				? 'tech-review-pass'
				: submission.variables.value?.decision
					? (submission.variables.value.action ?? 'issues')
					: submission.variables.value?.reply?.privateMessage
						? 'note'
						: submission.variables.value?.clearIssues
							? 'reply-clear'
							: 'reply'
			: undefined,
	)
	async function submit(mode: ReviewEditorMode = 'reply', clearIssues = false) {
		const current = project.value
		if (!canSubmit.value || !current || !draft.value.trim()) return
		await submission
			.mutateAsync({
				id: current.id,
				threadId: current.thread_id,
				clearIssues: mode === 'reply' && clearIssues,
				reply: {
					threadId: current.thread_id,
					body: draft.value,
					images: [...uploadedImages.value],
					privateMessage: mode === 'note',
				},
			})
			.catch(() => undefined)
	}

	const approvalDisabledReason = computed(() => {
		if (!reportsQuery.isSuccess.value)
			return 'Technical-review status must be loaded before approving this project.'
		if (inTechReview.value)
			return 'This project is in technical review. Complete technical review before approving it.'
		if (techReviewState.value.unsafe)
			return 'This project has unsafe traces and cannot be approved.'
		if (previousIssues.hasUnresolvedFacets.value || panels.activeIssues.value.length > 0)
			return 'Verify all remaining fixes and remove new findings before approving this project.'
		return undefined
	})
	const canApprove = computed(() => !approvalDisabledReason.value)
	const techReviewRejectDisabledReason = computed(() => {
		if (!reportsQuery.isSuccess.value)
			return 'Technical-review reports must be loaded before submitting.'
		if (decisions.updatingDetails.size || decisions.updatingGlobalDetailKeys.size)
			return 'Wait for trace verdicts to finish saving.'
		if (techReviewState.value.pending)
			return 'Review all pending traces before submitting technical review.'
		return undefined
	})
	const techReviewPassDisabledReason = computed(() => {
		if (techReviewRejectDisabledReason.value) return techReviewRejectDisabledReason.value
		if (techReviewState.value.unsafe)
			return 'Projects with unsafe traces cannot pass technical review.'
		if (
			panels.activeIssues.value.some(({ id }) => techReviewIssueIds.value.has(id)) ||
			previousIssues.issues.value.some(
				(issue) =>
					techReviewIssueIds.value.has(previousIssues.cardIssue(issue).id) &&
					issue.facets.some((facet) => previousIssues.isFacetApplicable(issue, facet)),
			)
		)
			return 'Resolve remaining technical-review findings and remove new findings before passing.'
		return undefined
	})
	const canRejectTechReview = computed(
		() => canSubmit.value && !techReviewRejectDisabledReason.value,
	)
	const canPassTechReview = computed(() => canSubmit.value && !techReviewPassDisabledReason.value)

	async function submitTechReviewPass() {
		const current = project.value
		if (!current || !canPassTechReview.value) return false
		try {
			await submission.mutateAsync({
				id: current.id,
				threadId: current.thread_id,
				passTechReview: true,
				reply: draft.value.trim()
					? {
							threadId: current.thread_id,
							body: draft.value,
							images: [...uploadedImages.value],
							privateMessage: true,
						}
					: undefined,
			})
			return true
		} catch {
			return false
		}
	}

	const addIssuesDisabledReason = computed(() => {
		if (submissionDisabledReason.value) return submissionDisabledReason.value
		if (!(sendIssuesAsThreadMessage.value ? issuesMessage.value : selectedIssues()))
			return 'Select issues to add before submitting.'
		return undefined
	})
	const canAddIssues = computed(() => !addIssuesDisabledReason.value)

	async function submitReview(action?: ReviewDecisionAction, techReview = techReviewMode.value) {
		const current = project.value
		const thread = threadQuery.data.value
		if (!canSubmit.value || !current || !thread || messages.generating.value) return
		if (!action && !canAddIssues.value) return
		if (action === 'withdraw-from-review') {
			if (!current.in_review) return
			return submission
				.mutateAsync({
					id: current.id,
					threadId: current.thread_id,
					action,
					decision: {
						...reviewDecisionStates[action],
						projectId: current.id,
						threadId: current.thread_id,
						body: '',
						images: [],
						privateMessage: false,
						facetUpdates: [],
					},
				})
				.then(
					() => true,
					() => false,
				)
		}
		let mutationStarted = false
		try {
			if (disclosures.hasChanges.value || disclosures.saving.value)
				throw new Error('Save or reset your disclosure changes before changing the project status.')
			if (
				panels.validationErrors.value.some(
					({ issueId, key }) =>
						issueId === 'categories-inaccurate' && key === 'categories-remove-tags',
				)
			)
				throw new Error('Please select tags to remove for inaccurate tags issue.')
			if (panels.validationErrors.value.length)
				throw new Error('Complete the required review fields before submitting a review decision.')
			if (action === 'approve' && !canApprove.value) throw new Error(approvalDisabledReason.value)
			const techReviewVerdict = action === 'reject' && techReview ? 'unsafe' : undefined
			if (techReviewVerdict && techReviewRejectDisabledReason.value)
				throw new Error(techReviewRejectDisabledReason.value)
			const messageMode = sendIssuesAsThreadMessage.value
			const message = messageMode ? issuesMessage.value : undefined
			if (message && new TextEncoder().encode(message).length > 65536)
				throw new Error('The issues thread message must be no larger than 65,536 bytes.')
			const facetUpdates = action
				? previousIssues.facetUpdates.value
				: previousIssues.replacementFacetUpdates.value
			const applicableFacetIds = new Set(
				previousIssues.appliedIssues.value.flatMap((issue) =>
					issue.facets
						.filter((facet) => previousIssues.isFacetApplicable(issue, facet))
						.map(({ id }) => id),
				),
			)
			const decision: ReviewDecision = {
				projectId: current.id,
				threadId: current.thread_id,
				...(action ? reviewDecisionStates[action] : {}),
				techReviewVerdict,
				body: action ? draft.value : '',
				images: action ? [...uploadedImages.value] : [],
				privateMessage: false,
				facetUpdates: messageMode
					? action
						? facetUpdates.filter(
								({ id, data }) => !data.moderator_verified || !applicableFacetIds.has(id),
							)
						: []
					: [...facetUpdates],
				issues: messageMode ? undefined : selectedIssues(),
				issuesMessage: message,
			}
			const summaryFiles = techReviewVerdict ? maliciousFiles.value : []
			mutationStarted = true
			await submission.mutateAsync({
				id: current.id,
				threadId: current.thread_id,
				action,
				decision,
			})
			// TODO: Replace the malicious summary modal with the tech review fail submission modal once the backend is implemented.
			await showMaliciousSummary(summaryFiles)
			return true
		} catch (error) {
			if (!mutationStarted)
				addNotification({
					title: 'An error occurred',
					text: error instanceof Error ? error.message : String(error),
					type: 'error',
				})
			return false
		}
	}

	return {
		maliciousFiles,
		maliciousSummaryFiles,
		maliciousSummaryModal,
		showMaliciousSummary,
		draft,
		pending,
		canSubmit,
		submissionDisabledReason,
		canApprove,
		approvalDisabledReason,
		inTechReview,
		techReviewMode,
		canPassTechReview,
		techReviewPassDisabledReason,
		canRejectTechReview,
		techReviewRejectDisabledReason,
		submitTechReviewPass,
		submitProjectReject: () => submitReview('reject', false),
		canAddIssues,
		addIssuesDisabledReason,
		sendIssuesAsThreadMessage,
		loadingAction,
		submit,
		submitDecision: (action: ReviewDecisionAction) => submitReview(action),
		submitIssues: () => submitReview(),
		uploadImage: (file: File) => upload.mutateAsync({ file, id: project.value?.id ?? '' }),
	}
}
