import type { Labrinth } from '@modrinth/api-client'
import { capitalizeString } from '@modrinth/utils'

import { defineMessage, defineMessages, type MessageDescriptor } from '../composables/i18n'

export const commonMessages = defineMessages({
	acceptButton: {
		id: 'button.accept',
		defaultMessage: 'Accept',
	},
	analyticsButton: {
		id: 'button.analytics',
		defaultMessage: 'Analytics',
	},
	alpha: {
		id: 'badge.alpha',
		defaultMessage: 'Alpha',
	},
	betaRelease: {
		id: 'badge.beta-release',
		defaultMessage: 'Beta Release',
	},
	beta: {
		id: 'badge.beta',
		defaultMessage: 'Beta',
	},
	release: {
		id: 'badge.release',
		defaultMessage: 'Release',
	},
	allProjectType: {
		id: 'project-type.all',
		defaultMessage: 'All',
	},
	addAnotherButton: {
		id: 'button.add-another',
		defaultMessage: 'Add another',
	},
	addServerToInstanceButton: {
		id: 'button.add-server-to-instance',
		defaultMessage: 'Add server to instance',
	},
	backButton: {
		id: 'button.back',
		defaultMessage: 'Back',
	},
	cancelButton: {
		id: 'button.cancel',
		defaultMessage: 'Cancel',
	},
	clearButton: {
		id: 'button.clear',
		defaultMessage: 'Clear',
	},
	closeButton: {
		id: 'button.close',
		defaultMessage: 'Close',
	},
	changesSavedLabel: {
		id: 'label.changes-saved',
		defaultMessage: 'Changes saved',
	},
	collectionsLabel: {
		id: 'label.collections',
		defaultMessage: 'Collections',
	},
	confirmPasswordLabel: {
		id: 'label.confirm-password',
		defaultMessage: 'Confirm password',
	},
	confirmButton: {
		id: 'button.confirm',
		defaultMessage: 'Confirm',
	},
	continueButton: {
		id: 'button.continue',
		defaultMessage: 'Continue',
	},
	copyIdButton: {
		id: 'button.copy-id',
		defaultMessage: 'Copy ID',
	},
	copyPermalinkButton: {
		id: 'button.copy-permalink',
		defaultMessage: 'Copy permanent link',
	},
	createAProjectButton: {
		id: 'button.create-a-project',
		defaultMessage: 'Create a project',
	},
	createdAgoLabel: {
		id: 'label.created-ago',
		defaultMessage: 'Created {ago}',
	},
	dashboardLabel: {
		id: 'label.dashboard',
		defaultMessage: 'Dashboard',
	},
	declineButton: {
		id: 'button.decline',
		defaultMessage: 'Decline',
	},
	deleteLabel: {
		id: 'label.delete',
		defaultMessage: 'Delete',
	},
	deleteImmediatelyLabel: {
		id: 'label.delete-immediately',
		defaultMessage: 'Delete immediately',
	},
	descriptionLabel: {
		id: 'label.description',
		defaultMessage: 'Description',
	},
	detailsLabel: {
		id: 'label.details',
		defaultMessage: 'Details',
	},
	discoverContentLabel: {
		id: 'label.discover-content',
		defaultMessage: 'Discover content',
	},
	downloadButton: {
		id: 'button.download',
		defaultMessage: 'Download',
	},
	downloadFilesButton: {
		id: 'button.download-files',
		defaultMessage: 'Download files',
	},
	downloadingButton: {
		id: 'button.downloading',
		defaultMessage: 'Downloading',
	},
	editButton: {
		id: 'button.edit',
		defaultMessage: 'Edit',
	},
	emailLabel: {
		id: 'label.email',
		defaultMessage: 'Email',
	},
	emailUsernameLabel: {
		id: 'label.email-username',
		defaultMessage: 'Email or username',
	},
	errorLabel: {
		id: 'label.error',
		defaultMessage: 'Error',
	},
	errorNotificationTitle: {
		id: 'notification.error.title',
		defaultMessage: 'An error occurred',
	},
	explanationLabel: {
		id: 'label.explanation',
		defaultMessage: 'Explanation',
	},
	filterByLabel: {
		id: 'label.filter-by',
		defaultMessage: 'Filter by',
	},
	filtersLabel: {
		id: 'label.filters',
		defaultMessage: 'Filters',
	},
	followButton: {
		id: 'button.follow',
		defaultMessage: 'Follow',
	},
	followedProjectsLabel: {
		id: 'label.followed-projects',
		defaultMessage: 'Followed projects',
	},
	galleryInputView: {
		id: 'input.view.gallery',
		defaultMessage: 'Gallery view',
	},
	gridInputView: {
		id: 'input.view.grid',
		defaultMessage: 'Grid view',
	},
	iUnderstandButton: {
		id: 'button.i-understand',
		defaultMessage: 'I understand',
	},
	listInputView: {
		id: 'input.view.list',
		defaultMessage: 'Rows view',
	},
	loadingLabel: {
		id: 'label.loading',
		defaultMessage: 'Loading...',
	},
	maxButton: {
		id: 'button.max',
		defaultMessage: 'Max',
	},
	moderationLabel: {
		id: 'label.moderation',
		defaultMessage: 'Moderation',
	},
	moreOptionsButton: {
		id: 'button.more-options',
		defaultMessage: 'More options',
	},
	newBadge: {
		id: 'badge.new',
		defaultMessage: 'New',
	},
	nextButton: {
		id: 'button.next',
		defaultMessage: 'Next',
	},
	noLabel: {
		id: 'label.no',
		defaultMessage: 'No',
	},
	noPermissionAction: {
		id: 'action.no-permission',
		defaultMessage: 'You do not have permission.',
	},
	notificationsLabel: {
		id: 'label.notifications',
		defaultMessage: 'Notifications',
	},
	openFolderButton: {
		id: 'button.open-folder',
		defaultMessage: 'Open folder',
	},
	openInBrowserButton: {
		id: 'button.open-in-browser',
		defaultMessage: 'Open in browser',
	},
	openInModrinthButton: {
		id: 'button.open-in-modrinth',
		defaultMessage: 'Open in Modrinth',
	},
	orLabel: {
		id: 'label.or',
		defaultMessage: 'or',
	},
	passwordLabel: {
		id: 'label.password',
		defaultMessage: 'Password',
	},
	playButton: {
		id: 'button.play',
		defaultMessage: 'Play',
	},
	playedLabel: {
		id: 'label.played',
		defaultMessage: 'Played {ago}',
	},
	privateLabel: {
		id: 'collections.label.private',
		defaultMessage: 'Private',
	},
	publicLabel: {
		id: 'label.public',
		defaultMessage: 'Public',
	},
	refreshButton: {
		id: 'button.refresh',
		defaultMessage: 'Refresh',
	},
	rejectedLabel: {
		id: 'label.rejected',
		defaultMessage: 'Rejected',
	},
	removeButton: {
		id: 'button.remove',
		defaultMessage: 'Remove',
	},
	removeImageButton: {
		id: 'button.remove-image',
		defaultMessage: 'Remove image',
	},
	reportButton: {
		id: 'button.report',
		defaultMessage: 'Report',
	},
	resetButton: {
		id: 'button.reset',
		defaultMessage: 'Reset',
	},
	retryButton: {
		id: 'button.retry',
		defaultMessage: 'Retry',
	},
	saveButton: {
		id: 'button.save',
		defaultMessage: 'Save',
	},
	saveChangesButton: {
		id: 'button.save-changes',
		defaultMessage: 'Save changes',
	},
	savedLabel: {
		id: 'label.saved',
		defaultMessage: 'Saved',
	},
	savingButton: {
		id: 'button.saving',
		defaultMessage: 'Saving',
	},
	scopesLabel: {
		id: 'label.scopes',
		defaultMessage: 'Scopes',
	},
	permissionsLabel: {
		id: 'label.permissions',
		defaultMessage: 'Permissions',
	},
	searchLabel: {
		id: 'label.search',
		defaultMessage: 'Search',
	},
	searchPlaceholder: {
		id: 'input.search.placeholder',
		defaultMessage: 'Search...',
	},
	serverLabel: {
		id: 'label.server',
		defaultMessage: 'Server',
	},
	serversLabel: {
		id: 'label.servers',
		defaultMessage: 'Servers',
	},
	settingsLabel: {
		id: 'label.settings',
		defaultMessage: 'Settings',
	},
	signInButton: {
		id: 'button.sign-in',
		defaultMessage: 'Sign in',
	},
	signOutButton: {
		id: 'button.sign-out',
		defaultMessage: 'Sign out',
	},
	signUpButton: {
		id: 'button.sign-up',
		defaultMessage: 'Sign up',
	},
	singleplayerLabel: {
		id: 'label.singleplayer',
		defaultMessage: 'Singleplayer',
	},
	sortByLabel: {
		id: 'label.sort-by',
		defaultMessage: 'Sort by: ',
	},
	stopButton: {
		id: 'button.stop',
		defaultMessage: 'Stop',
	},
	successLabel: {
		id: 'label.success',
		defaultMessage: 'Success',
	},
	titleLabel: {
		id: 'label.title',
		defaultMessage: 'Title',
	},
	unfollowButton: {
		id: 'button.unfollow',
		defaultMessage: 'Unfollow',
	},
	unlistedLabel: {
		id: 'label.unlisted',
		defaultMessage: 'Unlisted',
	},
	uploadImageButton: {
		id: 'button.upload-image',
		defaultMessage: 'Upload image',
	},
	usernameLabel: {
		id: 'label.username',
		defaultMessage: 'Username',
	},
	visibilityLabel: {
		id: 'label.visibility',
		defaultMessage: 'Visibility',
	},
	visitYourProfile: {
		id: 'label.visit-your-profile',
		defaultMessage: 'Visit your profile',
	},
	yesLabel: {
		id: 'label.yes',
		defaultMessage: 'Yes',
	},
	platformLabel: {
		id: 'label.platform',
		defaultMessage: 'Platform',
	},
	gameVersionLabel: {
		id: 'label.game-version',
		defaultMessage: 'Game version',
	},
	selectVersionPlaceholder: {
		id: 'input.select-version.placeholder',
		defaultMessage: 'Select version',
	},
	searchVersionPlaceholder: {
		id: 'input.search-version.placeholder',
		defaultMessage: 'Search version...',
	},
	searchVersionsCountPlaceholder: {
		id: 'project.versions.search-placeholder',
		defaultMessage: 'Search {count, number} versions...',
	},
	unknownLabel: {
		id: 'label.unknown',
		defaultMessage: 'Unknown',
	},
	modpackLabel: {
		id: 'label.modpack',
		defaultMessage: 'Modpack',
	},
	repairButton: {
		id: 'button.repair',
		defaultMessage: 'Repair',
	},
	repairingButton: {
		id: 'button.repairing',
		defaultMessage: 'Repairing...',
	},
	showAllVersionsButton: {
		id: 'button.show-all-versions',
		defaultMessage: 'Show all versions',
	},
	hideSnapshotsButton: {
		id: 'button.hide-snapshots',
		defaultMessage: 'Hide snapshots',
	},
	installationInfoTitle: {
		id: 'label.installation-info',
		defaultMessage: 'Installation info',
	},
	installButton: {
		id: 'button.install',
		defaultMessage: 'Install',
	},
	installedLabel: {
		id: 'label.installed',
		defaultMessage: 'Installed',
	},
	validatingLabel: {
		id: 'label.validating',
		defaultMessage: 'Validating',
	},
	selectedLabel: {
		id: 'label.selected',
		defaultMessage: 'Selected',
	},
	installingContentLabel: {
		id: 'label.installing-content',
		defaultMessage: 'Installing content',
	},
	hideInstalledContentLabel: {
		id: 'label.hide-installed-content',
		defaultMessage: 'Hide already installed',
	},
	hideSelectedContentLabel: {
		id: 'label.hide-selected-content',
		defaultMessage: 'Hide selected content',
	},
	serverOnlyLabel: {
		id: 'label.server-only',
		defaultMessage: 'Server only',
	},
	installedModpackTitle: {
		id: 'label.installed-modpack',
		defaultMessage: 'Installed modpack',
	},
	changeVersionButton: {
		id: 'button.change-version',
		defaultMessage: 'Change version',
	},
	unlinkModpackButton: {
		id: 'button.unlink-modpack',
		defaultMessage: 'Unlink modpack',
	},
	reinstallModpackButton: {
		id: 'button.reinstall-modpack',
		defaultMessage: 'Reinstall modpack',
	},
	resetServerButton: {
		id: 'button.reset-server',
		defaultMessage: 'Reset server',
	},
	clientOnlyWarning: {
		id: 'label.client-only-mod-on-server-warning',
		defaultMessage:
			'This client-only mod is installed on the server and may prevent the server from starting.',
	},
	clientRetainedWarning: {
		id: 'label.client-only-dependency-on-server-warning',
		defaultMessage:
			'This client-only mod was installed on the server as a dependency and may prevent the server from starting.',
	},
	clientDependsWarning: {
		id: 'label.requires-client-only-dependency-warning',
		defaultMessage:
			'This mod requires a client-only dependency and may prevent the server from starting.',
	},
	selectAllLabel: {
		id: 'label.select-all',
		defaultMessage: 'Select all',
	},
	selectionActionsLabel: {
		id: 'label.selection-actions',
		defaultMessage: 'Selection actions',
	},
	updateAvailableLabel: {
		id: 'label.update-available',
		defaultMessage: 'Update available',
	},
	installingLabel: {
		id: 'label.installing',
		defaultMessage: 'Installing...',
	},
	changelogLabel: {
		id: 'label.changelog',
		defaultMessage: 'Changelog',
	},
	updateButton: {
		id: 'button.update',
		defaultMessage: 'Update',
	},
	contentLabel: {
		id: 'label.content',
		defaultMessage: 'Content',
	},
	versionLabel: {
		id: 'label.version',
		defaultMessage: 'Version',
	},
	viewLabel: {
		id: 'label.view',
		defaultMessage: 'View',
	},
	projectLabel: {
		id: 'label.project',
		defaultMessage: 'Project',
	},
	actionsLabel: {
		id: 'label.actions',
		defaultMessage: 'Actions',
	},
	noItemsLabel: {
		id: 'label.no-items',
		defaultMessage: 'No items',
	},
	planUnknownLabel: {
		id: 'label.plan-unknown',
		defaultMessage: 'Unknown',
	},
	planSmallLabel: {
		id: 'label.plan-small',
		defaultMessage: 'Small',
	},
	planMediumLabel: {
		id: 'label.plan-medium',
		defaultMessage: 'Medium',
	},
	planLargeLabel: {
		id: 'label.plan-large',
		defaultMessage: 'Large',
	},
	planCustomLabel: {
		id: 'label.plan-custom',
		defaultMessage: 'Custom',
	},
	copyLinkButton: {
		id: 'button.copy-link',
		defaultMessage: 'Copy link',
	},
	switchToVersionButton: {
		id: 'button.switch-to-version',
		defaultMessage: 'Switch to version',
	},
	switchVersionButton: {
		id: 'button.switch-version',
		defaultMessage: 'Switch version',
	},
	updatingLabel: {
		id: 'label.updating',
		defaultMessage: 'Updating...',
	},
	deleteFailedLabel: {
		id: 'label.delete-failed',
		defaultMessage: 'Delete failed',
	},
	uploadFailedLabel: {
		id: 'label.upload-failed',
		defaultMessage: 'Upload failed',
	},
	uploadVersionsEmptyStateDescription: {
		id: 'empty-state.upload-versions.description',
		defaultMessage: `Come back once you've uploaded your versions.`,
	},
	renameFailedLabel: {
		id: 'label.rename-failed',
		defaultMessage: 'Rename failed',
	},
	moveFailedLabel: {
		id: 'label.move-failed',
		defaultMessage: 'Move failed',
	},
	createFailedLabel: {
		id: 'label.create-failed',
		defaultMessage: 'Create failed',
	},
	extractFailedLabel: {
		id: 'label.extract-failed',
		defaultMessage: 'Extract failed',
	},
	showFileButton: {
		id: 'button.show-file',
		defaultMessage: 'Show file',
	},
	enableButton: {
		id: 'button.enable',
		defaultMessage: 'Enable',
	},
	disableButton: {
		id: 'button.disable',
		defaultMessage: 'Disable',
	},
	renameButton: {
		id: 'button.rename',
		defaultMessage: 'Rename',
	},
	moveButton: {
		id: 'button.move',
		defaultMessage: 'Move',
	},
	extractButton: {
		id: 'button.extract',
		defaultMessage: 'Extract',
	},
	doneLabel: {
		id: 'label.done',
		defaultMessage: 'Done',
	},
	copyFilenameButton: {
		id: 'button.copy-filename',
		defaultMessage: 'Copy filename',
	},
	copyFullPathButton: {
		id: 'button.copy-full-path',
		defaultMessage: 'Copy full path',
	},
	copiedFilenameLabel: {
		id: 'label.copied-filename',
		defaultMessage: 'Copied filename',
	},
	copiedPathLabel: {
		id: 'label.copied-path',
		defaultMessage: 'Copied path',
	},
	openInFolderButton: {
		id: 'button.open-in-folder',
		defaultMessage: 'Open in folder',
	},
	downloadFailedLabel: {
		id: 'label.download-failed',
		defaultMessage: 'Download failed',
	},
	projectCreated: {
		id: 'project.about.details.created',
		defaultMessage: 'Created {date}',
	},
	projectSubmitted: {
		id: 'project.about.details.submitted',
		defaultMessage: 'Submitted {date}',
	},
	projectPublished: {
		id: 'project.about.details.published',
		defaultMessage: 'Published {date}',
	},
	projectUpdated: {
		id: 'project.about.details.updated',
		defaultMessage: 'Updated {date}',
	},
	projectDownloads: {
		id: 'project.download-count-tooltip',
		defaultMessage: '{count, number} {count, plural, one {download} other {downloads}}',
	},
	projectFollowers: {
		id: 'project.follower-count-tooltip',
		defaultMessage: '{count, number} {count, plural, one {follower} other {followers}}',
	},
	projectOnlinePlayerCount: {
		id: 'project.online-player-count',
		defaultMessage: '{count, number} online',
	},
	projectOnlinePlayerCountTooltip: {
		id: 'project.online-player-count.tooltip',
		defaultMessage: '{count} {countPlural, plural, one {player} other {players}} online',
	},
	projectRecentPlays: {
		id: 'project.recent-plays',
		defaultMessage: '{count} {countPlural, plural, one {recent play} other {recent plays}}',
	},
	projectRecentPlaysTooltip: {
		id: 'project.recent-plays.tooltip',
		defaultMessage:
			'{count} {countPlural, plural, one {recent play} other {recent plays}} from Modrinth in the past 2 weeks',
	},
	addButton: {
		id: 'button.add',
		defaultMessage: 'Add',
	},
	addFilterButton: {
		id: 'button.add-filter',
		defaultMessage: 'Add filter',
	},
	clearAllButton: {
		id: 'button.clear-all',
		defaultMessage: 'Clear all',
	},
	newInstanceButton: {
		id: 'button.new-instance',
		defaultMessage: 'New instance',
	},
	showLessButton: {
		id: 'button.show-less',
		defaultMessage: 'Less',
	},
	showMoreCountButton: {
		id: 'button.show-more-count',
		defaultMessage: '{count} more',
	},
	switchAccountButton: {
		id: 'button.switch-account',
		defaultMessage: 'Switch account',
	},
	uploadFilesButton: {
		id: 'button.upload-files',
		defaultMessage: 'Upload files',
	},
	versionNumberLabel: {
		id: 'label.version-number',
		defaultMessage: 'Version number',
	},
	failedToLoadChangelogLabel: {
		id: 'label.failed-to-load-changelog',
		defaultMessage: 'Failed to load changelog',
	},
	failedToLoadVersionsLabel: {
		id: 'label.failed-to-load-versions',
		defaultMessage: 'Failed to load versions',
	},
	itemCountLabel: {
		id: 'label.item-count',
		defaultMessage: '{count, plural, one {# item} other {# items}}',
	},
	nameLabel: {
		id: 'label.name',
		defaultMessage: 'Name',
	},
	noResultsFoundLabel: {
		id: 'label.no-results-found',
		defaultMessage: 'No results found',
	},
	noVersionsAvailableLabel: {
		id: 'label.no-versions-available',
		defaultMessage: 'No versions available',
	},
	noVersionsFoundLabel: {
		id: 'label.no-versions-found',
		defaultMessage: 'No versions found',
	},
	refreshingLabel: {
		id: 'label.refreshing',
		defaultMessage: 'Refreshing...',
	},
	searchingLabel: {
		id: 'label.searching',
		defaultMessage: 'Searching...',
	},
	searchGameVersionPlaceholder: {
		id: 'input.search-game-version.placeholder',
		defaultMessage: 'Search game version...',
	},
})

