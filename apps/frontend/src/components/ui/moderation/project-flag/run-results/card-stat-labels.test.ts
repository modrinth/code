import assert from 'node:assert/strict'
import { test } from 'node:test'

import { shareLabel } from './card-stat-labels.ts'

test('keeps a decimal for small non-zero shares', () => {
	assert.equal(shareLabel(22, 9987), '0.2%')
	assert.equal(shareLabel(0, 9987), '0%')
	assert.equal(shareLabel(4360, 9987), '44%')
	assert.equal(shareLabel(1, 0), '–')
})
