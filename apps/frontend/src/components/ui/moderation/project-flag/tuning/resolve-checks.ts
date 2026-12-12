import type {
	DraftFlagOutcome,
	FlagComparison,
	FlagCondition,
	LegacyFlagCondition,
	ProjectFlag,
} from '@modrinth/api-client'

export type Thresholds = Readonly<Record<string, FlagComparison['rule_value']>>
export type RuleThresholds = Readonly<Partial<Record<string, Thresholds>>>
export type TuningOutcome = DraftFlagOutcome | 'approved'

/** Project outcomes from most to least precedent. */
export const tuningOutcomes: readonly TuningOutcome[] = [
	'manual_review_always',
	'reject',
	'manual_review_high',
	'withhold',
	'manual_review_low',
	'approved',
]

/** The outcome a flag drafts, falling back to its backend outcome for flags without a draft. */
export function draftOutcome(
	flag: Pick<ProjectFlag, 'flag_outcome' | 'draft_flag_outcome'>,
): DraftFlagOutcome {
	if (flag.draft_flag_outcome) return flag.draft_flag_outcome
	if (flag.flag_outcome === 'withheld') return 'withhold'
	if (flag.flag_outcome === 'manual_review') return 'manual_review_low'
	return flag.flag_outcome
}

/** The more precedent of two outcomes. */
export function strongerOutcome(a: TuningOutcome, b: TuningOutcome): TuningOutcome {
	return tuningOutcomes.indexOf(a) <= tuningOutcomes.indexOf(b) ? a : b
}

/** Outcomes that hold a project back from approval. */
export function isHeld(outcome: TuningOutcome) {
	return outcome !== 'approved'
}

type CandidateResult = Pick<ProjectFlag, 'would_flag' | 'passed'>
type CandidateCondition = Pick<ProjectFlag, 'flag_when' | 'checks'>

export function candidateResult(flag: CandidateResult) {
	return flag.would_flag ?? flag.passed
}

export function wouldFlag(flag: CandidateResult) {
	return candidateResult(flag) !== false
}

export function flagCondition(flag: CandidateCondition): FlagCondition | undefined {
	if (flag.flag_when) return normalizeCondition(flag.flag_when)
	if (flag.checks) return { all: flag.checks.map(normalizeCondition) }
}

function normalizeCondition(condition: FlagCondition | LegacyFlagCondition): FlagCondition {
	if ('param' in condition) {
		return {
			name: condition.param,
			project_value: condition.value,
			op: condition.op,
			rule_value: condition.threshold,
		}
	}
	if ('kind' in condition) {
		const children = condition.conditions.map(normalizeCondition)
		return condition.kind === 'all' ? { all: children } : { any: children }
	}
	return condition
}

function ruleValue(check: FlagComparison, thresholds: Thresholds) {
	return Object.hasOwn(thresholds, check.name) ? thresholds[check.name] : check.rule_value
}

function comparisonMatches(check: FlagComparison): boolean {
	const { op, project_value: value, rule_value: threshold } = check
	if (value === null) return false
	if (op === '==') return value === threshold
	if (op === '!=') return value !== threshold

	// Rhai orders strings by Unicode code point and does not coerce mismatched types.
	if (typeof value !== typeof threshold) return false
	const compare =
		typeof value === 'string' && typeof threshold === 'string'
			? compareStrings(value, threshold)
			: Number(value) - Number(threshold)
	switch (op) {
		case '>':
			return compare > 0
		case '>=':
			return compare >= 0
		case '<':
			return compare < 0
		case '<=':
			return compare <= 0
	}
}

function compareStrings(a: string, b: string): number {
	const left = Array.from(a)
	const right = Array.from(b)
	for (let index = 0; index < Math.min(left.length, right.length); index++) {
		const order = left[index].codePointAt(0)! - right[index].codePointAt(0)!
		if (order) return order
	}
	return left.length - right.length
}

export function resolveFlagCondition(
	condition: FlagCondition,
	thresholds: Thresholds,
): FlagCondition {
	if ('all' in condition) {
		return { all: condition.all.map((child) => resolveFlagCondition(child, thresholds)) }
	}
	if ('any' in condition) {
		return { any: condition.any.map((child) => resolveFlagCondition(child, thresholds)) }
	}
	return { ...condition, rule_value: ruleValue(condition, thresholds) }
}

export function conditionMatches(condition: FlagCondition): boolean {
	if ('all' in condition) return condition.all.every(conditionMatches)
	if ('any' in condition) return condition.any.some(conditionMatches)
	return comparisonMatches(condition)
}

export function flagPasses(
	flag: CandidateCondition & CandidateResult,
	thresholds: Thresholds,
): boolean {
	const condition = flagCondition(flag)
	return condition ? conditionMatches(resolveFlagCondition(condition, thresholds)) : wouldFlag(flag)
}

export function projectOutcome(
	flags: (CandidateCondition &
		CandidateResult &
		Pick<ProjectFlag, 'flag_outcome' | 'draft_flag_outcome'>)[],
	thresholds: Thresholds,
): TuningOutcome {
	let outcome: TuningOutcome = 'approved'
	for (const flag of flags) {
		if (flagPasses(flag, thresholds)) outcome = strongerOutcome(outcome, draftOutcome(flag))
	}
	return outcome
}