export const groupingMessages = defineMessages({
	group: {
		id: 'grouping.group',
		defaultMessage: 'Group',
	},
	newGroup: {
		id: 'grouping.new-group',
		defaultMessage: 'New group',
	},
	defaultName: {
		id: 'grouping.default-name',
		defaultMessage: 'Group {number}',
	},
	ungrouped: {
		id: 'grouping.ungrouped',
		defaultMessage: 'Ungrouped',
	},
	ungroup: {
		id: 'grouping.ungroup',
		defaultMessage: 'Ungroup',
	},
	noGrouping: {
		id: 'grouping.none',
		defaultMessage: 'No grouping',
	},
	deleteGroup: {
		id: 'grouping.delete',
		defaultMessage: 'Delete group',
	},
	moveGroupUp: {
		id: 'grouping.move-up',
		defaultMessage: 'Move group up',
	},
	moveGroupDown: {
		id: 'grouping.move-down',
		defaultMessage: 'Move group down',
	},
	collapseGroup: {
		id: 'grouping.collapse',
		defaultMessage: 'Collapse group',
	},
	expandGroup: {
		id: 'grouping.expand',
		defaultMessage: 'Expand group',
	},
})

export const durationMessages = defineMessages({
	seconds: {
		id: 'duration.seconds',
		defaultMessage: '{count, plural, one {# second} other {# seconds}}',
	},
	minutes: {
		id: 'duration.minutes',
		defaultMessage: '{count, plural, one {# minute} other {# minutes}}',
	},
	hours: {
		id: 'duration.hours',
		defaultMessage: '{count, plural, one {# hour} other {# hours}}',
	},
	days: {
		id: 'duration.days',
		defaultMessage: '{count, plural, one {# day} other {# days}}',
	},
})

