import {
	BadgeCheckIcon,
	BanIcon,
	EyeOffIcon,
	ShieldAlertIcon,
	TagCategoryFlagIcon,
	TriangleAlertIcon,
} from '@modrinth/assets'
import type { Component } from 'vue'

import type { TuningOutcome } from './resolve-checks'

/** Display label for each project outcome. */
export const tuningOutcomeLabels: Record<TuningOutcome, string> = {
	manual_review_always: 'Manual review (always)',
	reject: 'Rejected',
	manual_review_high: 'Manual review (high)',
	withhold: 'Withheld',
	manual_review_low: 'Manual review (low)',
	approved: 'Approved',
}

/** Display style for each project outcome: icon, CSS color, chart fill, badge classes and a phrase for "N projects …". Manual review levels share purple; their chart fills fade with priority. */
export const outcomeStyles: Record<
	TuningOutcome,
	{ icon: Component; color: string; fill: string; badge: string; noun: string }
> = {
	manual_review_always: {
		icon: ShieldAlertIcon,
		color: 'var(--color-purple)',
		fill: 'var(--color-purple)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-purple',
		noun: 'always sent to manual review',
	},
	reject: {
		icon: BanIcon,
		color: 'var(--color-red)',
		fill: 'var(--color-red)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-red',
		noun: 'rejected',
	},
	manual_review_high: {
		icon: TriangleAlertIcon,
		color: 'var(--color-purple)',
		fill: 'color-mix(in srgb, var(--color-purple) 70%, transparent)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-purple',
		noun: 'sent to high-priority manual review',
	},
	withhold: {
		icon: EyeOffIcon,
		color: 'var(--color-orange)',
		fill: 'var(--color-orange)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-orange',
		noun: 'withheld',
	},
	manual_review_low: {
		icon: TagCategoryFlagIcon,
		color: 'var(--color-purple)',
		fill: 'color-mix(in srgb, var(--color-purple) 45%, transparent)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-purple',
		noun: 'sent to low-priority manual review',
	},
	approved: {
		icon: BadgeCheckIcon,
		color: 'var(--color-green)',
		fill: 'var(--color-green)',
		badge: 'border border-solid border-surface-5 bg-surface-4 text-green',
		noun: 'approved',
	},
}
