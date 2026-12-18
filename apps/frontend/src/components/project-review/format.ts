import { formatRelativeTime } from '@modrinth/ui'

const numberFormatter = new Intl.NumberFormat('en-US')
const compactFormatter = new Intl.NumberFormat('en-US', {
	notation: 'compact',
	maximumFractionDigits: 2,
})
const shortCompactFormatter = new Intl.NumberFormat('en-US', {
	notation: 'compact',
	maximumFractionDigits: 1,
})

export const formatNumber = (value: number | bigint) => numberFormatter.format(value)
export const formatCompactNumber = (value: number | bigint) => {
	if (value < 10_000) return formatNumber(value)
	return (value < 1_000_000 ? shortCompactFormatter : compactFormatter).format(value)
}

export function formatBytes(bytes: number, decimals = 2) {
	if (bytes === 0) return '0 bytes'
	const units = ['bytes', 'KiB', 'MiB', 'GiB', 'TiB']
	const exponent = Math.max(
		0,
		Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1),
	)
	const value = Number((bytes / 1024 ** exponent).toFixed(decimals))
	return `${formatNumber(value)} ${exponent === 0 && value === 1 ? 'byte' : units[exponent]}`
}

export function createDateFormatter(options?: Intl.DateTimeFormatOptions) {
	const formatter = new Intl.DateTimeFormat('en-US', options)
	return (value: Date | number | string) => formatter.format(new Date(value))
}

export function createRelativeTimeFormatter(options?: Intl.RelativeTimeFormatOptions) {
	const formatter = new Intl.RelativeTimeFormat('en-US', {
		numeric: 'auto',
		...options,
	})
	return (value: Date | number | string | null | undefined) => formatRelativeTime(value, formatter)
}