export const formFieldLabels = defineMessages({
	email: {
		id: 'form.label.email',
		defaultMessage: 'Email',
	},
	firstName: {
		id: 'form.label.first-name',
		defaultMessage: 'First name',
	},
	lastName: {
		id: 'form.label.last-name',
		defaultMessage: 'Last name',
	},
	dateOfBirth: {
		id: 'form.label.date-of-birth',
		defaultMessage: 'Date of birth',
	},
	businessName: {
		id: 'form.label.business-name',
		defaultMessage: 'Business name',
	},
	addressLine: {
		id: 'form.label.address-line',
		defaultMessage: 'Address line',
	},
	addressLine2: {
		id: 'form.label.address-line-2',
		defaultMessage: 'Address line 2 (optional)',
	},
	city: {
		id: 'form.label.city',
		defaultMessage: 'City',
	},
	stateProvince: {
		id: 'form.label.state-province',
		defaultMessage: 'State/province',
	},
	postalCode: {
		id: 'form.label.postal-code',
		defaultMessage: 'Postal code/ZIP code',
	},
	country: {
		id: 'form.label.country',
		defaultMessage: 'Country',
	},
	bankName: {
		id: 'form.label.bank-name',
		defaultMessage: 'Bank name',
	},
	amount: {
		id: 'form.label.amount',
		defaultMessage: 'Amount',
	},
})

