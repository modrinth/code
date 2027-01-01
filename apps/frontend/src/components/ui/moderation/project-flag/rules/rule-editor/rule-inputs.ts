import type { ProjectFlagContextField } from '@modrinth/api-client'

import type { DecisionQuestionEntry } from './decision-questions-editor.vue'
import type { FileScanPattern } from './file-scan-patterns-editor.vue'

export const contextFields: { value: ProjectFlagContextField; label: string }[] = [
	{ value: 'title', label: 'Title' },
	{ value: 'summary', label: 'Summary' },
	{ value: 'description', label: 'Description' },
	{ value: 'links', label: 'Links' },
	{ value: 'slug', label: 'Slug' },
	{ value: 'license', label: 'License (ID, name, URL)' },
	{ value: 'categories', label: 'Categories' },
	{ value: 'additional_categories', label: 'Additional categories' },
	{ value: 'gallery_titles', label: 'Gallery titles' },
	{ value: 'gallery_descriptions', label: 'Gallery descriptions' },
	{ value: 'version_names', label: 'Version names' },
	{ value: 'version_numbers', label: 'Version numbers' },
	{ value: 'version_changelogs', label: 'Version changelogs' },
	{ value: 'filenames', label: 'Version filenames' },
	{ value: 'server_addresses', label: 'Server address (java/bedrock)' },
	{ value: 'disclosures', label: 'Disclosures (including notes)' },
]

export function getPatternErrors(rows: FileScanPattern[]) {
	const names = rows.map((entry) => entry.name.trim())
	return rows.map((entry, index) => {
		const name = names[index]
		return {
			name: !name
				? 'Enter a pattern name.'
				: names.indexOf(name) !== names.lastIndexOf(name)
					? 'Each pattern must have a unique name.'
					: '',
			pattern: !entry.pattern.trim() ? 'Enter a regex pattern.' : '',
		}
	})
}

export function getQuestionErrors(rows: DecisionQuestionEntry[]) {
	const keys = rows.map(({ key }) => key.trim())
	return rows.map((entry, index) => {
		const key = keys[index]
		if (!key) return 'Enter a decision question key.'
		if (keys.indexOf(key) !== keys.lastIndexOf(key))
			return 'Each decision question key must be unique.'
		if (!entry.question.trim()) return 'Enter a question.'
		if (entry.include_context.length === 0) return 'Select at least one context field.'
		return ''
	})
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function isContextField(value: unknown): value is ProjectFlagContextField {
	return contextFields.some((field) => field.value === value)
}

export function parsePatterns(value: unknown): FileScanPattern[] | string {
	if (!Array.isArray(value)) return 'Enter a JSON array of patterns.'

	const patterns: FileScanPattern[] = []
	for (const [index, entry] of value.entries()) {
		if (
			!isRecord(entry) ||
			Object.keys(entry).length !== 2 ||
			typeof entry.name !== 'string' ||
			typeof entry.pattern !== 'string'
		) {
			return `Pattern ${index + 1} must contain a name and pattern, both strings.`
		}
		patterns.push({ name: entry.name, pattern: entry.pattern })
	}

	const errors = getPatternErrors(patterns)
	const index = errors.findIndex(({ name, pattern }) => name || pattern)
	if (index !== -1) return `Pattern ${index + 1}: ${errors[index].name || errors[index].pattern}`
	return patterns
}

export function parseQuestions(value: unknown): DecisionQuestionEntry[] | string {
	if (!Array.isArray(value)) return 'Enter a JSON array of questions.'

	const questions: DecisionQuestionEntry[] = []
	for (const [index, entry] of value.entries()) {
		if (
			!isRecord(entry) ||
			Object.keys(entry).length !== 3 ||
			typeof entry.key !== 'string' ||
			typeof entry.question !== 'string' ||
			!Array.isArray(entry.include_context)
		) {
			return `Question ${index + 1} must contain a key, question, and include_context array.`
		}
		if (!entry.include_context.every(isContextField)) {
			const field = entry.include_context.find((field) => !isContextField(field))
			return `Question ${index + 1} has an unknown context field ${JSON.stringify(field)}.`
		}
		questions.push({
			key: entry.key,
			question: entry.question,
			include_context: entry.include_context,
		})
	}

	const errors = getQuestionErrors(questions)
	const index = errors.findIndex(Boolean)
	if (index !== -1) return `Question ${index + 1}: ${errors[index]}`
	return questions
}
