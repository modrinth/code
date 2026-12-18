import { defineMessages } from '@modrinth/ui'

export const libraryActionMessages = defineMessages({
	newGroup: { id: 'app.library.group.new', defaultMessage: 'New group' },
	newInstance: { id: 'app.library.instance.new', defaultMessage: 'New instance' },
})

export const libraryInstanceMessages = defineMessages({
	install: { id: 'app.library.instance.install', defaultMessage: 'Install' },
	installWithName: {
		id: 'app.library.instance.install-with-name',
		defaultMessage: 'Install {name}',
	},
	installing: { id: 'app.library.instance.installing', defaultMessage: 'Installing...' },
	pendingInstall: { id: 'app.library.instance.pending-install', defaultMessage: 'Pending install' },
	selectWithName: {
		id: 'app.library.instance.select-with-name',
		defaultMessage: 'Select {name}',
	},
	deselectWithName: {
		id: 'app.library.instance.deselect-with-name',
		defaultMessage: 'Deselect {name}',
	},
	openWithName: {
		id: 'app.library.instance.open-with-name',
		defaultMessage: 'Open {name}',
	},
	hideFromLibrary: {
		id: 'app.library.instance.action.hide-from-library',
		defaultMessage: 'Hide from library',
	},
	showInLibrary: {
		id: 'app.library.instance.action.show-in-library',
		defaultMessage: 'Show in library',
	},
	sharedBy: {
		id: 'app.library.instance.shared-by',
		defaultMessage: 'Shared by {name}',
	},
	sharedByOwner: {
		id: 'app.library.instance.shared-by-owner',
		defaultMessage: 'Shared by <owner>{name}</owner>',
	},
	sharedByYou: {
		id: 'app.library.instance.shared-by-you',
		defaultMessage: 'Shared by you',
	},
})

export const libraryInstanceTypeMessages = defineMessages({
	modpack: { id: 'app.library.filter.instance-type.modpack', defaultMessage: 'Modpack' },
	server: { id: 'app.library.filter.instance-type.server', defaultMessage: 'Server' },
	custom: { id: 'app.library.filter.instance-type.custom', defaultMessage: 'Custom' },
})