export const formFieldPlaceholders = defineMessages({
	emailPlaceholder: {
		id: 'form.placeholder.email',
		defaultMessage: 'Enter email address',
	},
	firstNamePlaceholder: {
		id: 'form.placeholder.first-name',
		defaultMessage: 'Enter first name',
	},
	lastNamePlaceholder: {
		id: 'form.placeholder.last-name',
		defaultMessage: 'Enter last name',
	},
	businessNamePlaceholder: {
		id: 'form.placeholder.business-name',
		defaultMessage: 'Enter business name',
	},
	addressPlaceholder: {
		id: 'form.placeholder.address',
		defaultMessage: 'Enter address',
	},
	address2Placeholder: {
		id: 'form.placeholder.address-2',
		defaultMessage: 'Apartment, suite, etc.',
	},
	cityPlaceholder: {
		id: 'form.placeholder.city',
		defaultMessage: 'Enter city',
	},
	statePlaceholder: {
		id: 'form.placeholder.state',
		defaultMessage: 'Enter state/province',
	},
	postalCodePlaceholder: {
		id: 'form.placeholder.postal-code',
		defaultMessage: 'Enter postal code',
	},
	countryPlaceholder: {
		id: 'form.placeholder.country',
		defaultMessage: 'Select country',
	},
	bankNamePlaceholder: {
		id: 'form.placeholder.bank-name',
		defaultMessage: 'Enter bank name',
	},
	bankNamePlaceholderDropdown: {
		id: 'form.placeholder.bank-name-dropdown',
		defaultMessage: 'Select bank name',
	},
	amountPlaceholder: {
		id: 'form.placeholder.amount',
		defaultMessage: 'Enter amount',
	},
})

