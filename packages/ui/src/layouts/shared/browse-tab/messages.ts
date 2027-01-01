import { defineMessages } from '#ui/composables/i18n'

export const serverLockedFilterMessages = defineMessages({
	gameVersionProvidedByServer: {
		id: 'search.filter.locked.server-game-version.title',
		defaultMessage: 'Game version is provided by the server',
	},
	loaderProvidedByServer: {
		id: 'search.filter.locked.server-loader.title',
		defaultMessage: 'Loader is provided by the server',
	},
	providedByServer: {
		id: 'search.filter.locked.server',
		defaultMessage: 'Provided by the server',
	},
	syncWithServer: {
		id: 'search.filter.locked.server.sync',
		defaultMessage: 'Sync with server',
	},
})

export const browseMessages = defineMessages({
	projectTypes: {
		id: 'browse.project-types',
		defaultMessage: 'Project types',
	},
})
