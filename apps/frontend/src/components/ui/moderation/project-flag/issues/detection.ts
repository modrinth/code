import type { DetectedIssue, ProjectFlagRunResult } from '@modrinth/api-client'

import type { ReviewLabel } from '../local-run'

/**
 * How a project's recorded review compares with the issues a flag is meant to detect:
 * - `detected`: the review has a target issue.
 * - `off_target`: the review has other issues, but none of the targets.
 * - `clean`: approved with no issues.
 * - `unknown`: the review's issues couldn't all be identified, or it was rejected or withheld with none
 *   recorded, so it is left out of precision and recall.
 */
export type Detection = 'detected' | 'off_target' | 'clean' | 'unknown'

/** Whether the review has the target, with one of its toggles if it names any; undefined when the review didn't record the toggles needed to tell. */
function hasTarget(label: ReviewLabel, issues: readonly string[], target: DetectedIssue) {
	if (!issues.includes(target.issue_id)) return false
	if (!target.toggle_ids.length) return true
	const toggles = label.issue_toggle_ids?.get(target.issue_id)
	return toggles ? target.toggle_ids.some((id) => toggles.includes(id)) : undefined
}

/** How the review compares with a flag's targets, which must not be empty. */
export function detection(label: ReviewLabel, targets: readonly DetectedIssue[]): Detection {
	const issues = label.issue_ids
	if (!issues) return 'unknown'
	let unidentified = false
	for (const target of targets) {
		const match = hasTarget(label, issues, target)
		if (match) return 'detected'
		if (match === undefined) unidentified = true
	}
	if (unidentified) return 'unknown'
	if (issues.length) return 'off_target'
	return label.review_outcome === 'approved' ? 'clean' : 'unknown'
}

/** Whether one of the review's issues matches a flag target. */
export function isTargetIssue(
	label: ReviewLabel,
	issueId: string,
	targets: readonly DetectedIssue[],
) {
	return targets.some(
		(target) => target.issue_id === issueId && hasTarget(label, [issueId], target) === true,
	)
}

/**
 * The issues each flag is meant to detect, by flag key, as recorded in the run's rule results. A key keeps
 * every distinct target its flags recorded; keys whose flags never recorded `detects_issues` are left out.
 */
export function flagTargets(rows: readonly ProjectFlagRunResult[]) {
	const targets = new Map<string, Map<string, DetectedIssue>>()
	for (const row of rows) {
		for (const rule of Object.values(row.rules)) {
			for (const flag of rule.flags) {
				if (!flag.detects_issues) continue
				let entries = targets.get(flag.key)
				if (!entries) targets.set(flag.key, (entries = new Map()))
				for (const target of flag.detects_issues) {
					entries.set(`${target.issue_id}\n${target.toggle_ids.join('\n')}`, target)
				}
			}
		}
	}
	return new Map([...targets].map(([key, entries]) => [key, [...entries.values()]]))
}

/** Reviewed projects by each issue their review has. */
export function reviewsByIssue(ids: Iterable<string>, labels: ReadonlyMap<string, ReviewLabel>) {
	const byIssue = new Map<string, string[]>()
	for (const id of ids) {
		for (const issue of new Set(labels.get(id)?.issue_ids)) {
			const projects = byIssue.get(issue)
			if (projects) projects.push(id)
			else byIssue.set(issue, [id])
		}
	}
	return byIssue
}

/** How a flag's projects compare with its targets. */
export interface DetectionStats {
	/** Flagged projects whose review has a target issue. */
	detected: number
	/** Flagged projects whose review has other issues, but none of the targets. */
	offTarget: number
	/** Flagged projects approved with no issues. */
	clean: number
	/** Flagged projects whose review issues couldn't all be identified. */
	unknown: number
	/** Reviewed projects with a target issue, flagged or not. */
	withTarget: number
}

/**
 * Compares a flag's projects with its targets.
 * @param flagged IDs of the projects the flag was raised on; unreviewed ones are skipped.
 * @param byIssue Every reviewed project in scope, from {@link reviewsByIssue}, for counting the projects the flag should have caught.
 */
export function detectionStats(
	flagged: Iterable<string>,
	targets: readonly DetectedIssue[],
	labels: ReadonlyMap<string, ReviewLabel>,
	byIssue: ReadonlyMap<string, readonly string[]>,
): DetectionStats {
	const stats: DetectionStats = { detected: 0, offTarget: 0, clean: 0, unknown: 0, withTarget: 0 }
	const counts = {
		detected: 'detected',
		off_target: 'offTarget',
		clean: 'clean',
		unknown: 'unknown',
	} as const
	for (const id of flagged) {
		const label = labels.get(id)
		if (label) stats[counts[detection(label, targets)]]++
	}
	const candidates = new Set(targets.flatMap((target) => byIssue.get(target.issue_id) ?? []))
	for (const id of candidates) {
		const label = labels.get(id)
		if (label && detection(label, targets) === 'detected') stats.withTarget++
	}
	return stats
}

/** Share of the flagged projects with known review issues that have a target issue; null when none are known. */
export function detectionPrecision({ detected, offTarget, clean }: DetectionStats) {
	const known = detected + offTarget + clean
	return known ? detected / known : null
}

/** Share of the reviewed projects with a target issue that the flag was raised on; null when none have one. */
export function detectionRecall({ detected, withTarget }: DetectionStats) {
	return withTarget ? detected / withTarget : null
}