export const financialMessages = defineMessages({
	available: {
		id: 'label.available',
		defaultMessage: '{amount} available.',
	},
	rewardsProgramTermsAgreement: {
		id: 'label.rewards-program-terms-agreement',
		defaultMessage: 'I agree to the <terms-link>Rewards Program Terms</terms-link>',
	},
})

const PROJECT_TYPE_ALIASES: Record<string, string> = {
	shaderpack: 'shader',
	minecraft_java_server: 'server',
}

export function normalizeProjectType(type: string): string {
	return PROJECT_TYPE_ALIASES[type] ?? type
}

type FormatMessage = (descriptor: MessageDescriptor, values?: Record<string, unknown>) => string

export const commonProjectTypeCategoryMessages = defineMessages({
	datapack: {
		id: 'project-type.datapack.category',
		defaultMessage: 'Data Packs',
	},
	mod: {
		id: 'project-type.mod.category',
		defaultMessage: 'Mods',
	},
	modpack: {
		id: 'project-type.modpack.category',
		defaultMessage: 'Modpacks',
	},
	plugin: {
		id: 'project-type.plugin.category',
		defaultMessage: 'Plugins',
	},
	resourcepack: {
		id: 'project-type.resourcepack.category',
		defaultMessage: 'Resource Packs',
	},
	shader: {
		id: 'project-type.shader.category',
		defaultMessage: 'Shaders',
	},
	server: {
		id: 'project-type.server.category',
		defaultMessage: 'Servers',
	},
	project: {
		id: 'project-type.project.category',
		defaultMessage: 'Projects',
	},
})

export const commonProjectTypeTitleMessages = defineMessages({
	datapack: {
		id: 'project-type.datapack.capital',
		defaultMessage: '{count, plural, one {Data Pack} other {Data Packs}}',
	},
	mod: {
		id: 'project-type.mod.capital',
		defaultMessage: '{count, plural, one {Mod} other {Mods}}',
	},
	modpack: {
		id: 'project-type.modpack.capital',
		defaultMessage: '{count, plural, one {Modpack} other {Modpacks}}',
	},
	plugin: {
		id: 'project-type.plugin.capital',
		defaultMessage: '{count, plural, one {Plugin} other {Plugins}}',
	},
	resourcepack: {
		id: 'project-type.resourcepack.capital',
		defaultMessage: '{count, plural, one {Resource Pack} other {Resource Packs}}',
	},
	shader: {
		id: 'project-type.shader.capital',
		defaultMessage: '{count, plural, one {Shader} other {Shaders}}',
	},
	server: {
		id: 'project-type.server.capital',
		defaultMessage: '{count, plural, one {Server} other {Servers}}',
	},
	project: {
		id: 'project-type.project.capital',
		defaultMessage: '{count, plural, one {Project} other {Projects}}',
	},
})

