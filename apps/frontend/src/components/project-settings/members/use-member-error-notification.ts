import { getApiErrorMessage } from '@modrinth/api-client'
import { defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'

const messages = defineMessages({
	title: { id: 'project.settings.members.error.title', defaultMessage: 'An error occurred' },
	unknown: { id: 'project.settings.members.error.unknown', defaultMessage: 'Unknown error' },
})

export function useMemberErrorNotification() {
	const { addNotification } = injectNotificationManager()
	const { formatMessage } = useVIntl()

	return (error: unknown) => {
		addNotification({
			title: formatMessage(messages.title),
			text: getApiErrorMessage(error, formatMessage(messages.unknown)),
			type: 'error',
		})
	}
}
