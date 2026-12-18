/** A whole-number percentage, with one decimal under 1% so small shares do not read as 0%. */
export function shareLabel(part: number, total: number) {
	if (!total) return '–'
	const share = (part / total) * 100
	if (share > 0 && share < 1) return `${share.toFixed(1)}%`
	return `${Math.round(share)}%`
}