export const commonProjectTypeSentenceMessages = defineMessages({
	datapack: {
		id: 'project-type.datapack.lowercase',
		defaultMessage: '{count, plural, one {data pack} other {data packs}}',
	},
	mod: {
		id: 'project-type.mod.lowercase',
		defaultMessage: '{count, plural, one {mod} other {mods}}',
	},
	modpack: {
		id: 'project-type.modpack.lowercase',
		defaultMessage: '{count, plural, one {modpack} other {modpacks}}',
	},
	plugin: {
		id: 'project-type.plugin.lowercase',
		defaultMessage: '{count, plural, one {plugin} other {plugins}}',
	},
	resourcepack: {
		id: 'project-type.resourcepack.lowercase',
		defaultMessage: '{count, plural, one {resource pack} other {resource packs}}',
	},
	shader: {
		id: 'project-type.shader.lowercase',
		defaultMessage: '{count, plural, one {shader} other {shaders}}',
	},
	server: {
		id: 'project-type.server.lowercase',
		defaultMessage: '{count, plural, one {server} other {servers}}',
	},
	project: {
		id: 'project-type.project.lowercase',
		defaultMessage: '{count, plural, one {project} other {projects}}',
	},
})

type ProjectTypeMessageKey = keyof typeof commonProjectTypeSentenceMessages

function getProjectTypeMessageKey(type: string | undefined): ProjectTypeMessageKey {
	const normalized = normalizeProjectType(type ?? 'project')
	return normalized in commonProjectTypeSentenceMessages
		? (normalized as ProjectTypeMessageKey)
		: 'project'
}

export function getProjectTypeCategoryMessage(type: string | undefined): MessageDescriptor {
	return commonProjectTypeCategoryMessages[getProjectTypeMessageKey(type)]
}

export function getProjectTypeTitleMessage(type: string | undefined): MessageDescriptor {
	return commonProjectTypeTitleMessages[getProjectTypeMessageKey(type)]
}

export function getProjectTypeSentenceMessage(type: string | undefined): MessageDescriptor {
	return commonProjectTypeSentenceMessages[getProjectTypeMessageKey(type)]
}

export function formatProjectTypeSentence(
	formatMessage: FormatMessage,
	type: string | undefined,
	count = 1,
): string {
	return formatMessage(getProjectTypeSentenceMessage(type), { count })
}

export const contentItemTypeMessages = defineMessages({
	item: {
		id: 'content-type.item.lowercase',
		defaultMessage: '{count, plural, one {item} other {items}}',
	},
	content: {
		id: 'content-type.content.lowercase',
		defaultMessage: 'content',
	},
})

export function formatContentTypeSentence(
	formatMessage: FormatMessage,
	type: string | undefined,
	count = 1,
	fallback: keyof typeof contentItemTypeMessages = 'item',
): string {
	if (type) {
		return formatProjectTypeSentence(formatMessage, type, count)
	}

	return formatMessage(contentItemTypeMessages[fallback], { count })
}

export const reportItemTypeMessages = defineMessages({
	project: {
		id: 'report.item-type.project',
		defaultMessage: 'project',
	},
	version: {
		id: 'report.item-type.version',
		defaultMessage: 'version',
	},
	user: {
		id: 'report.item-type.user',
		defaultMessage: 'user',
	},
	content: {
		id: 'report.item-type.content',
		defaultMessage: 'content',
	},
})

export function formatReportItemType(
	formatMessage: FormatMessage,
	type: string | undefined,
): string {
	const key =
		type && type in reportItemTypeMessages
			? (type as keyof typeof reportItemTypeMessages)
			: 'content'
	return formatMessage(reportItemTypeMessages[key])
}

export const reportTypeMessages = defineMessages({
	spam: {
		id: 'report.type.spam',
		defaultMessage: 'Spam',
	},
	copyright: {
		id: 'report.type.copyright',
		defaultMessage: 'Reuploaded work',
	},
	inappropriate: {
		id: 'report.type.inappropriate',
		defaultMessage: 'Inappropriate',
	},
	malicious: {
		id: 'report.type.malicious',
		defaultMessage: 'Malicious',
	},
	'name-squatting': {
		id: 'report.type.name-squatting',
		defaultMessage: 'Name squatting',
	},
	'missing-disclosure': {
		id: 'report.type.missing-disclosure',
		defaultMessage: 'Missing or incorrect disclosure',
	},
	'ai-images': {
		id: 'report.type.ai-images',
		defaultMessage: 'AI-generated images in icon, gallery, or description',
	},
	'fully-ai-generated': {
		id: 'report.type.fully-ai-generated',
		defaultMessage: 'Fully AI-generated project',
	},
})

export function formatReportType(formatMessage: FormatMessage, type: string | undefined): string {
	if (!type) return ''

	if (type in reportTypeMessages) {
		return formatMessage(reportTypeMessages[type as keyof typeof reportTypeMessages])
	}

	return capitalizeString(type.replace('-', ' '))
}

export const fileItemTypeMessages = defineMessages({
	file: {
		id: 'files.item-type.file',
		defaultMessage: 'file',
	},
	files: {
		id: 'files.item-type.files',
		defaultMessage: 'files',
	},
	folder: {
		id: 'files.item-type.folder',
		defaultMessage: 'folder',
	},
	folders: {
		id: 'files.item-type.folders',
		defaultMessage: 'folders',
	},
})

