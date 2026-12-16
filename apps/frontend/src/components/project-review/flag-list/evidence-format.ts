import type { ProjectFlagValue } from '@modrinth/api-client'

export type EvidenceScalar = string | number | boolean | null

export type EvidenceDisplay =
	| { kind: 'percent'; text: string }
	| { kind: 'link'; text: string; href: string }
	| { kind: 'date'; text: string }
	| { kind: 'code'; text: string }
	| { kind: 'text'; text: string }

/** Turns a snake_case or camelCase evidence key into a sentence-case label. */
export function evidenceLabel(key: string) {
	const words = key
		.replace(/([a-z0-9])([A-Z])/g, '$1 $2')
		.replace(/[_-]+/g, ' ')
		.trim()
		.toLowerCase()
	return words.charAt(0).toUpperCase() + words.slice(1)
}

export function isScalar(value: ProjectFlagValue): value is EvidenceScalar {
	return value === null || typeof value !== 'object'
}

const PERCENT_KEY = /confidence|probability|percent/i
const CODE_KEY = /(^|_)(paths?|files?|filenames?)$/i
const ISO_DATE = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}/

/** Picks how to show a scalar from its value and, when present, the key it sits under. */
export function displayScalar(value: EvidenceScalar, key?: string): EvidenceDisplay {
	if (value === null) return { kind: 'text', text: 'None' }
	if (typeof value === 'boolean') return { kind: 'text', text: value ? 'Yes' : 'No' }
	if (typeof value === 'number') {
		if (key && PERCENT_KEY.test(key)) {
			const percent = /percent/i.test(key) || value > 1 ? value : value * 100
			return { kind: 'percent', text: `${Math.round(percent * 10) / 10}%` }
		}
		return { kind: 'text', text: String(Math.round(value * 100) / 100) }
	}
	if (/^https?:\/\//i.test(value)) return { kind: 'link', text: value, href: value }
	if (ISO_DATE.test(value)) {
		const date = new Date(value)
		if (!Number.isNaN(date.getTime())) return { kind: 'date', text: date.toLocaleString('en-US') }
	}
	if ((key && CODE_KEY.test(key)) || /\.(jar|class|json|toml|png|zip)\b|!\//i.test(value)) {
		return { kind: 'code', text: value }
	}
	return { kind: 'text', text: value }
}
