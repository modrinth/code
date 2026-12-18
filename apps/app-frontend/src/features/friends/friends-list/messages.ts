import { defineMessages } from '@modrinth/ui'

export const friendActionMessages = defineMessages({
	viewProfile: {
		id: 'friends.friend.view-profile',
		defaultMessage: 'View profile',
	},
	removeFriend: {
		id: 'friends.friend.remove-friend',
		defaultMessage: 'Remove friend',
	},
	cancelRequest: {
		id: 'friends.friend.cancel-request',
		defaultMessage: 'Cancel request',
	},
	ignoreRequest: {
		id: 'friends.friend.ignore-request',
		defaultMessage: 'Ignore',
	},
})

export const friendProfileCardMessages = defineMessages({
	friendsSince: {
		id: 'friends.profile-card.friends-since',
		defaultMessage: 'Friends since {date}',
	},
	joined: {
		id: 'friends.profile-card.joined',
		defaultMessage: 'Joined Modrinth {date}',
	},
	cardLabel: {
		id: 'friends.profile-card.label',
		defaultMessage: "{username}'s profile",
	},
})