export function formatFileItemType(
	formatMessage: FormatMessage,
	type: string | undefined,
	plural = false,
): string {
	if (type === 'directory') {
		return formatMessage(plural ? fileItemTypeMessages.folders : fileItemTypeMessages.folder)
	}

	return formatMessage(plural ? fileItemTypeMessages.files : fileItemTypeMessages.file)
}

export const commonSettingsMessages = defineMessages({
	account: {
		id: 'settings.account.title',
		defaultMessage: 'Account and security',
	},
	appearance: {
		id: 'settings.appearance.title',
		defaultMessage: 'Appearance',
	},
	applications: {
		id: 'settings.applications.title',
		defaultMessage: 'Your applications',
	},
	authorizedApps: {
		id: 'settings.authorized-apps.title',
		defaultMessage: 'Authorized apps',
	},
	billing: {
		id: 'settings.billing.title',
		defaultMessage: 'Billing and subscriptions',
	},
	featureFlags: {
		id: 'settings.feature-flags.title',
		defaultMessage: 'Feature flags',
	},
	language: {
		id: 'settings.language.title',
		defaultMessage: 'Language',
	},
	pats: {
		id: 'settings.pats.title',
		defaultMessage: 'Personal access tokens',
	},
	profile: {
		id: 'settings.profile.navigation-title',
		defaultMessage: 'Profile',
	},
	sessions: {
		id: 'settings.sessions.title',
		defaultMessage: 'Sessions',
	},
	social: {
		id: 'settings.social.title',
		defaultMessage: 'Social',
	},
})

export const commonProjectSettingsMessages = defineMessages({
	analytics: {
		id: 'project.settings.analytics.title',
		defaultMessage: 'Analytics',
	},
	content: {
		id: 'project.settings.content.title',
		defaultMessage: 'Content',
	},
	disclosures: {
		id: 'project.settings.disclosures.title',
		defaultMessage: 'Disclosures',
	},
	description: {
		id: 'project.settings.description.title',
		defaultMessage: 'Description',
	},
	environment: {
		id: 'project.settings.environment.title',
		defaultMessage: 'Environment',
	},
	gallery: {
		id: 'project.settings.gallery.title',
		defaultMessage: 'Gallery',
	},
	general: {
		id: 'project.settings.general.title',
		defaultMessage: 'General',
	},
	license: {
		id: 'project.settings.license.title',
		defaultMessage: 'License',
	},
	links: {
		id: 'project.settings.links.title',
		defaultMessage: 'Links',
	},
	members: {
		id: 'project.settings.members.title',
		defaultMessage: 'Members',
	},
	noPermissionDescription: {
		id: 'project.settings.notice.no-permission.description',
		defaultMessage: `You don't have permission to edit this.`,
	},
	noPermissionTitle: {
		id: 'project.settings.notice.no-permission.title',
		defaultMessage: 'No permission',
	},
	tags: {
		id: 'project.settings.tags.title',
		defaultMessage: 'Tags',
	},
	upload: {
		id: 'project.settings.upload.title',
		defaultMessage: 'Upload',
	},
	server: {
		id: 'project.settings.server.title',
		defaultMessage: 'Server',
	},
	versions: {
		id: 'project.settings.versions.title',
		defaultMessage: 'Versions',
	},
	permissions: {
		id: 'project.settings.versions.permissions',
		defaultMessage: 'Permissions',
	},
	view: {
		id: 'project.settings.view.title',
		defaultMessage: 'View',
	},
	withheldVersionsWarningResolve: {
		id: 'project.versions.withheld-versions-warning.resolve-button',
		defaultMessage: 'Resolve',
	},
})

export const disclosureAiUsageMessages = defineMessages({
	code: {
		id: 'project.settings.disclosures.ai.types-code',
		defaultMessage: 'Code',
	},
	assets: {
		id: 'project.settings.disclosures.ai.types-assets',
		defaultMessage: 'Assets',
	},
	text: {
		id: 'project.settings.disclosures.ai.types-text',
		defaultMessage: 'Text',
	},
})

export const disclosureTelemetryConsentMessages = defineMessages({
	opt_in: {
		id: 'project.settings.disclosures.telemetry.consent-opt-in',
		defaultMessage: 'Opt-in',
	},
	opt_out: {
		id: 'project.settings.disclosures.telemetry.consent-opt-out',
		defaultMessage: 'Opt-out',
	},
	always_active: {
		id: 'project.settings.disclosures.telemetry.consent-always-active',
		defaultMessage: 'Always active',
	},
})

export const languageSelectorMessages = defineMessages({
	platformApp: {
		id: 'settings.language.platform.app',
		defaultMessage: 'app',
	},
	platformSite: {
		id: 'settings.language.platform.site',
		defaultMessage: 'site',
	},
	languagesDescription: {
		id: 'settings.language.description',
		defaultMessage:
			'Choose your preferred language for the {platform}. Translations are contributed by volunteers <crowdin-link>on Crowdin</crowdin-link>.',
	},
	languageWarning: {
		id: 'settings.language.warning',
		defaultMessage:
			'Changing the {platform} language may cause some content to appear in English if a translation is not available. The {platform} is not yet fully translated, so some content may remain in English for certain languages.',
	},
	noResults: {
		id: 'settings.language.languages.search.no-results',
		defaultMessage: 'No languages match your search.',
	},
	searchFieldPlaceholder: {
		id: 'settings.language.languages.search-field.placeholder',
		defaultMessage: 'Search for a language...',
	},
	searchResultsAnnouncement: {
		id: 'settings.language.languages.search-results-announcement',
		defaultMessage:
			'{matches, plural, =0 {No languages match} one {# language matches} other {# languages match}} your search.',
	},
	standardLanguages: {
		id: 'settings.language.categories.default',
		defaultMessage: 'Standard languages',
	},
	searchResults: {
		id: 'settings.language.categories.search-result',
		defaultMessage: 'Search results',
	},
})

