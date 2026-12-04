import { defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'

import { toError } from '@/helpers/errors'

const messages = defineMessages({
	moveFailedTitle: {
		id: 'app.instance.trash.move-failed.title',
		defaultMessage: 'Couldn’t move {name} to Trash',
	},
	moveFailed: {
		id: 'app.instance.trash.move-failed.description',
		defaultMessage:
			'Check that you can access the instance folder and that its drive supports Trash, then try again.',
	},
})

export function useInstanceRemovalError() {
	const { formatMessage } = useVIntl()
	const { addNotification, handleError } = injectNotificationManager()

	return (error: unknown, name: string) => {
		if (
			!error ||
			typeof error !== 'object' ||
			!('code' in error) ||
			error.code !== 'instance_trash_failed'
		) {
			handleError(toError(error))
			return
		}

		addNotification({
			title: formatMessage(messages.moveFailedTitle, { name }),
			text: formatMessage(messages.moveFailed),
			type: 'error',
		})
	}
}
