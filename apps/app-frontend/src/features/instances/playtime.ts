import { defineMessages, durationMessages, type useVIntl } from '@modrinth/ui'

export const playtimeMessages = defineMessages({
	neverPlayed: {
		id: 'instance.playtime.never-played',
		defaultMessage: 'Never played',
	},
	lastPlayed: {
		id: 'instance.last-played',
		defaultMessage: 'Last played',
	},
})

export function formatPlaytime(
	totalSeconds: number,
	formatMessage: ReturnType<typeof useVIntl>['formatMessage'],
) {
	const seconds = Math.floor(totalSeconds)
	if (seconds <= 0) return undefined

	const hours = Math.floor(seconds / 3600)
	if (hours >= 1) return formatMessage(durationMessages.hours, { count: hours })

	const minutes = Math.floor(seconds / 60)
	if (minutes >= 1) return formatMessage(durationMessages.minutes, { count: minutes })

	return formatMessage(durationMessages.seconds, { count: seconds })
}