export const paymentMethodMessages = defineMessages({
	paymentMethodCardDisplay: {
		id: 'payment-method.card_display',
		defaultMessage: '{card_brand} ending in {last_four}',
	},
	amazon_pay: {
		id: 'payment-method.amazon_pay',
		defaultMessage: 'Amazon Pay',
	},
	amex: {
		id: 'payment-method.amex',
		defaultMessage: 'American Express',
	},
	cashapp: {
		id: 'payment-method.cashapp',
		defaultMessage: 'Cash App',
	},
	diners: {
		id: 'payment-method.diners',
		defaultMessage: 'Diners Club',
	},
	discover: {
		id: 'payment-method.discover',
		defaultMessage: 'Discover',
	},
	eftpos: {
		id: 'payment-method.eftpos',
		defaultMessage: 'EFTPOS',
	},
	jcb: {
		id: 'payment-method.jcb',
		defaultMessage: 'JCB',
	},
	mastercard: {
		id: 'payment-method.mastercard',
		defaultMessage: 'Mastercard',
	},
	paypal: {
		id: 'payment-method.paypal',
		defaultMessage: 'PayPal',
	},
	paypalInternational: {
		id: 'payment-method.paypal_international',
		defaultMessage: 'PayPal International',
	},
	paypalUS: {
		id: 'payment-method.paypal',
		defaultMessage: 'PayPal',
	},
	unionpay: {
		id: 'payment-method.unionpay',
		defaultMessage: 'UnionPay',
	},
	unknown: {
		id: 'payment-method.unknown',
		defaultMessage: 'Unknown payment method',
	},
	visa: {
		id: 'payment-method.visa',
		defaultMessage: 'Visa',
	},
	venmo: {
		id: 'payment-method.venmo',
		defaultMessage: 'Venmo',
	},
	virtualVisa: {
		id: 'payment-method.virtual-visa',
		defaultMessage: 'Virtual Visa',
	},
	virtualVisaPlural: {
		id: 'payment-method.virtual-visa-plural',
		defaultMessage: 'Virtual Visas',
	},
	giftCard: {
		id: 'payment-method.gift-card',
		defaultMessage: 'Gift card',
	},
	giftCardPlural: {
		id: 'payment-method.gift-card-plural',
		defaultMessage: 'Gift cards',
	},
	charity: {
		id: 'payment-method.charity',
		defaultMessage: 'Charity',
	},
	charityPlural: {
		id: 'payment-method.charity-plural',
		defaultMessage: 'Charities',
	},
})

export const externalProjectLicenseStatusMessages = defineMessages({
	yes: {
		id: 'external-project-license-status.yes',
		defaultMessage: 'Yes',
	},
	'with-attribution-and-source': {
		id: 'external-project-license-status.with-attribution-and-source',
		defaultMessage: 'With attribution and source',
	},
	'with-attribution': {
		id: 'external-project-license-status.with-attribution',
		defaultMessage: 'With attribution',
	},
	no: {
		id: 'external-project-license-status.no',
		defaultMessage: 'No',
	},
	'permanent-no': {
		id: 'external-project-license-status.permanent-no',
		defaultMessage: 'Permanent no',
	},
	unidentified: {
		id: 'external-project-license-status.unidentified',
		defaultMessage: 'Unidentified',
	},
})

export const projectCompatibilityMessages = defineMessages({
	title: {
		id: `project.about.compatibility.title`,
		defaultMessage: 'Compatibility',
	},
	minecraftJava: {
		id: `project.about.compatibility.game.minecraftJava`,
		defaultMessage: 'Minecraft: Java Edition',
	},
	platforms: {
		id: `project.about.compatibility.platforms`,
		defaultMessage: 'Platforms',
	},
	platformsPlural: {
		id: `project.about.compatibility.platforms-plural`,
		defaultMessage: '{count, plural, one {Platform} other {Platforms}}',
	},
	environments: {
		id: `project.about.compatibility.environments`,
		defaultMessage: 'Supported environments',
	},
	gameVersions: {
		id: `project.about.compatibility.game-versions`,
		defaultMessage: 'Game versions',
	},
	loaders: {
		id: `project.about.compatibility.loaders`,
		defaultMessage: 'Loaders',
	},
	environmentsTitle: {
		id: `project.about.compatibility.environments-title`,
		defaultMessage: 'Environments',
	},
	noModLoader: {
		id: `project.about.compatibility.no-mod-loader`,
		defaultMessage: 'No mod loader',
	},
})

export const fileTypeMessages: Record<
	Labrinth.Versions.v3.FileType | 'primary',
	MessageDescriptor
> = {
	primary: defineMessage({
		id: 'version.file-type.primary',
		defaultMessage: 'Primary',
	}),
	unknown: defineMessage({
		id: 'version.file-type.unknown',
		defaultMessage: 'Other',
	}),
	'required-resource-pack': defineMessage({
		id: 'version.file-type.required-resource-pack',
		defaultMessage: 'Required resource pack',
	}),
	'optional-resource-pack': defineMessage({
		id: 'version.file-type.optional-resource-pack',
		defaultMessage: 'Optional resource pack',
	}),
	'sources-jar': defineMessage({
		id: 'version.file-type.sources-jar',
		defaultMessage: 'Sources jar',
	}),
	'dev-jar': defineMessage({
		id: 'version.file-type.dev-jar',
		defaultMessage: 'Dev jar',
	}),
	'javadoc-jar': defineMessage({
		id: 'version.file-type.javadoc-jar',
		defaultMessage: 'Javadocs jar',
	}),
	signature: defineMessage({
		id: 'version.file-type.signature',
		defaultMessage: 'Signature file',
	}),
}
