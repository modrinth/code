import dayjs from 'dayjs'

export type Product = 'web' | 'hosting' | 'app'

export type VersionEntry = {
	date: dayjs.Dayjs
	product: Product
	version?: string
	body: string
}

const VERSIONS: VersionEntry[] = [
	{
		date: `2026-12-18T18:39:21+00:00`,
		product: 'app',
		version: '0.25.0',
		body: `## Added
- Split up the content tab into separate tabs for each content type: Mods, Resource packs, Data packs and Shaders.
	- Vanilla instances will only show the Resource packs and Data packs tabs.
	- Search, filters and sorting only apply to the currently open tab. Sorts and filters are remembered for each tab. "Update all" updates every tab.
	- The content tab remembers which content type tab you last had open.
- Added custom groups to the content tab, so you can sort your content into your own sections.
	- Select some content and click "Group" to make a group from it. Drag rows, or several selected rows, between groups.
	- Rename, reorder, collapse or delete groups from their header. Deleting a group won't remove its content.
	- Groups work for every content type except resource packs, we plan to do some exciting things in the new year for resource packs!
- Added a "Group by" menu to the content tab toolbar, with None, Custom groups and Environment options.
	- Your choice is remembered for each instance and content type.
- Ctrl/Cmd-clicking a row on the content tab now selects it.
- Added a Troubleshooting tab to instance settings.
	- "Copy content list" uploads a list of your installed content and copies the link. The dropdown lets you copy it as project names, file names or links instead.
	- "Export debug info" saves a zip with the instance's logs, crash reports, configs and content list. Account details, IPs, usernames and passwords are hidden.
- Added bulk install for Cloud instances on the Library page. Select a few and click "Install" to go through them one by one.
- Added ascending and descending order to every sort option on the Library page.
- Added an empty state on the Library page with a "New instance" button when you have no instances.
- Added a transition when opening the browse page from an instance or server. The modpack card and banners collapse so the project type tabs line up.
- Added a "Choose version" option to the Install button's dropdown on browse results.
- Added sort direction to the Screenshots page, so you can now sort by name from Z to A.
- Added a search box to the Skins page.
- Added an "Activity status" setting to Social settings to control who can see when you're online and what you're playing.
- Added user search to the friends sidebar, so you can find people by username and send several friend requests at once.
- Added a profile card when you hover a friend in the friends sidebar, showing their bio, join date, friends since date and when they were last online.

## Changed
- Redesigned the content tab toolbar.
	- Replaced the "Upload files" and "Browse content" buttons with a single "Add content" button. "Upload files" is now in its dropdown.
	- Moved "Update all" next to "Add content". It now updates every tab instead of just the open one.
	- Moved filters below the toolbar as outlined chips that go solid when selected. "Updates" and "Disabled" are always there, with an "Add filter" button next to them.
	- Made "Refresh" an icon button next to the sort menu, and made sort and group by outlined dropdowns.
	- Sorting now works by name, author, last updated or date added, with a separate toggle for direction.
- Made the "Update all", update and switch version modals on the content tab open faster.
- Update all modal is now more similarly sized to the Update version modal.
- Moved content list sharing from the content tab selection bar to the new Troubleshooting tab in instance settings.
- Debug info exports in the download manager now show the instance's name and icon, and clicking a finished one shows the file in its folder.
- Moved "Relink shared instance" out of the Advanced section in the Installation tab of instance settings.
- Updated the instance settings title to match the app settings modal.
- Instance settings is now a little smaller.
- Icon selector in instance settings now matches the create instance modal.
- Redesigned the instance Files tab toolbar to match the content tab.
	- "New file" and "New folder" are now in the "Upload files" dropdown.
	- Moved search and the refresh button below the folder path.
- The folder path on the instance Files tab now starts with the instance folder name, which takes you back to the top folder.
- The back button now goes to the previous folder on the Files tab, or closes the open file.
- Redesigned the empty folder and error states on the Files tab.
- The instance Logs page console now has a minimum height, and the page scrolls on small windows.
- Renamed the instance Worlds tab to Quickplay and split it into Servers and Worlds tabs.
	- Moved "Browse servers" and "Add server" next to the tabs, and the refresh button next to the search bar.
	- Quickplay opens on whichever tab has something in it.
- Renamed the "Show Worlds tab" setting to "Show Quickplay tab".
- Highlighted worlds on the Quickplay tab now have a green outline instead of a glow.
- Hiding a world from Home with "Don't show on Home" now removes it straight away.
- Split the Library page into Installed and Cloud tabs, replacing the install status filter.
	- The Cloud tab shows shared instances that aren't installed on this device.
	- The Library page opens on the Cloud tab until you've installed something.
	- The Cloud tab has its own sort and group by settings, like last played, loader and game version.
- Redesigned the Library page toolbar to match the content tab, with filters on their own row below search.
- Changes to groups on the Library page, and deleting or leaving instances, now show up straight away.
- The "Install to play" modal now closes as soon as you click "Install", and the Library card shows "Pending install" until the download starts.
- Skipped the welcome screen when you have shared instances waiting to be installed.
- The onboarding checklist in the sidebar now collapses when you leave the Library page and opens again when you come back.
- The divider below the instance list in the left sidebar now shows a grip when you can drag it.
- Redesigned the browse page toolbar with project type tabs, a smaller search bar and page size and sort buttons styled like the content tab.
- Updated the browse page header to match the instance and server headers, showing things like game version, loader and playtime.
- Browsing content for an instance now highlights that instance in the sidebar instead of Home.
- Made switching project type tabs on the browse page faster.
- Redesigned the filters sidebar on the browse page.
	- Filter options are now chips you can include or exclude.
	- The game version filter now shows recent versions in a grid with a search box, with snapshots behind a "Show all versions" toggle.
	- Long lists only show the first few options, with a "More" button for the rest.
	- Each filter section has a "Clear" button.
	- Shift-click to select a range of game versions.
	- Filters locked to an instance have an "Unlock" button, and warn you when results might not run in that instance.
- The "Depends on" filter on the browse page now accepts more than one project.
- Loader tags on browse results now stay visible when you filter by loader.
- Browsing resource packs for an instance now only shows results for its game version. Shaders are no longer limited to it.
- Server results on the browse page no longer show the add to instance button if your server list syncs across all instances.
- Redesigned the toolbar on the project Versions tab.
	- Added a search box for version names and numbers, and a sort menu for date, downloads or version number.
	- Added a refresh button, and moved filters behind a filter button.
- "Switch version" on a project page now opens a version picker instead of taking you to the Versions tab.
- Hid the "Switch version" button on the project Versions tab, instead of showing a disabled "Installed" button.
- The install project modal now lists every loader when creating a new instance, with unsupported ones disabled.
- Made the "Continue" buttons in the create instance modal green, and stopped its dropdowns stretching to the full width.
- Redesigned the Screenshots page toolbar to match the content tab, with search, grouping and sort in one row.
- Replaced the "Add skin" card on the Skins page with an "Add skin" button, and the file picker now filters for PNG files. You can also drop a skin file anywhere on the list.
- Updated the Skins page heading and spacing to match other pages.
- Signing in now uses your saved account straight away if you only have one, instead of opening the browser.
- Friend requests now show in a Requests section of the friends sidebar with "Accept" and "Ignore" buttons, instead of a popup.
- Renamed the Active and Pending sections in the friends sidebar to Playing and Sent. Each friend now shows if they're online, offline or playing.
- Updated the "Playing as", friends and news sections of the right sidebar so they match.
- Navigation tabs across the app now have bigger text and more spacing.
- Replaced option chips with a sliding toggle, like the update channel in instance settings and the loader picker when installing a project.
- Menus with a selected option, like sort menus, now show a checkmark on the right instead of radio buttons.
- Colored buttons now have a solid, darker outline.
- Changed empty states across the app, including account settings, to use an icon instead of an illustration.
- Changed modal max size to be more consistent across modals.
- Made some general UX improvements, like tooltips on split buttons and truncated modpack names, and a smoother app update button.

## Removed
- Removed the stack of project icons from the content tab selection bar.
- Removed the "Skip" option from the "Create an instance" button on the welcome screen.
- Removed the row of filter dropdowns above browse results, since active filters now show in the sidebar.

## Fixed
- Fixed the back button closing a file on a server's Files tab without asking to save your changes.
- Fixed servers that were still loading counting as offline in the Quickplay tab's Online and Offline filters.
- Fixed "Add and play" in the add server modal trying to join a server that failed to save.
- Fixed worlds disappearing from the Quickplay tab when deleting them failed.
- Fixed uneven column widths and header labels moving when sorting the players table on the instance Share tab.
- Fixed selected instances on the Library page being deselected when creating a group from them failed.
- Fixed the "1 projects were added" message when adding a single project to an instance.
- Fixed YouTube videos in project descriptions not playing.
- Fixed some modals, like the create instance flow, not closing when you press Escape.
- Fixed floating selection bars blocking clicks on the page around them.
- Fixed button animation on new instance and settings buttons in the navbar.
- Fixed some sandboxing issues on macOS.
- Fixed Discord RPC on Linux with sandboxing enabled.`,
	},
	{
		date: `2026-12-18T18:39:21+00:00`,
		product: 'web',
		body: `## Added
- Added an "Activity status" setting to Social settings to control who can see when you're online and what you're playing.

## Changed
- Redesigned the filters sidebar on the Discover page.
	- Filter options are now chips you can include or exclude.
	- The game version filter now shows recent versions in a grid with a search box, with snapshots behind a "Show all versions" toggle.
	- Long lists only show the first few options, with a "More" button for the rest.
	- Each filter section has a "Clear" button, and the filters column now stays in view as you scroll.
	- Shift-click to select a range of game versions.
	- On mobile, filters open in a bottom sheet with "Clear all" and "Show results" buttons.
- The "Depends on" filter on the Discover page now accepts more than one project.
- Loader tags on Discover page results now stay visible when you filter by loader.
- Made switching project type tabs on the Discover page faster.
- Redesigned the toolbar on the project Versions page.
	- Added a search box for version names and numbers, and a sort menu for date, downloads or version number.
	- Added a refresh button, and moved filters behind a filter button.
- Redid the filters and pagination on the project Changelog page to match the new design.
- Navigation tabs across the site now have bigger text and more spacing.
- Replaced option chips with a sliding toggle in forms like project creation, collection visibility and payouts.
- Menus with a selected option, like the account switcher, now show a checkmark on the right instead of radio buttons.
- Colored buttons now have a solid, darker outline.
- Changed empty states across the site, including account settings, to use an icon instead of an illustration.

## Removed
- Removed the row of filter dropdowns above Discover page results, since active filters now show in the sidebar.

## Fixed
- Fixed modals not closing with Escape when a search box inside them is focused.
- Fixed floating action bars, like the one on the Projects dashboard, blocking clicks on the page around them.`,
	},
	{
		date: `2026-12-18T18:39:21+00:00`,
		product: 'hosting',
		body: `## Added
- Split up the server content tab into separate tabs for each content type, like Mods, Resource packs, Data packs and Shaders, or Plugins on Paper and Purpur.
	- Search, filters and sorting only apply to the currently open tab. "Update all" updates every tab.
- Added custom groups to the server content tab. You can create, rename, reorder, collapse and delete groups, and drag content between them.
- Added a "Group by" menu to the server content tab toolbar, with None, Custom groups and Environment options.
- Added a transition when opening Discover from the server panel. The modpack card and banners collapse so the project type tabs line up.

## Changed
- Redesigned the server content tab toolbar to match the app, with "Update all" next to "Add content", "Upload files" in its dropdown and filters as outlined chips below.
- Redesigned the server Files tab toolbar to match the content tab.
	- "New file" and "New folder" are now in the "Upload files" dropdown.
	- Moved search and the refresh button below the folder path.
- Redesigned the empty folder and error states on the server Files tab.
- Changed empty states on the server content and backups tabs to use an icon instead of an illustration.
- Changed restore buttons on the server Backups page to secondary text color.
- Made the server console buttons, like "Share" and "Expand", the same size as other buttons in the panel.
- Updated the server settings title to match other settings modals.
- Tweaked the server details in the Discover page header.
- Filters locked to your server on the Discover page now have an "Unlock" button, and warn you when results might not run on the server.
- Moved the CurseForge option above custom setup in the server setup modal.
- Setting up a server from a project now shows its author, type and version, and locks the loader if only one is supported.
- Made the "Continue" buttons in server setup green, and stopped its dropdowns stretching to the full width.
- Replaced option chips with a sliding toggle in server setup and the server General and Properties settings.
- Colored buttons now have a solid, darker outline.

## Removed
- Removed the role filter from the server Access page.
- Removed the Settings button from the server Backups page.

## Fixed
- Fixed file and folder names on the server Files tab staying highlighted after clicking them.
- Fixed uneven column widths and header labels moving when sorting the players table on the server Play page.
- Fixed floating action bars on the server Files and Backups pages blocking clicks on the page around them.
- Fixed the browser back button closing a file on the server Files tab without asking to save your changes.
- Fixed the server address, uptime and linked project not always showing in the Discover page header.
- Fixed the Plugins tab showing on the Discover page for servers that aren't running Paper or Purpur.`,
	},
	{
		date: `2026-12-11T20:07:43+00:00`,
		product: 'app',
		version: '0.24.2',
		body: `## Changed
- Allowed tabbed modals to be larger to fill more of your screen when space allows.
- Improved consistency of instance context menus, add more options before opening an instance's page.
- Improved the experience of duplicating instances. You can now set a new name + icon for the duplicate to help tell them apart.

## Fixed
- Improved accessing context menus with keyboard navigation. Shift+Enter will now open the context menu of the focused element. Leaving focus (ESC or Tab) will return focus to the original element.
- Fixed many consistency issues with light mode, adding consistent shadows to cards and buttons to make them stand out more.
- Fixed deleted shared instance notifications never going away. The notifications will now be deleted when attempting to review the content.`,
	},
	{
		date: `2026-12-11T20:07:42+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed many consistency issues with light mode, adding consistent shadows to cards and buttons to make them stand out more.
- Fixed "Under review" badge on unlisted project showing for non-project members and moderators.`,
	},
	{
		date: `2026-12-09T20:07:11+00:00`,
		product: 'app',
		version: '0.24.1',
		body: `## Fixed
- Fixed Fabric game launches with Java 8.
- Fixed issue where if you had played on 26.4 snapshots, installing or updating an instance 26.4 would have broken in-game assets.
- Fixed "missing field \`access_token\` at line 3 column 1" issue that sometimes happens when the app opens.
- Fixed issue with shared instances where sometimes a project version being unavailable blocked installs.`,
	},
	{
		date: `2026-12-09T20:07:11+00:00`,
		product: 'web',
		body: `## Changed
- Changed landing page search prompt from "leave" to "create"
- Changed landing page "notifications" to use actual versions from featured projects instead of made-up versions for random projects.
- Updated the design of the user billing settings page.

## Removed
- Removed option to change Modrinth+ billing interval since it did not work.

## Fixed
- Fixed styling of project cards on home page to match the landing page style.
- Fixed some error edge cases with user billing.
- Fixed the alignment of 2FA UI.`,
	},
	{
		date: `2026-12-02T15:36:54+00:00`,
		product: 'app',
		version: '0.24.0',
		body: `## Added
- Sandboxing, which launches instances in an isolated environment that limits what mods can access on Windows, macOS, and Linux.
	- The Sandboxing tab under Instance defaults in the app settings modal turns the sandbox on for all instances.
	- Sandboxed instances can use the network and read the Downloads folder by default unless you turn these options off.
	- Read-only access to the Documents folder and access to other folders you choose are available as toggle options.
	- Turning off the sandbox opens a confirmation modal that lists what a malicious mod could do.
	- Mods in a sandboxed instance can't read browser data, Discord data, SSH keys, or other launchers' account files.
	- File pickers, links, opening folders, and dragging files into the game work in sandboxed instances.
	- Multiplayer sign-in and Realms work in sandboxed instances, including on Minecraft 1.15 and older.
	- [For more information, read the news article.](https://modrinth.com/news/article/sandboxing/)

## Changed
- The Java and memory, Window, Launch hooks, and Sandboxing tabs of instance settings show whether the instance uses your app defaults.
	- Select \`Customize\` to change these settings for that instance only.
	- Select \`Reset to app defaults\` to go back to the defaults from the Settings modal.
	- \`App settings\` replaces \`Manage default settings\` and opens the matching tab of the Settings modal.
- Changes in the Settings modal, instance settings, and the Game settings modal now save as soon as you make them.
	- Removed the save and discard bar and the prompt about unsaved changes when you switch tabs or close.

## Fixed
- Fixed modpack updates failing with "Modpack data invalid" when the installed version of the modpack was deleted from Modrinth.
- Fixed install reports in "Inspect details" naming the wrong modpack version when a version could not be found.
- Fixed the missing apostrophe in the \`Don't install\` button of the unrecognized files warning.

## Security
- Fixed issue where drag and dropping jar files into the content tab would bypass external file warning alerts.`,
	},
	{
		date: `2026-12-02T15:36:54+00:00`,
		product: 'web',
		body: `## Changed
- Changes on the Display, Language, Profile, and Social settings pages now save as soon as you make them, without a save bar.`,
	},
	{
		date: `2026-11-30T19:30:53+00:00`,
		product: 'app',
		version: '0.23.6',
		body: `## Added
- Added support for Minecraft 26.4 to Sync game settings.
- Added the Improved fog and Prefer DXGI present video options to Game settings for Minecraft 26.4.
- Added the Repeat recipe/trade keybinding to Game settings for Minecraft 26.4.
- Added extra debug information when "Check java" action fails in java installation settings page.

## Changed
- Date formatting now shows smaller units to help show time more accurately, and no longer rounds up.
- Changed tooltip animation max distance to be half of what it was, so tooltips don't zoom across the screen anymore.
- Updated the Social interactions keybinding in Game settings to sync with the Other players keybinding in Minecraft 26.4.
- Updated app analytics to use new system instead of Posthog.

## Fixed
- Fixed .mrpack exports not using the specified name.
- Dramatically improved performance of instance content loading and checking for updates.
- Fixed SVG files being pickable when selecting an instance icon despite not working.
- Fixed .mrpack exports failing if the instance has invalid characters in its name.
- Fixed instance import not working when using the app via Flatpak.
- Fixed cache issue relating to minecraft account information.`,
	},
	{
		date: `2026-11-30T19:30:53+00:00`,
		product: 'web',
		body: `## Changed
- Improved API error handling on frontend to show more human-readable errors when possible.
- Date formatting now shows smaller units to help show time more accurately, and no longer rounds up.
- Changed the Reauthentication modal text to sound less technical.
- Changed tooltip animation max distance to be half of what it was, so tooltips don't zoom across the screen anymore.

## Fixed
- Fixed the Two-factor authentication modal's title not displaying properly.
- Improved Legacy Fabric and Orinthe loader detection.
- Fixed some spacing issues on project pages above the sidebar on mobile.`,
	},
	{
		date: `2026-11-24T20:34:37+00:00`,
		product: 'app',
		version: '0.23.5',
		body: `## Security
- Modrinth App will now swap out Minecraft libraries on instance launch that don't match what is recorded by the metadata service.

## Added
- Added a section on the sidebar of Create Aeronautic's page for the Game Awards nomination.

## Changed
- When searching for filter options, a "No results" message will now show when there are no filters available for the query.`,
	},
	{
		date: `2026-11-24T20:34:37+00:00`,
		product: 'hosting',
		body: `## Added
- Added feature to automatically restart servers when crashing after starting.

## Changed
- The "Memory" card now uses the more accurate Java heap memory number instead of container memory.`,
	},
	{
		date: `2026-11-24T20:34:37+00:00`,
		product: 'web',
		body: `## Changed
- Fixed loading spinner when re-focusing an org or collection page.`,
	},
	{
		date: `2026-11-19T01:42:50+00:00`,
		product: 'web',
		body: `## Changed
- Moved re-authentication prompt to before you perform actions so your state is not lost when you go to save.`,
	},
	{
		date: `2026-11-18T20:04:02+00:00`,
		product: 'web',
		body: `## Added
- Added a section on the sidebar of Create Aeronautic's page for the Game Awards nomination.

## Changed
- When searching for filter options, a "No results" message will now show when there are no filters available for the query.`,
	},
	{
		date: `2026-11-18T19:26:47+00:00`,
		product: 'web',
		body: `## Changed
- Updated c2pa restrictions to include Anthropic's declaration.
- Improved the load time of playtime and download count charts on the Analytics page.

## Security
- Fixed payments accepting a charge that belongs to another account.`,
	},
	{
		date: `2026-11-18T19:26:47+00:00`,
		product: 'app',
		version: '0.23.4',
		body: `## Changed
- Skin previews on the Skins page now load faster, at about 20-30 ms per skin.
- Replaced the username field in Profile settings with a Change username button that opens the website, and added a Refresh profile button.
- Raised the shared instance limits to 16,384 files and 2 GB per version.
- Use paste.modrinth.com for app logs and errors to make support easier.

## Fixed
- Fixed modpacks failing to install when an override file has a name that Windows does not allow, such as \`CON.txt\`.
- Fixed shared instances failing to install a file after you chose to continue past the external files warning.
- Fixed instance icons larger than 8192 pixels failing to load.
- Fixed instance creation failing when the instance icon can't be downloaded.
- Fixed Java 16 and 18 failing to install on macOS and Linux.
- Fixed local NeoForge mods showing their banner instead of their icon in the instance content list.
- Fixed game settings changed while Modrinth App was closed being overwritten on the next launch when Sync game settings is on.
- Fixes some issues with importing instances from CurseForge, Prism and MultiMC.

## Security
- Disabled base64 intrinsics to prevent java4shell.
- Fixed "Export debug info" in Troubleshooting settings including sensitive information.
- IP addresses, computer usernames in file paths, and other sensitive information is now censored in instance logs and debug info exports.`,
	},
	{
		date: `2026-11-18T19:26:47+00:00`,
		product: 'hosting',
		body: `## Security
- Fixed payments accepting a charge that belongs to another account.`,
	},
	{
		date: `2026-11-13T17:27:08+00:00`,
		product: 'web',
		body: `## Security
- Re-authentication is now required for sensitive privileged actions.
- Changed how session authentication works to use one-time codes to prevent accidentally sharing your session token.`,
	},
	{
		date: `2026-11-11T20:21:02+00:00`,
		product: 'app',
		version: '0.23.2',
		body: `## Added
- Reset to default button next to each setting on the Java and memory, Window, and Launch hooks tabs of instance settings.
- Save and discard bar in instance settings, which asks before you switch tabs or close with unsaved changes.
- Recommended Java version for the instance's Minecraft version on the Java and memory tab of instance settings.
- Added an advanced settings for installation settings which allows you to relink an instance to a shared instance if you unexpectedly leave or get unlinked.

## Changed
- "Copy ad details" in Troubleshooting settings is disabled if there isn't an ad or you have Modrinth+ or don't see ads for another reason.
- Redesigned the App directory setting in Resource management settings.
	- Selecting the current app directory path copies it to the clipboard.
	- Change directory opens a modal that shows the current and new folders, with options to move and restart now or move on next launch.
	- A pending move shows a warning with options to cancel the move or move and restart now.
	- The Change directory modal blocks a folder inside the current app directory, or one that contains it, and asks you to close running instances first.
	- The Change directory modal recommends a folder over the top level of a drive.
- Moving the app directory copies files in parallel and checks every copied file before Modrinth App switches to the new folder.
- The splash screen shows the progress of an app directory move with the message "Moving your app directory...".
- Removed the override toggles from the Java and memory, Window, and Launch hooks tabs of instance settings.
	- Settings show the default value until you change it.
	- Changed settings save only when you select Save.
- Redesigned the Java installation picker in instance settings and app settings.
	- The selected path copies to the clipboard when selected.
	- A label shows whether the selected Java installation is valid.
	- Browse and Edit path moved into the menu next to the Detect button.
	- Install Java now names the version that it installs.
- Instances that use the default Java installation now use the installed Java version that the instance's Minecraft version recommends.
- Renamed "Custom memory allocation", "Custom Java arguments", "Custom environment variables", and "Custom Java installation" in instance settings to remove "Custom".
- Width and height in instance window settings each have their own reset button.
- Replaced the fade at the bottom of the settings sidebar with a divider line.
- Improved stability of detecting when you've been kicked or removed from a shared instance.
- Changes to shared instance reporting & moderation flows.

## Fixed
- Fixed extra space at the bottom of the app settings sidebar when no update is downloading.
- Fixed issue where sometimes the app would not open due to a file system issue.
- Fixed quick instance switcher resize action not persisting across app launches.
- Fixed issue where doing a bulk update could break if a mod being updated now depended on a project which was already installed as an external file.
- Fixed issue where the server icon would not show up in the cloud "Shared by" tooltip on the library page.
- Fixed issue when using the browse page from an instance where going to a project's version page would have invalid filters applied.
- Fixed issue when using the browse page from an instance where going to a project's version page would have an invalid page number applied.`,
	},
	{
		date: `2026-11-11T20:21:02+00:00`,
		product: 'web',
		body: `## Added
- Added "Use signed out" to keep your session active but view the site as if you were signed out.

## Fixed
- Fixed username taken error not being clear.`,
	},
	{
		date: `2026-11-11T20:21:02+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed issue on mobile with the server panel settings modal being completely unusable.`,
	},
	{
		date: `2026-11-05T14:54:12+00:00`,
		product: 'app',
		version: '0.23.1',
		body: `## Fixed
- Fixed issue with "Install to instance" not working via the browse page.`,
	},
	{
		date: `2026-11-03T21:57:54+00:00`,
		product: 'app',
		version: '0.23.0',
		body: `## Added
- Shared instances you've joined but haven't installed on your device now appear on the Library page.
- Install status and Owner filters on the Library page.
- "Shared by" labels on shared instance cards in the Library page, showing who owns each one.
- A "Hide from library" option in the instance menu and on the instance page.
	- Hidden instances don't appear on the Library page or in the quick instance switcher.
	- Hidden instances are listed under Settings > Behavior, where you can show them again.
- Leave and Unpublish options for shared instances that aren't installed, including for several instances selected at once on the Library page.
- A "Skip" option on the welcome screen's "Create an instance" button.

## Changed
- The instance page now checks for shared instance updates every minute and when the app regains focus.
- Shared instance invite notifications now have a single "Review" button that opens the install preview. The invite is only accepted when you press Install.
- A shared instance that can no longer be found now shows "Shared instance unavailable" and keeps your installed content linked.
- Toggling content in the instance Content tab now applies immediately instead of locking the list.
- Renamed "Show installation tasks" to "Show tasks" in the download manager.
- Renamed the "Servers" breadcrumb to "Hosting".
- Updated translations. Want to help translate Modrinth App? [Click here.](https://translate.modrinth.com/)
- Improved load times for various project, shared instances and author icons across the app.
- Reinstalling a shared instance you own now downloads the last version you pushed and shows a notice that changes you hadn't pushed aren't included.
- The instance page now shows an "Update available" notice when you pushed changes to a shared instance from another Modrinth App installation.
- Pushing an update to a shared instance is now blocked until you download a newer version that was pushed from another installation.

## Removed
- Removed the duplicate "Unpublish shared instance" controls from the Installation tab of instance settings. They remain in the Sharing tab.
- Removed "Edit icon" tooltip from the Instance icon edit interaction as it made no sense.

## Fixed
- Fixed installing content ignoring the instance's update channel, so a release-only instance could receive a beta or alpha version.
- Fixed \`.mrpack\` exports including \`.quilt\`, \`.cache\`, \`.bobby\`, \`.voxy\`, and \`.git\` folders.
- Fixed freshly installed shared instances missing config files from the owner's first push.
- Fixed "database is locked" errors while installing shared instances.
- Fixed installs failing immediately with a rate limit error. They now wait up to 30 seconds for the limit to clear.
- Fixed data not refreshing after switching back to the app window.
- Fixed older project links losing their game version and loader filters when opened.
- Fixed dropped skin files showing a generic error instead of the reason.
- Fixed issue where installing some modpacks would cause a "Please verify and repair your instance" error.
- Fixed issue with the "Export debug zip" action in Troubleshooting not working.
- Fix "Unsupported content destination error" when installing some modpacks.`,
	},
	{
		date: `2026-11-03T21:57:54+00:00`,
		product: 'web',
		body: `## Added
- Added a one-time notification for Modrinth Hosting customers and former customers about the [Server Play](https://modrinth.com/news/article/server-play/) update.
- Show a proper error message when user enters an invalid custom license name.

## Changed
- Server region tags on server project cards and pages now show a country flag, with the region name on hover.
- Floating action bars, such as the project selection bar on the dashboard, are now narrower.
- Updated translations. Want to help translate modrinth.com? [Click here.](https://translate.modrinth.com/)

## Fixed
- Fixed the ping tag on server project pages not showing when the ping is 0 ms.
- Fixed truncation tooltips appearing on single-line labels that did not overflow.
- Fixed issue where uploading a version where \`fabric.mod.json\` in \`.zip\` files incorrectly classifies it as a Fabric mod, even though Fabric mods must be \`.jar\``,
	},
	{
		date: `2026-11-03T21:57:54+00:00`,
		product: 'hosting',
		body: `## Added
- Play tab in the server panel. "Play server" opens Modrinth App straight into the server, and you can invite friends by Modrinth username or link, push updates to their instances, and download the player content as an \`.mrpack\`. [Read the blog post](https://modrinth.com/news/article/server-play/) for more information.
- "Enabled for" column in the Content tab to choose whether each item is installed on the server, shared with players, or both.
- One-time migration for existing modded servers, which backs up the server and reinstalls its content the first time you share it from the Play tab.
- "Upload a CurseForge modpack" option when setting up or resetting a server, from a CurseForge link or file, with automatic server pack detection.
- Mods, plugins, and data packs can now be chosen as the starting content when setting up or resetting a server, not only modpacks.
- Environment filter on Discover when browsing content for a server, with "Player and server", "Server only", and "Player only" options.
- Resource packs and shaders can now be installed to a server from Discover.
- "Enabled for" and "Warnings" filters in the Content tab, including "Server-only content" and "Compatibility unknown".
- Warning icon on content enabled somewhere it may not work, such as a client-only mod on the server.
- Confirmation modal when enabling content on a side it isn't designed for, or disabling it on a side that needs it. Turn it off with "Warn about incompatible or required content" in the General tab.
- Sort and filter options in the Modpack content modal.
- Mods and plugins that aren't published on Modrinth now show the icon and version embedded in their file.
- Update channel setting in the General tab of the server settings modal to choose whether beta and alpha versions are offered as updates.
- Sharing tab in the server settings modal to view and revoke invite links, and to unpublish the shared instance.
- The hostname field in the General tab now checks whether the subdomain is available as you type.
- Prompt to push config changes to players after saving a file in the \`config\` folder on the Files tab.
- Starting or restarting a server with unshared changes now offers to push the update first.
- Activity log entries for enabling or disabling content on the server or for players, and for resetting world data.
- Opening a project from a server's Discover page now carries the selected game version and loader to its Versions tab.

## Changed
- Hosting region names now name the city, such as "United States (Dallas)" instead of "Central North America".
- Modpack uploads now show progress inside the setup modal instead of a separate progress modal.
- Renamed "Re-install modpack" to "Reinstall modpack".
- The Joined column in the Access tab now comes before Role and is the default sort.
- Content tab toggles now apply immediately instead of locking the list while saving.
- Backup slot cards subtext has changed to be easier to understand what the types are, and when an automatic backup will occur.
- Updated translations. Want to help translate Modrinth Hosting? [Click here.](https://translate.modrinth.com/)

## Removed
- Removed "Install CurseForge pack" from the Files tab upload menu. CurseForge packs are now installed from the setup and reset flows.
- Removed "Edit icon" tooltip from the server icon edit interaction as it made no sense.

## Fixed
- Fixed the server icon flashing whenever server details refreshed.
- Fixed "Reset icon" erroring on servers without a custom icon.
- Fixed Start and Restart sending duplicate requests when clicked repeatedly. The button now shows "Starting server..." while waiting.
- Fixed the console and statistics not reconnecting after a dropped connection once the session token had expired.
- Fixed every selected project on Discover showing as installing when only one was.
- Fixed issue with backup counters being incorrect with what was actually stored on the backend.`,
	},
	{
		date: `2026-10-29T14:44:43+00:00`,
		product: 'app',
		version: '0.22.1',
		body: `## Changed
- File drop areas, such as in the Skin selector, now highlight while dragging and show a spinner while files process.
- Updated translations. Want to help translate Modrinth App? [Click here](https://translate.modrinth.com/)
- Depends on filter styling for app.

## Removed
- Removed "Verify and restore" action from the Resources tab of app settings.

## Fixed
- Fixed Minecraft 1.8.9 failing to launch on Apple Silicon Macs.
- Fixed Modrinth App slowing down or stalling while installing or updating large amounts of content.
- Fixed files dragged into Modrinth App dropping onto the wrong area on macOS and Linux with display scaling.
- Improved loading speed of the Versions page for projects that support many game versions.
- Fixed searchable dropdowns flickering while typing. Selecting the arrow icon now opens and closes the dropdown.
- Fixed instance name sort to also be alphanumerical instead of only alphabetical.
- Fixed issue where you cannot open an instance with track pad.
- Fixed drag to resize slider is to handle multiple jump back in columns.
- Padded bottom of search filters in sidebar since last item can be covered by "Upgrade to Modrinth+" link.`,
	},
	{
		date: `2026-10-29T14:44:43+00:00`,
		product: 'web',
		body: `## Changed
- File drop areas, such as version file uploads, now highlight while dragging and show a spinner while files process.
- Updated translations. Want to help translate modrinth.com? [Click here](https://translate.modrinth.com/)

## Fixed
- Fixed the withdrawal modal showing a generic error instead of the reason a withdrawal failed.
- Fixed a duplicate colon after “Sort by” on the home page.
- Improved loading speed of the Versions page for projects that support many game versions.
- Fixed broken Edit collections modal.
- Fixed the “no projects” message on empty user profiles making the page and navigation bar wider than the screen on mobile.
- The publishing checklist now requires server projects that use another project’s modpack to select a public version.
- Fixed searchable dropdowns flickering while typing. Selecting the arrow icon now opens and closes the dropdown.`,
	},
	{
		date: `2026-10-29T14:44:43+00:00`,
		product: 'hosting',
		body: `## Added
- You can now use the icon editor to create an icon for your server in the General settings tab of the server panel settings modal.

## Changed
- Updated translations. Want to help translate Modrinth Hosting? [Click here](https://translate.modrinth.com/)
- When resubscribing to a Modrinth Hosting server, it will now let you switch payment method and preview the tax (if any) that you will be additionally charged.

## Fixed
- Fixed the Created and Created by columns being too narrow in the backup history table on the Backups tab.
- Depends on search filter opened below, where it can be covered by app ad box.`,
	},
	{
		date: `2026-10-21T22:15:59+00:00`,
		product: 'web',
		body: `## Changed
- Updated the design of the settings pages for PATs, sessions, and applications.
- Use notifications for collection icon too big error instead of browser pop-up.

## Fixed
- Fixed how publishing checklist insufficient gallery images nag used resource pack copy for shader projects.
- FIxed timeframe picker in analytics and activity log dropdown.`,
	},
	{
		date: `2026-10-21T22:15:59+00:00`,
		product: 'hosting',
		body: `## Added
- Added a new Backup settings page in the server panel settings modal. You can now turn on or off automatic backups, set the automatic backup cadence and decide how many backup slots are allocated to manual backups vs. automatic backups.

## Changed
- Redesigned the Backups tab in the server panel. It's now clearer how many backup slots you have left, and how many slots are being allocated to automated backups.`,
	},
	{
		date: `2026-10-21T22:15:59+00:00`,
		product: 'app',
		version: '0.22.0',
		body: `## Added
- Shared instances can now include any file in the instance, not just config files.
- A storage allowance meter in the Push update modal, which shows how far over the limit an update is.
- The download manager now shows shared instance updates as they upload, with progress and upload speed.

## Changed
- Redesigned the Push update modal with separate Changes and Files tabs.
- Players joining or updating a shared instance no longer download files they already have.
- Executables can't be pushed to shared instances, and the Files tab in the Push update modal marks them as "File type not allowed".

## Fixed
- Fixed \`.DS_Store\` files showing up in the Files tab of an instance.
- Fixed folders in the shared instance file picker not expanding to show all of their contents.`,
	},
	{
		date: `2026-10-19T16:13:11+00:00`,
		product: 'app',
		version: '0.21.11',
		body: `## Changed
- Replaced the ended Medal free server promotion in the sidebar with the current Modrinth Hosting promotion.

## Fixed
- Fixed the Play button not launching the game, or taking several minutes, after Modrinth App had been open for a while.
- Fixed launcher logs taking up disk space indefinitely. Logs older than 14 days are now deleted when Modrinth App starts.
- Fixed the app database growing over time by removing cached project and version data that expired more than a week ago.`,
	},
	{
		date: `2026-10-16T17:26:37+00:00`,
		product: 'app',
		version: '0.21.10',
		body: `## Added
- Added a new "Report ad" action in the troubleshooting tab of the app settings modal.

## Changed
- Updated translations. Want to help translate Modrinth App? [Click here](https://translate.modrinth.com)
- Mods can now be installed, enabled, disabled, or removed while the instance is running.
- Reorganized the Settings modal into Display, Account, Instance defaults, and System sections.
	- Default Java and memory, Window, and Launch hooks settings now each have their own tab under Instance defaults.
	- Moved Java installations into the Java and memory tab.
	- Renamed the Synced settings tab to Syncing.
	- Split the Resource management tab into Resources and Troubleshooting tabs.
	- Renamed \`Purge cache\` to \`Clear cache\` on the Troubleshooting tab.
- Reorganized the instance settings modal into Instance and Game sections.
	- Java and memory, Window, Launch hooks, and Syncing are now separate tabs that replace the Sync overrides tab.
	- Each Game tab has a \`Manage default settings\` button that opens the matching tab in the Settings modal.
- Refreshed the sidebar, backgrounds, and scrollbars in the Settings, instance settings, and server settings modals.
- Settings modals that open on a specific tab now scroll the sidebar to show that tab.

## Fixed
- Fixed a blank modal when joining a server whose modpack is unavailable or under review.
- Fixed sometimes constant high CPU usage on Linux due to database issue.
- Fixed command history syncing to new instances when command history syncing is turned off.
- Fixed instance shortcuts dropping the part of the name after a dot.
- Fixed the update modal on the Content tab closing when another project finishes updating.
- Fixed the Content tab and Discover page losing their scroll position after returning from a project page.
- Fixed the Content tab search clearing after returning from a project page.
- Fixed beta and alpha version badges using different colors in the update and switch version modals.
- Fixed mods showing as installed after the install failed.
- Fixed an issue where sometimes you were unable to launch the app after updating from a super old app version.
- Fixes webview errors when exporting debug information from app settings.
- Fixed "CancelledError" error notifications appearing when switching pages.
- Fixed some issues with bad performance when the app makes a backup of your instance before doing any content related operations.`,
	},
	{
		date: `2026-10-16T17:26:37+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations. Want to help translate Modrinth? [Click here](https://translate.modrinth.com)
- Updated slug suggestions to handle character restrictions.

## Fixed
- Fixed uploads failing for project files whose names start or end with a space.

## Security
- Fixed an issue with PayPal account linking (thanks foksha!)`,
	},
	{
		date: `2026-10-16T17:26:37+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations. Want to help translate Modrinth Hosting? [Click here](https://translate.modrinth.com)

## Fixed
- Fixed beta and alpha version badges using different colors in the update and switch version modals.
- Fixed a performance issue when downloading files from the files tab.`,
	},
	{
		date: `2026-10-09T22:49:09+00:00`,
		product: 'web',
		body: `## Changed
- Changed the Discord link on the error page to a support link.
- Updated graphics used for Modrinth Hosting ad.

## Removed
- Removed Modrinth Hosting x Medal five-day trial promo.`,
	},
	{
		date: `2026-10-07T19:34:12+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed how download modal's compatible version selector completely disappears if a version with no additional files is selected.
- Fixed project icon appearing set even when the file size is too large.`,
	},
	{
		date: `2026-10-07T19:34:12+00:00`,
		product: 'app',
		version: '0.21.9',
		body: `## Fixed
- Improved Modrinth sign-in to support deeplinking, improve security, and fix random sign-outs due to shared tokens with the website.
- Fixed \`missing field synced_options\` error.`,
	},
	{
		date: `2026-10-06T19:48:42+00:00`,
		product: 'app',
		version: '0.21.8',
		body: `## Fixed
- Fixed an issue when opening the app relating to \`synced_options\``,
	},
	{
		date: `2026-10-06T18:58:20+00:00`,
		product: 'app',
		version: '0.21.7',
		body: `## Added
- Added a "Export debug info" button to the Resource management page in app settings which support can use to help identify any problems you are currently having.
- Added the Christina skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Dani skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Fishy skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Hal skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Hedwig skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Hex skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Jellyfish Girl skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Loge skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Paw Prints skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Penguin Onesie skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Pig Onesie skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Tim skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Valorie skin from the Dungeons Hero skin pack to the Skin selector page.
- Added the Darian skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Edson skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Eshe skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Esperanza skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Flores skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Gaston skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Greta skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Gubbis skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Javier skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Kellen skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Mats skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Nuru skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Pim skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Qamar skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Raven skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Ren skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Riggs skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Stella skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Tula skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Valorie skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Violet skin from the Dungeons II Hero skin pack to the Skin selector page.
- Added the Big Foot skin from the Wilderness Bound skin pack to the Skin selector page.

## Changed
- If you use the "Update all" button and there's only one project, it will use the normal "Update project" modal/flow.

## Fixed
- Fixed some issues with the download manager where tasks would be stuck "Pending..." or on another specific stage.
- Fixes issues with some update all actions failing.
- Fixed project compatibility panel showing only one supported environment when a project might actually support more.
- Fixes some issues with failed install jobs for an instance that was deleted causing the app to sometimes freeze on launch.
- Fixed issue where you could only pick a specific version of Java in the "Custom Java installation" override in instance settings.
- Fixed an issue with Update all where if you already had two files of the same project installed it would fail.
- Fixed issue with linked modpack instances where the bundled sponsored servers of some modpacks would be automatically synced across all your instances.
- Fixed issue where disabling content in the content tab would reset it's "Date added" so the sort broke.
- Fixed "modpack data invalid" when using the Update all flow in the content tab.
- Fixes issue when pushing an update for a shared instance where if you have two content items installed from the same project but different versions it would error out and break. Now it is handled correctly.
- Fixes bug when installing a non-modpack when it tries to install the content before the instance has actually been set up yet.
- Fixed window growing bug on Windows.`,
	},
	{
		date: `2026-10-06T18:58:20+00:00`,
		product: 'web',
		body: `## Added
- Added a "No results found for your query!" on the landing page search example if there are no results.

## Fixed
- Fixed an issue in project settings where valid SPDX license codes were being rejected.
- Fixed project compatibility panel showing only one supported environment when a project might actually support more.
- Fixed an issue with link validation where some repository links would be invalid.

## Security
- Fixed a security issue relating to our email templating system.`,
	},
	{
		date: `2026-09-27T18:59:10+00:00`,
		product: 'app',
		version: '0.21.6',
		body: `## Added
- Added a new modal for Update all in the Content tab of your instance. You can now select each version for each project that needs an update, and view the changelogs, all in one place.

## Changed
- Bulk update operations now go through the download manager, rather than preventing you from leaving the content tab while it installs the updates.

## Fixed
- Fixed relying on external metadata for already-installed loader verisons.
- Fixed close button icon in the window controls not turning red on hover.
- Fixed text overlapping into \`<details>\` in markdown descriptions.`,
	},
	{
		date: `2026-09-27T18:59:10+00:00`,
		product: 'hosting',
		body: `## Added
- Added a new modal for Update all in the Content tab of the server panel. You can now select each version for each project that needs an update, and view the changelogs, all in one place.`,
	},
	{
		date: `2026-09-27T18:59:10+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed text overlapping into \`<details>\` in markdown descriptions.`,
	},
	{
		date: `2026-09-23T09:31:02+00:00`,
		product: 'app',
		version: '0.21.5',
		body: `## Changed
- Changed how some app settings are stored.
- Added a setting to refocus Modrinth App when Minecraft closes - this is disabled by default.

## Fixed
- Fixed some issues where "Database is locked" errors would occur.
- Fixed an issue where renaming an externally uploaded file in File Explorer or Finder would prevent an instance's linked modpack from being updated.
- Fixed "Instance not found" issue with super old pre-0.9.0 instances with folder naming that isn't allowed now.
- Fixed performance issues loading instance pages.
- Fixed navigation crash issue.
- Fixed download manager always showing "Needs attention" tooltip when no attention is needed.
- Fixed issue where if you had any screenshots which were symlinked it would break the app's screenshot pages.
- Fixed issue with keybind inputs treating Alt Gr as Left Ctrl on Windows.
- Fixed issue where syncing command history would break instance duplication action.`,
	},
	{
		date: `2026-09-23T09:31:02+00:00`,
		product: 'web',
		body: `## Changed
- Increased icon file size limit from 256KiB to 512KiB`,
	},
	{
		date: `2026-09-16T16:37:03+00:00`,
		product: 'app',
		version: '0.21.4',
		body: `## Fixed
- Fixes issue for some users not being able to launch the game
- Fixed some styling and snapping issues with slider inputs.`,
	},
	{
		date: `2026-09-15T17:44:10+00:00`,
		product: 'app',
		version: '0.21.3',
		body: `## Added
- Added validation of Minecraft libraries on launch.

## Changed
- Reverted usage of links instead of duplicated content due to issues with a couple mods.`,
	},
	{
		date: `2026-09-15T17:44:10+00:00`,
		product: 'web',
		body: `## Fixed
- Make analytics chart tooltips render crisper on Chromium browsers.`,
	},
	{
		date: `2026-09-14T17:25:37+00:00`,
		product: 'app',
		version: '0.21.2',
		body: `## Fixed
- Fixed logo on macOS appearing below traffic light buttons.`,
	},
	{
		date: `2026-09-14T16:37:42+00:00`,
		product: 'app',
		version: '0.21.1',
		body: `## Changed
- Changed resource management icon to microchip.

## Fixed
- Fixed the alignment of the Modrinth logo on windows and linux
- Fixed issue with Resource management tab not loading when calculating storage usage.
- Fixed issue with Sync overrides toggles not showing true state until clicked on.`,
	},
	{
		date: `2026-09-14T15:44:10+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed the unsaved changes banner not showing up in Hosting settings.
- Fixed non-USD currencies appearing broken in pricing for Modrinth Hosting.
- Fixed issue on the invite modal for the Access tab where the friends list would overflow out of the modal container.`,
	},
	{
		date: `2026-09-14T15:44:10+00:00`,
		product: 'app',
		version: '0.21.0',
		body: `## Added
- Added a download manager showing installation progress, download speeds, estimated time remaining, and groups for active, completed, and failed tasks.
- Added controls to pause, resume, and cancel ongoing installations in the download manager.
- Added a Content storage section in Resource management showing disk usage for unique, shared, and unused content.
- Added controls to limit or clear unused downloads in Resource management, including mods, packs, Minecraft files, and Java installations.
- Added automatic cleanup of unused downloads when the cache exceeds its configured limit.
- Added "Verify and repair" in Content storage to check for missing or damaged files, repair recoverable files, and report remaining problems.

## Changed
- Consolidated identical mods, resource packs, shader packs, and data packs across new and existing instances to reduce disk usage.
- Improved repeat modpack installations by reusing cached mrpack downloads.
- Updated the Files tab to make managed mods and packs read-only, with changes handled through the Content tab. If you are adding custom content you must do it through the Upload button on the Content tab.
- Improved recovery from interrupted app directory moves to preserve instances and shared content.
- The "Managed content" card will not be shown for server project linked instances which do not have any content, e.g they are a vanilla server.

## Fixed
- Fixed issue with shared instances where an installed project which has been deleted from Modrinth would block you from pushing an update. It will now be treated as an external file.
- Fixed issue with resource pack syncing where resource packs with missing \`pack.mcmeta\` files would completely block syncing from happening for all packs.
- Fixed issue in the content tab for uploaded resource packs having mc color codes in their names. Now they are removed.
- Fixed "Minimise on launch" setting not working as intended.
- Fixed Alt + Tab causing Modrinth App to crash on windows for some users.
- Fixed spacing on language group headers
- Fixed failed or interrupted modpack updates leaving instance files partially replaced by restoring the previous content.
- Fixed duplicated instances losing content update locks.
- Fixed formatting codes showing in world names.
- Fixed file size limit for profile pictures not being correctly notified about in the profile settings page.
- Fixed non-USD currencies appearing broken in pricing for Modrinth Hosting.
- Fixed issue with Allocated memory setting not saving correctly.
- Fixed issue on Share modal for shared instances where the friends list would overflow out of the modal container.`,
	},
	{
		date: `2026-09-14T15:44:10+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed spacing on language group headers
- Fixed non-USD currencies appearing broken in pricing for Modrinth Hosting and Modrinth+.`,
	},
	{
		date: `2026-09-14T02:29:42+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed project 404 errors.`,
	},
	{
		date: `2026-09-14T00:11:58+00:00`,
		product: 'web',
		body: `## Changed
- Updated the images on the Modrinth Hosting landing page.
- Tooltips now appear only after a delay, no longer re-open when quickly moving to another nearby tooltip, smoothly animate between positions, and have a slight delay before closing to bring them closer to typical tooltip guidelines. Tooltip animations have also been improved to be smoother.
- Added a slight selection animation to selecting the different tabs of the app.

## Fixed
- Fixed focus trapping of modal menus.
- Fixed many screen reader issues. A lot more work still needs to be done here, but certain parts of the app should be much better with screen readers now.`,
	},
	{
		date: `2026-09-14T00:11:58+00:00`,
		product: 'app',
		version: '0.20.5',
		body: `## Changed
- Tooltips now appear only after a delay, no longer re-open when quickly moving to another nearby tooltip, smoothly animate between positions, and have a slight delay before closing to bring them closer to typical tooltip guidelines. Tooltip animations have also been improved to be smoother.

## Fixed
- Fixed focus trapping of modal menus.
- Fixed the action bar in the modpack content modal displaying below the modal.`,
	},
	{
		date: `2026-09-11T19:36:35+00:00`,
		product: 'web',
		body: `## Changed
- The random project carousels on the home page and app landing page now pull from the [Featured projects](https://modrinth.com/collection/YV97U1kk) collection.
- Updated screenshots on the app landing page.
- Changed some callouts on app landing page to highlight newer features like the skin manager and settings syncing.
- Removed claims about RAM usage of Modrinth App on app landing page.
- Switched some projects out on app landing page to freshen it up.`,
	},
	{
		date: `2026-09-11T19:36:35+00:00`,
		product: 'app',
		version: '0.20.4',
		body: `## Fixed
- Fixed server projects not showing in Jump In properly.`,
	},
	{
		date: `2026-09-11T16:02:39+00:00`,
		product: 'app',
		version: '0.20.3',
		body: `## Fixed
- Fixed issues with resource pack syncing causing delays when launching instances or the app.
- Fixed issue with the "Sync your settings" notification appearing even though it's been dismissed already.`,
	},
	{
		date: `2026-09-11T16:02:39+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed "Download files" action not being available for suspended Medal promo servers.`,
	},
	{
		date: `2026-09-10T16:31:31+00:00`,
		product: 'app',
		version: '0.20.2',
		body: `## Changed
- Fixed slow loading issues when opening the app settings modal.
- Fixed slow loading of the app on launch.
- Fixed issue where the "New update" notification would keep showing up even if you've already seen it and dismissed it.
- Updated design of slider elements`,
	},
	{
		date: `2026-09-10T16:31:31+00:00`,
		product: 'web',
		body: `## Changed
- Updated design of slider elements

## Fixed
- Fixed sign up page redirecting you to your profile when adding a new account.`,
	},
	{
		date: `2026-09-09T22:47:33+00:00`,
		product: 'app',
		version: '0.20.1',
		body: `## Added
- Added source mod details beneath recognized keybindings in Game settings, with links to their Modrinth project or highlighted file in the Content tab.
- Added searching by source mod name or filename in Game settings.

## Changed
- Updated mod keybindings in Game settings to display translated names from mod jars when available, using the Modrinth App's selected language.
- Updated the Language option in Game settings to use a searchable dropdown with language names and regions.
- Updated sync indicators with blue badges for resource packs in the Content tab and multiplayer servers in the Worlds tab.
- Updated memory allocation sliders to show the minimum as 0MB and maximum in GB.
- Added moddex.gg to the image proxy bypass to support their badges.

## Fixed
- Fixed resource pack sync setup failing when one pack contained malformed metadata, allowing the remaining packs to sync.
- Fixed saved and synced Field of view values applying incorrectly in Minecraft 1.19 and newer.
- Fixed Mouse sensitivity in Game settings displaying and saving percentages that did not match Minecraft's 0% to 200% range.
- Fixed some mod keybindings appearing as text fields and being excluded from keybinding conflict warnings in Game settings.
- Fixed settings slider number fields failing to update after a value was rounded or limited to the allowed range.
- Fixed large memory allocation values being cut off in global and instance settings.
- Fixed Quick instances overflowing the sidebar and pushing navigation buttons off-screen in smaller windows.
- Fixed clipped bottom borders on compact instance cards in the Library.
- Fixed sync source pickers showing loading or error screens when an instance list was already available.
- Fixed the Screenshots page breadcrumb icon not matching its sidebar icon.`,
	},
	{
		date: `2026-09-09T22:47:33+00:00`,
		product: 'web',
		body: `## Changed
- Added moddex.gg to the image proxy bypass to support their badges.`,
	},
	{
		date: `2026-09-07T18:59:17+00:00`,
		product: 'hosting',
		body: `## Added
- Added a new download files button on the Manage servers page that let's you download your suspended/cancelled server's files.
- Added file zipping functionality to the Files tab of the server panel.

## Fixed
- Fixed issue where the server panel would constantly try to reconnect if the Modrinth Hosting API was unavailable.`,
	},
	{
		date: `2026-09-07T18:59:17+00:00`,
		product: 'app',
		version: '0.20.0',
		body: `## Added
- Added \`options.txt\` syncing and editing in the Modrinth App, keeping game settings consistent across Minecraft versions.
- Added optional resource pack syncing, disabled by default, which shares packs, enabled states, and load order across participating instances.
- Added Sync and Desync actions, status indicators, and cross-instance change warnings for resource packs in the Content tab.
- Added per-instance sync overrides for game settings and resource packs.
- Added an update notice explaining the expanded syncing features and letting existing users choose whether to start syncing and select a source instance.
- Added a Features settings tab for controlling optional parts of the Modrinth App interface.
- Added Features controls for showing the Skin selector in the sidebar, limiting Quick instances, and syncing feature settings across devices.

## Changed
- Moved the Files, Worlds, and Screenshots tab controls from individual instance settings to Features settings, where they apply to every instance.
- Moved "Show all screenshots in sidebar" and "Show Jump in section" from Behavior settings to Features settings.
- Improved modpack installs and updates to preserve unsynced \`options.txt\` values while reapplying synced game settings.
- Improved resource pack syncing to skip incompatible instances and show packs whose changes are waiting to be applied.
- Replaced the native color picker in the screenshots editor with a modrinth-styled one.

## Fixed
- Reduced excessive memory usage during startup and while idle. **If you are still encountering suspiciously high memory usage (around 500+mb) please make a GitHub issue making note of what you were doing in the app for it to get that high.**
- Fixed high memory usage when browsing large libraries, skins, screenshots, and instance icons.
- Fixed memory leaks after leaving the Library page, while preserving search, filters, and scroll position.
- Fixed excessive memory usage during Minecraft installation, modpack installation, and project updates.
- Fixed unnecessary memory usage when loading cached project and version details.
- Fixed memory spikes when saving edited screenshots or sharing instance config files.
- Fixed instance cards animating from incorrect positions when opening the Library page.
- Fixed unintentional card animations when scrolling or resizing the Library page.
- Fixed broken buttons on the "Microsoft sign-in failed" modal.`,
	},
	{
		date: `2026-09-07T18:59:17+00:00`,
		product: 'web',
		body: `## Added
- Tax amount is now shown on the billing page for Modrinth+ and Modrinth Hosting subscriptions

## Changed
- Polished the 2FA code input stage of the sign in flow.

## Fixed
- Fixed broken buttons on the oauth2 authorize page.
- Fixed issue where unfollowing a project could cause the follower count to be set to 4 billion.`,
	},
	{
		date: `2026-09-01T00:51:50+00:00`,
		product: 'app',
		version: '0.19.2',
		body: `## Added
- Added options to hide Files, Worlds, and Screenshots tabs in instance settings.
- Added a sync source picker when enabling command history, multiplayer servers, or creative hotbars sync.

## Changed
- Moved the global Screenshots page toggle from Synced settings into Features settings as "Show all screenshots in sidebar".
- Screenshots tab on instances is now independent of sync settings.
- Redesigned the slider control used for settings such as memory allocation.
- Removed the blur censor tool in the screenshot editor. It did not work properly and was not functional as a censor.
- Command history, multiplayer servers, and creative hotbars are now disabled by default until you choose a sync source.

## Fixed
- Fixed issues with java, window, and hooks overrides in instance settings.
- Fixed remaining lag when scrolling large screenshot libraries.
- Fixed GIF and WebP images not displaying correctly in the screenshot viewer.
- Fixed screenshot cards flashing or failing to fade in while the gallery loads.
- Fixed log spam on event updates.`,
	},
	{
		date: `2026-09-01T00:51:50+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed error page not working.`,
	},
	{
		date: `2026-08-27T18:54:17+00:00`,
		product: 'app',
		version: '0.19.1',
		body: `## Changed
- Updated style of spoilers in descriptions.
- Updated style of code formatting and snippets in descriptions.
- Fourth-level headings in descriptions now have more contrast compared to regular body text.

## Fixed
- Fixed lag on Screenshots page/tab when you have a lot of screenshots`,
	},
	{
		date: `2026-08-27T18:54:17+00:00`,
		product: 'web',
		body: `## Changed
- Updated style of spoilers in descriptions.
- Updated style of code formatting and snippets in descriptions.
- Fourth-level headings in descriptions now have more contrast compared to regular body text.`,
	},
	{
		date: `2026-08-27T17:07:29+00:00`,
		product: 'app',
		version: '0.19.0',
		body: `## Added
- Added option to switch between multiple signed-in Modrinth accounts.
- Added the ability to view the app signed out as well even when accounts are added.
- Added right-click context menu actions for Jump in items.
- Added "Add a friend" to account menu.
- Added a new global screenshots page accessible via the sidebar, which shows all screenshots you've taken from all of your instances.
- Added an option to instances which allows you to opt-out an instance from the global screenshots page, which will enable an instance-local screenshot tab showing screenshots only for that instance.
- Added a new screenshot editor, allowing you to annotate, doodle and blur out areas of your screenshots.
- Added syncing between instances for command history, the in-game server list and creative hotbars. You will need to enable this for any existing instances in the Sync override tab of your instance settings.

## Changed
- Improved the consistency of filter dropdowns on the Versions page.
- Improved the consistency of context menus, now they look the same as overflow menus.
- Changed profile button to say "View profile" in account menu.
- Added "Open backups folder" button from the state initialization error screen.
- Appearance settings now remember your preferred dark theme when using "Sync with system".
- Theme changes now happen instantly, disabling any funky transitions while it happens.
- Splash screen is now responsive to color theme.
- Made resize handle on "Jump in" section always visible.

## Fixed
- Non-instance icons with transparent corners are no longer padded, fixing many icons flashing in after a second.
- Fixed window controls being covered by the splash screen.
- Fixed "Official Modrinth account" badge on official profiles appearing gray instead of green
- Fixed newer snapshots since 26.1 not being grouped properly.
- Fixed settings menu headers being cut off when the window is small.
- Fixed creating a new group when only one group exists does not show the group.
- Fixed inconsistencies with text inputs.`,
	},
	{
		date: `2026-08-27T17:07:29+00:00`,
		product: 'web',
		body: `## Added
- Added option to switch between multiple signed-in Modrinth accounts.
- Added the ability to view the site signed out as well even when accounts are added.

## Changed
- Improved the consistency of filter dropdowns on the Versions and Changelog pages.
- When signing into Modrinth App, you're now given the choice of which account you'd like to sign into.
- When you get a "You don't have access to this page" error, you are given the option to switch to another account.
- Theme changes now happen instantly, disabling any funky transitions while it happens.
- Renamed "Source jar" to "Sources jar" and "Javadoc jar" to "Javadocs jar"
- Changed the icons for publish options to include a plus on them.
- Redesigned the gallery image viewer to match what we have in Modrinth App for screenshots.
- Opening an image in a new tab will now open the raw image.
- Collections by non-creators are no longer indexed.
- Changed Settings page favicons to have a Settings cog icon in the corner.
- Removed cog emoji from project settings page titles.

## Fixed
- Non-instance icons with transparent corners are no longer padded, fixing many icons flashing in after a second.
- Fixed color theme settings not showing what your preferred dark theme is.
- Fixed "Official Modrinth account" badge on official profiles appearing gray instead of green
- Fixed project status badges not visible on your projects in organizations
- Fixed projects in organizations not being sorted by status.
- Fixed newer snapshots since 26.1 not being grouped properly.
- Fixed inconsistencies with text inputs.`,
	},
	{
		date: `2026-08-20T22:10:10+00:00`,
		product: 'app',
		version: '0.18.2',
		body: `## Security
- Fixed .mrpack exports replacing the original file with the primary file of a version previously detected on hash lookup.`,
	},
	{
		date: `2026-08-20T21:46:49+00:00`,
		product: 'app',
		version: '0.18.1',
		body: `## Added
- Added ability to click on the ellipses in pagination controls to go to a specific page.
- Added compact mode for instances in library.
- Added drag handle to resize the amount of items in the "Jump in" section.
- Added icon editing actions for instance context menu.
- Added back sort by loader and game version.
- Added new loader symbols for icon editor.
- Depends on search filter, which filters all projects that depends on the project you've selected.
- Modpack included content filter, which filters projects that includes a set of projects you've selected.
- Enabled friend request controls in Social settings - you can now limit who can send you friend requests on Modrinth.
- Enabled shared instance invite controls in Social settings, letting you limit who can send you shared instance invites.
- Enabled Modrinth Hosting access invite controls in Social settings - you can now limit who can invite you to manage a Modrinth Hosting server.
- Added a new option to sync your behaviour & appearance settings across Modrinth App sessions on multiple devices.
- Added language coverage to the Language settings page.

## Changed
- Expanded quick instance area now that there is more vertical height in the navbar.
- Tab bars now display with smaller text and without icons on mobile.

## Fixed
- Fixed issue where projects not installed display as installed.
- Fixed tab bars displaying weirdly on mobile.
- Fixed tab bar shadows being cut off.
- Fixed tab bars showing the highlight as the wrong size or position sometimes.
- Fixed missing signal icon and players online in "Jump in" cards.
- Stopped applying conditional icon padding for user avatars.
- Fixed memory leak on Discover page`,
	},
	{
		date: `2026-08-20T21:46:49+00:00`,
		product: 'web',
		body: `## Added
- Added ability to click on the ellipses in pagination controls to go to a specific page.
- Depends on search filter, which filters all projects that depends on the project you've selected.
- Modpack included content filter, which filters projects that includes a set of projects you've selected.
- Enabled friend request controls in Social settings - you can now limit who can send you friend requests on Modrinth.
- Enabled shared instance invite controls in Social settings, letting you limit who can send you shared instance invites.
- Enabled Modrinth Hosting access invite controls in Social settings - you can now limit who can invite you to manage a Modrinth Hosting server.
- Added a new option to sync your appearance settings across website sessions on multiple devices.
- Added language coverage to the Language settings page.

## Fixed
- Fixed server projects not displaying properly in orgs and collections.
- Fixed tab bars displaying weirdly on mobile.
- Fixed tab bar shadows being cut off.
- Fixed tab bars showing the highlight as the wrong size or position sometimes.
- Stopped applying conditional icon padding for user avatars.`,
	},
	{
		date: `2026-08-18T03:40:19+00:00`,
		product: 'web',
		body: `## Changed
- Improved loader detection logic for Fabric derivatives when uploading versions.`,
	},
	{
		date: `2026-08-18T01:11:08+00:00`,
		product: 'app',
		version: '0.18.0',
		body: `## Added
- Added new Play page, replacing the old Home and Library pages.
- Added an icon creator so you can create icons for your instances if you don't have your own art for it.
- Added a "Getting started" checklist to help you finish setting up the app.

## Changed
- Improved the create instance menu to make the options clearer and let you search for projects right from the menu.
- Improved the empty states to help guide you to creating an instance.
- Improved the sign-in pop-up for when your Minecraft account is required.
- Skin selector can now be previewed before signing in with your Minecraft account.
- Reintroduced the modpack icon in the content tab's managed content card.
- Renamed "Managed content" -> "Provided content"

## Fixed
- Fixed hooks and environment variables not saving.
- Fixed hover state on the "Reload to update" button
- Fixed header alignment issue in the browse content page
- Fixed instance icon being deleted after a installing a server project's shared content.
- Fixed flickering on the content tab at specific app window widths.
- Fixed issue where some instances when unlinking a modpack or shared instance, the newly unlinked content would not have updates checked
- Fixed broken gallery image viewer on project pages.
- Attempted to fix bug on macOS that prevented LAN play in some cases.`,
	},
	{
		date: `2026-08-18T01:11:08+00:00`,
		product: 'web',
		body: `## Added
- Added placeholder report reasons for AI images and fully AI-generated content.

## Changed
- Improved site embeds on content without icons and projects/users that cannot be found.

## Fixed
- Fixed report page failing to load when user is not logged in.`,
	},
	{
		date: `2026-08-15T02:19:39+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed error page not working`,
	},
	{
		date: `2026-08-14T18:44:06+00:00`,
		product: 'app',
		version: '0.17.10',
		body: `## Changed
- The server panel will no longer be locked while individual content is being installed when using the Browse content button.
- Better stability when content is being installed

## Fixed
- Fixed issue when trying to upgrade a medal server from the manage servers page.`,
	},
	{
		date: `2026-08-14T18:44:06+00:00`,
		product: 'hosting',
		body: `## Changed
- The server panel will no longer be locked while individual content is being installed when using the Browse content button.
- Better stability when content is being installed

## Fixed
- Fixed issue when trying to upgrade a medal server from the manage servers page.`,
	},
	{
		date: `2026-08-14T17:47:21+00:00`,
		product: 'app',
		version: '0.17.9',
		body: `## Fixed
- Reverted server panel change that wasn't meant to go out yet.`,
	},
	{
		date: `2026-08-14T17:47:21+00:00`,
		product: 'hosting',
		body: `## Fixed
- Reverted server panel change that wasn't meant to go out yet.`,
	},
	{
		date: `2026-08-14T17:47:21+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed project pages failing to load when user is not logged in.`,
	},
	{
		date: `2026-08-14T17:04:48+00:00`,
		product: 'hosting',
		body: `## Changed
- The server panel will no longer be locked while individual content is being installed when using the Browse content button.
- Better stability when content is being installed

## Fixed
- Fixed issue when trying to upgrade a medal server from the manage servers page.`,
	},
	{
		date: `2026-08-14T17:04:48+00:00`,
		product: 'app',
		version: '0.17.8',
		body: `## Fixed
- Fixed some issues rendering Ears skins
- Fixed mrpack exports setting the wrong environment inclusion values.
- Fixed issue where if your instance was linked to a modpack version that has been deleted from Modrinth the Managed content card on the content tab would not show up`,
	},
	{
		date: `2026-08-13T17:59:06+00:00`,
		product: 'app',
		version: '0.17.7',
		body: `## Added
- Added a notification to indicate when modpack export is done.

## Changed
- Improved how disclosures are displayed and added support for basic Markdown functionality.

## Fixed
- Fixed modpack export appears to work but fails when imported as an instance.
- Fixed modpack export progress bar.`,
	},
	{
		date: `2026-08-13T17:59:06+00:00`,
		product: 'web',
		body: `## Changed
- Improved how disclosures are displayed and added support for basic Markdown functionality.`,
	},
	{
		date: `2026-08-13T16:01:54+00:00`,
		product: 'app',
		version: '0.17.6',
		body: `## Added
- Added new content disclosures for projects.

## Changed
- "Advanced" search filter group is now called "Advanced exclusions" and now contains content disclosure filters
- Project archiving has been changed from a visibility status to a content disclosure, making it compatible with Unlisted and Private projects.`,
	},
	{
		date: `2026-08-13T16:01:54+00:00`,
		product: 'web',
		body: `## Added
- Added new content disclosures for projects.

## Changed
- "Advanced" search filter group is now called "Advanced exclusions" and now contains content disclosure filters
- Project archiving has been changed from a visibility status to a content disclosure, making it compatible with Unlisted and Private projects.
- Updated parts of "General" settings for projects; moved the Monetization setting into the "Danger zone" with "Delete project"
- Updated design of project settings header. Now has a dynamic back button to take you back to where you came from.

## Fixed
- Fixed changing slugs sometimes not redirecting properly.`,
	},
	{
		date: `2026-08-10T18:17:39+00:00`,
		product: 'web',
		body: `## Added
- Added official Modrinth subreddit and YouTube channel to footer, replacing GitHub which is already included below.`,
	},
	{
		date: `2026-08-10T17:34:55+00:00`,
		product: 'app',
		version: '0.17.5',
		body: `## Changed
- Common config file formats and RPO files are now hidden from the external modpack file warning modal.
- Updated text in unknown file warning.
- When viewing an instance's content in the app, content updates will now be checked immediately, rather than waiting for cache to be invalidated. It may take up to 10 minutes for updates to be shown in the content tab.
- Updated translations. Want to help translate Modrinth App? [Click here](https://translate.modrinth.com)

## Fixed
- Fixed issue with animated GIFs sometimes not working in project page descriptions.
- Fixed issue on Windows and Linux where the window close button was incorrectly coloured.
- Fixed an issue when clicking content in the content tab of an instance it show a "Instance not found" notification
- Fixed issue with the file information (name + file size) on the download button on project version pages not showing up.
- Fixed broken buttons on the "Minecraft account required" modal on Windows.
- Fixed the right sidebar closing when collapsing friend list sections when using the "Hide right sidebar" option.`,
	},
	{
		date: `2026-08-10T17:34:55+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations. Want to help translate the Modrinth website? [Click here](https://translate.modrinth.com)

## Fixed
- Fixed issue with animated GIFs sometimes not working in project page descriptions.`,
	},
	{
		date: `2026-08-10T17:34:55+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations. Want to help translate Modrinth Hosting? [Click here](https://translate.modrinth.com)`,
	},
	{
		date: `2026-08-08T19:10:34+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed action bar becoming very wide on larger displays.
- Version upload failing to detect mrpack loader.`,
	},
	{
		date: `2026-08-07T20:41:51+00:00`,
		product: 'app',
		version: '0.17.4',
		body: `## Changed
- Added loading states for project members and server details, to make it feel smoother.
- Improved popout menu animations.
- Updated NeoForge icon to be closer to the actual logo and look more like a fox.
- Updated design of buttons.

## Fixed
- Fixed "Licensed Unknown" showing up under details on server projects.
- Fixed project types sometimes appearing in random orders on some pages.`,
	},
	{
		date: `2026-08-07T20:41:51+00:00`,
		product: 'web',
		body: `## Changed
- Added loading states for project members and server details, to make it feel smoother.
- Improved popout menu animations.
- Updated project tag settings page to new design.
- Updated NeoForge icon to be closer to the actual logo and look more like a fox.

## Fixed
- Fixed "Licensed Unknown" showing up under details on server projects.
- Fixed tags settings page being broken.
- Fixed project types sometimes appearing in random orders on some pages.
- Fixed when the project download UI has two compatible versions and no additional content, it showed as radio buttons.`,
	},
	{
		date: `2026-07-31T06:10:23+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed randomly getting signed out of Modrinth account due to random non-auth related errors.`,
	},
	{
		date: `2026-07-29T21:32:06+00:00`,
		product: 'app',
		version: '0.17.3',
		body: `## Added
- Added button to create a new instance on the Library page.

## Changed
- Added a toggle to hide modpacks that are already installed.
- Added tooltip to installation settings button in installed modpack card.

## Fixed
- Improved error when shared instances reach a config file limit.
- When pushing updates to shared instances, will now scroll to the top when entering a sub-page.
- Fixed instance installations getting stuck when the instance is deleted.
- Fixed error when failing to fetch a shared instance icon.
- Installing content from Discover content will now install the latest that matches the game version and loader filters, not the absolute latest.`,
	},
	{
		date: `2026-07-29T21:32:06+00:00`,
		product: 'web',
		body: `## Changed
- Incomplete current day revenue hides that day's line segment instead of showing a dip to \$0.
- Updated the modal for creating OAuth applications.

## Fixed
- Fixed dependencies in project download modal could give dependency with wrong Minecraft version.
- Fixed PATS page new generated tokens invalidating in the same session.`,
	},
	{
		date: `2026-07-28T23:36:10+00:00`,
		product: 'web',
		body: `## Changed
- Added message to legacy moderation threads showing that there may be undocumented moderation history.

## Fixed
- Fixed OAuth application icon upload not working.
- Fixed moderation messages not showing.`,
	},
	{
		date: `2026-07-28T23:36:10+00:00`,
		product: 'app',
		version: '0.17.2',
		body: `## Fixed
- Fixed broken shared instances invite management table.`,
	},
	{
		date: `2026-07-28T20:40:11+00:00`,
		product: 'app',
		version: '0.17.1',
		body: `## Added
- Added user pages.
- Added a banner for users of a shared instance which let's them know that they need to review an update to play the instance - alongside the existing checks when you click Play.
- Added a way to see and manage the invite links you have created for a shared instance in the Sharing tab of the Instance Settings modal.
- Added a way to see where a shared instance content is coming from when in the Install to play modal, either the linked modpack or if it was added on top. Content which is a part of the linked modpack will show the modpack information underneath it's name.
- Added user blocking
- You can block users on their profile page.
- You can block users when reporting a shared instance. This prevents the user from sending you invites to shared instances and Modrinth Hosting server panels.
- You can manage who you've blocked in the new Social settings in the app's Settings menu, or on the Modrinth website.
- Added the ability to edit your Modrinth profile in the app's Settings menu.
- Added the ability to adjust the amount of quick instances shown in the sidebar by dragging the divider up and down.
- Added an option to always show "Copy details" on the installation job notifications, rather than just on failed and interrupted instance install jobs.
- Clicking on friends in the friends list will take you to their profile page.

## Changed

- More than three instances now show up in the left sidebar's quick instance selection area for larger window sizes.
- Updated Modrinth App logo to just use the standard Modrinth logo to save space.
- Updated the design of the back/forward buttons.
- Limited shared instances to 50 users.
- Changed the expiry date picker in the shared instance invite edit modal to be a dropdown of common dates, rather than a complicated date picker. You can still use the fine-grained date picker by choosing "Custom"
- Instance icons must now be smaller than 4MB - any existing instances will have their icons compressed to 512x512px size to conform to the new limit. This will break any instances which have .GIF icons.
- Split up the App Settings modal into categories.
- Moved out behavioural settings into it's own subpage, rather than being in Appearance settings.
- Updated "Advanced" toggle filter design to be the same as the other filters, just with only an exclude button as the primary action.
- Re-aligned the traffic light buttons on macOS with the top bar.
- Updated translations. Want to help translate the Modrinth App? [Click here](https://translate.modrinth.com)
- **Modrinth Hosting:** Updated translations. Want to help translate Modrinth Hosting? [Click here](https://translate.modrinth.com)

## Fixed

- **Modrinth Hosting:** Fixed issue where when browsing content for your server panel, when visiting a project page and going back to search, it would reset the page back to one.
- Fixed issue where when browsing content for an instance, when visiting a project page and going back to search, it would reset the page back to one.
- Refactored how breadcrumbs work in the app, this should solve many issues you might have encountered using the back and forward navigation buttons in the app header.
- Fixed error spam when the shared instances API is not accessible, it will cleanly provide feedback that the app cannot connect.`,
	},
	{
		date: `2026-07-28T20:40:11+00:00`,
		product: 'web',
		body: `## Added
- You can now block users on their profile page. This prevents the user from sending you invites to shared instances and Modrinth Hosting server panels.
- Added new social settings page, where you can manage users you have blocked and in the future set who can send you friend requests and invitations to shared instances and Modrinth Hosting server panels.

## Changed
- Cleaned up the layout of and renamed the Public profile settings page to Profile settings.
- Updated "Advanced" toggle filter design to be the same as the other filters, just with only an exclude button as the primary action.
- Updated translations. Want to help translate Modrinth's website? [Click here](https://translate.modrinth.com)

## Fixed
- Fixed profile pictures still being deleted after resetting a pending removal in Profile settings.
- Fixed shared instance reports not showing up in the dashboard's Reports page.
- Fixed shared instance report emails saying "Unknown" rather than the shared instance's name.
- Fixed the settings page for Authorized apps being broken.
- Broken Retro theme colors
- Improved vertical alignment of status indicators in notifications.`,
	},
	{
		date: `2026-07-28T20:40:11+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations. Want to help translate Modrinth Hosting? [Click here](https://translate.modrinth.com)

## Fixed
- Fixed issue where when browsing content for your server panel, when visiting a project page and going back to search, it would reset the page back to one.`,
	},
	{
		date: `2026-07-26T19:06:47+00:00`,
		product: 'web',
		body: `## Changed
- Changed review estimate text from 24–48 hours to within a week, to set more realistic expectations for now.`,
	},
	{
		date: `2026-07-26T01:32:43+00:00`,
		product: 'web',
		body: `## Changed
- Allow crowdin badges to bypass the image proxy.
- Bio and Username fields in profile settings now show the character limit.

## Fixed
- Fixed project moderation page banners and info messages not showing for non-staff users.`,
	},
	{
		date: `2026-07-24T18:04:04+00:00`,
		product: 'app',
		version: '0.16.1',
		body: `## Changed
- Updated translations

## Fixed
- Fixed the "Push update" admonition being invisible until the app was reloaded.`,
	},
	{
		date: `2026-07-24T18:04:04+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations
- Improved messaging on the accept invite webpage modal.`,
	},
	{
		date: `2026-07-24T18:04:04+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-07-24T16:57:14+00:00`,
		product: 'web',
		body: `## Fixed
- Fix bad feedback when crypto withdrawals fail due to the wallet not supporting the transaction.
- Fixed flickering on page headers at a specific window size.`,
	},
	{
		date: `2026-07-24T16:57:14+00:00`,
		product: 'app',
		version: '0.16.0',
		body: `## Added
- Added shared instances. You can now easily share your instances with your friends - [see the blog post here for more information.](https://modrinth.com/news/article/shared-instances)

## Fixed
- Privacy consent popup could not be dismissed after choosing an option.
- Fixed flickering on page headers at a specific window size.
- Fixed broken links in changelogs when switching the version of a content item in the content tab.
- Fixed external files having a "Switch version" button which did nothing in the content tab.

## Security
- Fixed a security issue that was privately reported.`,
	},
	{
		date: `2026-07-24T16:57:14+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed broken warning tooltips on content items in the content tab.`,
	},
	{
		date: `2026-07-24T06:01:31+00:00`,
		product: 'app',
		version: '0.15.20',
		body: `## Fixed
- Fixed loader tags and environment tags not showing up on search result cards.
- Fixed database issues when adding many external files to an instance.
- Fixed issues that sometimes occur when installing multiple modpacks at the same time.
- Fixed case where double clicking really fast when installing on a project would brick an instance as it would become duplicated in the app database.`,
	},
	{
		date: `2026-07-24T06:01:31+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed loader tags and environment tags not showing up on search result cards.`,
	},
	{
		date: `2026-07-22T21:33:46+00:00`,
		product: 'app',
		version: '0.15.19',
		body: `## Added
- Added project licensing info to project sidebar

## Fixed
- Fixed project updated date needing to wait for versions to load.
- Fixed large error notifications going off-screen and being impossible to copy or close.`,
	},
	{
		date: `2026-07-22T21:33:46+00:00`,
		product: 'web',
		body: `## Changed
- Project license info is now prefetched on hover so it loads quicker.

## Fixed
- Fixed project updated date needing to wait for versions to load.
- Fixed large error notifications going off-screen and being impossible to copy or close.`,
	},
	{
		date: `2026-07-22T10:46:03+00:00`,
		product: 'app',
		version: '0.15.18',
		body: `## Fixed
- Fixed the browse content page when coming from an instance.`,
	},
	{
		date: `2026-07-21T23:25:29+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed license source nag showing on Data Pack projects.`,
	},
	{
		date: `2026-07-21T23:25:29+00:00`,
		product: 'app',
		version: '0.15.17',
		body: `## Fixed
- Fixed skin selector serving old cached skin previews with bad UVs.
- Fixed ads showing when sidebar is disabled.`,
	},
	{
		date: `2026-07-21T20:10:55+00:00`,
		product: 'app',
		version: '0.15.16',
		body: `## Fixed
- Fixed skins having a massive UV offset.
- Fixed deeplink issues for slugs containing + characters.`,
	},
	{
		date: `2026-07-21T19:36:51+00:00`,
		product: 'app',
		version: '0.15.15',
		body: `## Changed
- Updated the "Minecraft required" popup to a new style.

## Fixed
- Fixed devtools opening when ads are initialized.`,
	},
	{
		date: `2026-07-21T18:43:00+00:00`,
		product: 'web',
		body: `## Changed
- Replaced default Aditude consent pop-up with a custom one with more accurate phrasing.
- Updated page headers to use a consistent design style.
- Updated translations

## Fixed
- Fixed analytics tooltip not pinned after mobile chart drag
- Fixed extra spacing sometimes on the download modal.`,
	},
	{
		date: `2026-07-21T18:43:00+00:00`,
		product: 'app',
		version: '0.15.14',
		body: `## Added
- Added browse page header onto project pages when going into a project page from search.
- Added support for the [Ears](https://modrinth.com/mod/ears) mod in the Skin selector.

## Changed
- Replaced default Aditude consent pop-up with a custom one with more accurate phrasing.
- Updated page headers to use a consistent design style.
- Updated translations

## Fixed
- Fixed ratelimits not being handled properly.
- Fixed UV spill issues causing some tiny parts of the skin texture to appear as floating lines.
- Fixed issue with some modpacks failing to install due to file mismatches.
- Fixed hardcore worlds generated in 26.1+ not being recognised as hardcore in the Jump back in and Worlds tab.`,
	},
	{
		date: `2026-07-21T18:43:00+00:00`,
		product: 'hosting',
		body: `## Added
- Added browse page header onto project pages when going into a project page from search.

## Changed
- Updated translations`,
	},
	{
		date: `2026-07-14T22:14:08+00:00`,
		product: 'app',
		version: '0.15.11',
		body: `## Added
- Added warning when installing unknown mods.

## Changed
- Enhanced the warning pop-up when installing unknown modpacks to help mitigate ongoing scams.
  - The primary action is now to not install, to force users to actually read the message and not skip through it.
  - It will no longer pop up for mrpacks that contain all Modrinth content.
  - It will now show the external content so that the user is informed of what exactly they are installing.`,
	},
	{
		date: `2026-07-13T19:00:42+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-07-10T17:38:17+00:00`,
		product: 'app',
		version: '0.15.10',
		body: `## Added
- Added new advanced filter category to Discover content.
- Added options to exclude plugins and data packs from mod search
- Added options to exclude mods and plugins from data pack search

## Fixed
- Instance edits not appearing to be immediately saved.
- Fixed search cache being way longer than intended. Search results should now be cached for no more than 10 minutes, making it more possible to find newer or more recently updated content.
- Fixed it being impossible to respond to the ad consent banner.
- Improved installation issues
  - Added better error handling, with a "Copy details" button on the frontend for the failure notifications + shows up after 30 seconds of no recorded progress - so support can investigate failures and pass it on to us
  - Changed "preparing instance" stage -> "Queued to  install" - now handles maximum three install jobs at a time to prevent install jobs from being bricked.
  - Improves download tracking by reporting download progress live rather than after each modpack content file is downloaded`,
	},
	{
		date: `2026-07-10T17:38:17+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed the empty state of the download modal when an unsupported combination of loaders and versions are selected.`,
	},
	{
		date: `2026-07-08T22:58:25+00:00`,
		product: 'web',
		body: `## Changed
- Revised design for the project download modal.`,
	},
	{
		date: `2026-07-08T15:05:35+00:00`,
		product: 'web',
		body: `## Added
- Added new advanced filter category to Discover content.
- Added options to exclude plugins and data packs from mod search
- Added options to exclude mods and data packs from plugin search
- Added options to exclude mods and plugins from data pack search`,
	},
	{
		date: `2026-07-06T22:19:13+00:00`,
		product: 'app',
		version: '0.15.8',
		body: `## Changed
- Updated the version pages to use the new design.

## Fixed
- Fixed project and version links from an instance not being aware of the instance you're coming from.
- Fixed Files tab preloading files which weren't actually editable/viewable which caused a memory leak.`,
	},
	{
		date: `2026-07-06T22:19:13+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed Files tab preloading files which weren't actually editable/viewable which caused a memory leak.`,
	},
	{
		date: `2026-07-05T01:48:48+00:00`,
		product: 'app',
		version: '0.15.7',
		body: `## Fixed
- Fixed environment filters showing in server panel's browse page.`,
	},
	{
		date: `2026-07-05T01:48:48+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed environment filters showing in server panel's browse page.
- Fixed server-specific filter options not being removed from the URL when toggled off.`,
	},
	{
		date: `2026-07-04T23:15:47+00:00`,
		product: 'app',
		version: '0.15.6',
		body: `## Fixed
- Fixed the functionality of the server environment filter in Discover.`,
	},
	{
		date: `2026-07-04T23:15:47+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed the functionality of the server environment filter in Discover.`,
	},
	{
		date: `2026-07-04T23:15:47+00:00`,
		product: 'hosting',
		body: `## Changed
- Replaced the environment filters in the panel with a toggle for server-side only content that appears at the top of the filters.`,
	},
	{
		date: `2026-07-04T22:59:54+00:00`,
		product: 'app',
		version: '0.15.5',
		body: `## Changed
- Added cdn.serilum.com and workflow.serilum.com as domains that can bypass the image proxy.
- Allow modfolio.creeperkatze.dev to bypass image proxy.

## Fixed
- Fixed the update app button width being fixed width, causing issues with non-English translations.`,
	},
	{
		date: `2026-07-04T22:59:54+00:00`,
		product: 'web',
		body: `## Changed
- Added cdn.serilum.com and workflow.serilum.com as domains that can bypass the image proxy.
- Refreshed project download modal UI.
- Allow modfolio.creeperkatze.dev to bypass image proxy.
- Added a guard to prevent \`.mrpacks\` to be uploaded as supplementary files.

## Fixed
- Fixed version page table's platform tag overflow issues.`,
	},
	{
		date: `2026-07-03T15:16:21+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed project license URL being required when not using a custom license.`,
	},
	{
		date: `2026-07-02T00:44:14+00:00`,
		product: 'web',
		body: `## Changed
- Added pride backdrop to the Pride collection, projects featured in the Pride collection, and the pride blog posts.

## Fixed
- Fixed issue where you cannot create a project directly with an organization as the owner.`,
	},
	{
		date: `2026-06-29T23:56:37+00:00`,
		product: 'app',
		version: '0.15.4',
		body: `## Fixed
- Fixes another issue causing the app to freeze up when going into an instance page.`,
	},
	{
		date: `2026-06-29T22:52:04+00:00`,
		product: 'app',
		version: '0.15.3',
		body: `## Fixed
- Fixed hanging on larger legacy instances when visiting the Instance page.`,
	},
	{
		date: `2026-06-29T20:44:35+00:00`,
		product: 'web',
		body: `## Changed
- Updated analytics graph colors to be more accessible.
- Updated project versions table UI and mobile view so columns overflow nicely.
- Updates projects page in dashboard to use new table and action bar.
- Updated translations`,
	},
	{
		date: `2026-06-29T20:44:35+00:00`,
		product: 'app',
		version: '0.15.2',
		body: `## Added
- Added the ["Chaos Cubed"](https://minecraft.wiki/w/Chaos_Cubed_(skin_pack)) official skin pack to the Skin selector page.

## Changed
- Redesigned the modpack export modal to align with the rest of the instance pages.
- Updated project versions table UI and mobile view so columns overflow nicely.
- Updated translations

## Fixed
- Fixed an issue where sometimes the app would desynchronise from the file system when disabling, enabling or removing mods from the Content tab.
- Fixed issue where server pinging in the Worlds tab of the instance page would be stuck in a loading state for too long.
- Fixed the Logs page in Modrinth App overflowing past the window instead of keeping the console contained.
- Fixed the Modrinth Hosting server panel in Modrinth App overflowing past the window instead of keeping the console contained.
- Fixed issue where sometimes disabling linked modpack content would not work. Thanks [@creeperkatze](@creeperkatze)!
- Fixed issue where unlinking a locally imported mrpack from an instance causes the content to never show up in the content list.`,
	},
	{
		date: `2026-06-29T20:44:35+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-06-26T16:33:23+00:00`,
		product: 'app',
		version: '0.15.1',
		body: `## Fixed
- Fixed issue where previous logs would not load in the Logs tab of an instance.
- Fixed issue where "Update all" would sometimes update linked modpack content.
- Fixed issue where disabled additional content would sometimes not appear as disabled in the UI.
- Fixed issue where instances with negative playtime fail to load. (How?)`,
	},
	{
		date: `2026-06-25T21:22:14+00:00`,
		product: 'app',
		version: '0.15.0',
		body: `## Added
- Existing app data is now backed up after the app updates.
- Added an option to open the folder which contains the app database backups in the Resource management tab in the app settings.
- Added an option to skip non-essential warnings across the app.
- Added the ability to create desktop shortcuts for your instances.

## Changed
- Instance installs in the Modrinth App now show detailed progress for preparing Java, downloading modpack files, downloading content, extracting overrides, and downloading Minecraft.
- Java, modpack, content, overrides and Minecraft downloads/extracting now show downloaded/extracted and total size.
- The Content tab’s "Update all" action now shows live progress while resolving versions, downloading projects, and finishing updates.
- Changed the visual style of the Delete server/Delete world modal on the Worlds tab of instances to match the Content tab's modals.

## Fixed
- Fixed broken Delete server modal on the Worlds tab of instances.
- Fixed the navigation bars across the app not animating when clicking between pages.
- Fixed fade in animation incorrectly playing on the Mods page even when the instance content is already loaded into the UI.
- Failed or interrupted instance installs now roll back partial changes instead of leaving incomplete new instances or modified/broken existing instances behind.
- Failed or interrupted instance installs now explain why the failure or interruption occurred, and provide a retry action.
- The Home page, Library page, and the quick instance switcher in the left sidebar now correctly refresh when an instance begins or finishes installing.
- Fixed issue where going from an instance page to the browse page via the left sidebar would cause the app to completely freeze up.
- Fixed issue where using the "Add to instance" button on search results in the browse page would take a long time to process if you have a lot of instances.
- Fixed many performance issues with loading/editing of instances.`,
	},
	{
		date: `2026-06-25T21:22:14+00:00`,
		product: 'web',
		body: `## Added
- Create account page where user can input username for new account.
- Log in with passkeys support, thanks [@DeDiamondPro](https://github.com/DeDiamondPro)!

## Changed
- Refreshed sign in and sign up page styles.
- Refreshed forget password and verify email pages.
- Updated account settings modals to match website styles for consistency.`,
	},
	{
		date: `2026-06-24T00:30:00-07:00`,
		product: 'web',
		body: `## Fixed
- Fixed a number of consistency issues across collection, project, and user pages.
- Fixed a number of bugs with the new modpack permissions system.
- Fxied some issues with the new version page.`,
	},
	{
		date: `2026-06-23T19:31:16+00:00`,
		product: 'web',
		body: `## Added
- Added new modpack permissions system. Read our blog post about it [here](/news/article/modpack-permissions/).`,
	},
	{
		date: `2026-06-22T18:12:52+00:00`,
		product: 'web',
		body: `## Added
- Added dependents project breakdown and filter to download analytics, handling for case when there are multiple projects selected.
- Added project icons to table for project columns in analytics.
- Added members breakdown/filter to revenue analytics.

## Changed
- Overhauled the version page.
- Removed project version's project column when there were multiple projects selected with project version breakdown as it's redundant when project breakdown can be added.

## Fixed
- Fixed all project selection geting unselected when reload page in analytics.`,
	},
	{
		date: `2026-06-19T20:29:45+00:00`,
		product: 'app',
		version: '0.14.8',
		body: `## Changed
- Improved performance of the instance settings modal.
- Updated translations

## Fixed
- Fixed issue in the Content tab where pressing the "Content" button on the linked modpack card would show zero mods in the Modpack content modal for a few seconds.
- Fixed issue with modal close animations.
- Fixed not being able to click scroll bar on "game version" menu when creating new instance.`,
	},
	{
		date: `2026-06-19T20:29:45+00:00`,
		product: 'hosting',
		body: `## Changed
- Improved performance of the server settings modal.
- Updated translations

## Fixed
- Fixed issue where users were not able to upgrade their Medal servers after the trial expired.`,
	},
	{
		date: `2026-06-19T20:29:45+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-06-16T18:58:45+00:00`,
		product: 'app',
		version: '0.14.7',
		body: `## Added
- Warning modal before deleting content that other content in the instance depends on.

## Changed
- Improved folder filtering when exporting a modpack from an instance.
- Improved error messages when parts of the Modrinth API are unavailable.

## Fixed
- Fixed the Content tab showing updates for installed content when the recommended version used the same file as installed.
- Fixed automatically installed dependencies not appearing as installed when installing content from the Discover page.
- Fixed the search filter for older game versions.
- Fixed bulk action content modals sometimes saying no projects were selected.
- Fixed the Content tab multi-select bar shifting when modals were opened.`,
	},
	{
		date: `2026-06-16T18:58:45+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed Babric project versions being detected as Fabric versions.
- Fixed the search filter for older game versions.`,
	},
	{
		date: `2026-06-11T19:05:19+00:00`,
		product: 'app',
		version: '0.14.6',
		body: `## Added
- Added the ability to reorder saved skins in the skin selector by dragging and dropping them.
- Added recovery steps for more Microsoft sign-in and Xbox authentication errors.

## Changed
- Adding a skin to the skin selector will no longer automatically apply it to your Minecraft account.

## Fixed
- Fixed issue where the theme would not change automatically if set to "System theme" and the system theme changes.
- Fixed rate limit issue when adding a skin in the skin selector.
- Fixed issue with the Skin selector appearing in a broken state when the Minecraft api is unavailable. Now it appears in a read only state, showing the last selected skin or the default skin if it is unable to determine the last selected skin.
- Fixed issue where skins which had translucency in the outer layer did not correctly render.
- Fixed issue in Skin selector where the Edit button was not available on skins included within Modrinth App - meaning you could not change the cape of the skin without first applying it.
- Fixed loading state incorrectly showing briefly in the Skins selector when a saved skin is deleted.`,
	},
	{
		date: `2026-06-11T19:05:19+00:00`,
		product: 'web',
		body: `## Fixed
- Datepicker dropdown can overflow and get cut off by page since it shows below instead of above the input.`,
	},
	{
		date: `2026-06-08T22:54:32+00:00`,
		product: 'web',
		body: `## Changed
- Less common plugin loaders are now behind a "Show more" toggle.
- Disable playtime metric if its purely a plugin project
- Updated translations

## Fixed
- Fixed publishing checklist displaying that you have no versions sometimes when you do.
- Add "Your projects" project dropdown preset option
- Fix revenue and playtime rounding for values less than 1 in the metric card for total revenue and in tooltip total
- Incorrectly showing empty state for versions page when refreshing on the page.
- Malformed versions causing versions table page to crash`,
	},
	{
		date: `2026-06-08T22:54:32+00:00`,
		product: 'app',
		version: '0.14.5',
		body: `## Added
- Added a new setting to the General tab of instance settings which allows you to control what content versions are considered an update. By default this will be set to release channel only.
- Fixed drag and drop file upload not working in instances Files tab.
- Fixed layering issue with the expanded console view in the Logs tab of instances and Modrinth Hosting panels.

## Changed
- Moved "Reload to update" button from the bottom left to the top right action bar.
- Changed update notifications to show only after 24 hours of ignoring the "Reload to update" button.
- Updated translations

## Fixed
- Fixed updater restarting the app even if you didn't ask it to.
- Fixed user pages incorrectly opening in the app when clicking user objects in the Modrinth Hosting`,
	},
	{
		date: `2026-06-08T22:54:32+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations

## Fixed
- Fixed drag and drop file upload not working in the Files tab.
- Fixed the wrong loader icon showing up in the server panel header.
- Fixed password managers incorrectly suggesting usernames for the invite modal on the access tab.
- Backups now correctly show the user who created them.`,
	},
	{
		date: `2026-06-04T15:59:11+00:00`,
		product: 'hosting',
		body: `## Added
- You can now share access to the server panel through the Access tab. For more information [see the blogpost here](https://modrinth.com/news/article/server-access/).`,
	},
	{
		date: `2026-06-03T18:38:16+00:00`,
		product: 'web',
		body: `## Added
- Added monetization breakdown dismissable explainer banner.

## Fixed
- Fixed previous-period's data being included in analytics tables instead of just current period.
- Fixed revenue metric displaying stale data when switching between metrics.
- Fixed incorrect Y-axis formatting for values with trailing decimal zeros.
- Fixed table series selections being reset when switching in and out of the tab.
- Fixed "All Time" analytics range to start from the project's publish date instead of analytics injest start date.
- Fixed unknown download source data points not appearing in download source breakdown.
- Fixed date picker number inputs displaying browser increment/decrement arrows.
- Fixed metric cards showing incorrect percentage changes when switching comparison periods.
- Fixed playtime values being rounded incorrectly, causing small values to display as 0.`,
	},
	{
		date: `2026-06-03T14:00:39+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed organization settings not loading.`,
	},
	{
		date: `2026-06-02T16:37:52+00:00`,
		product: 'app',
		version: '0.14.3',
		body: `## Added
- Added toggle to hide play time from instance header.

## Changed
- Updated translations

## Fixed
- Fixed importing large .mrpack files in Modrinth App causing OS freezing or crashing.
- Fixed the content update modal in the Content tab of instances hiding available updates in some cases.
- Fixed copying full paths from the Files tab using mixed path separators on Windows.`,
	},
	{
		date: `2026-06-02T16:37:52+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-06-02T16:37:52+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations`,
	},
	{
		date: `2026-05-31T16:45:15-07:00`,
		product: 'app',
		version: '0.14.2',
		body: `## Added
- New Australia region for Modrinth Hosting

## Fixed
- Germany Modrinth hosting region not providing latency data.`,
	},
	{
		date: `2026-05-31T16:45:15-07:00`,
		product: 'web',
		body: `## Added
- New Australia region for Modrinth Hosting

## Fixed
- Germany Modrinth hosting region not providing latency data.`,
	},
	{
		date: `2026-05-31T16:45:15+00:00`,
		product: 'app',
		version: '0.14.1',
		body: `## Added
- Pride Fundraiser 2026 banner in the Modrinth App sidebar with donation progress, supporter count, days remaining, and a donation link.
- Modrinth Pride Fundraiser supporters can now access exclusive Mr. Pack Pride skins in the Modrinth App Skin selector.
- Mr. Pack is now available as a default skin in the Modrinth App Skin selector.

## Changed
- Updated tooltips from pure black backgrounds to a style consistent with other popovers.
- Floating tooltips and pop-ups now have stronger shadows.
- Updated cards across Modrinth with consistent subtle borders.`,
	},
	{
		date: `2026-05-31T16:45:15+00:00`,
		product: 'web',
		body: `## Added
- Download count badges for 1 million, 10 million, 25 million, 50 million, 100 million, 250 million, and 500 million downloads.
- Early adopter badges for users who helped test new project types before they launched.
- Pride Fundraiser Supporter badge.

## Changed
- Redesigned user badges.
- Content Moderators now also have the Modrinth Team badge.
- Users with the Alpha Tester badge now also have the Beta Tester badge.
- Updated cards across Modrinth with consistent subtle borders.
- Updated tooltips from pure black backgrounds to a style consistent with other popovers.
- Floating tooltips and pop-ups now have stronger shadows.

## Fixed
- Fixed card padding shifting after pages finished loading.`,
	},
	{
		date: `2026-05-29T23:08:28+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed revenue not showing in 'All time' queries`,
	},
	{
		date: `2026-05-29T22:06:30+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed lack of error notification when analytics errors.
- Fixed failing to fetch analytics for an obscene amount of projects.`,
	},
	{
		date: `2026-05-29T20:01:16+00:00`,
		product: 'web',
		body: `## Changed
- Completely overhauled project analytics. See our [blog post](https://modrinth.com/news/article/analytics-overhaul/) to learn about it!

## Fixed
- Fixed i18n bug in the resubmit project modal.`,
	},
	{
		date: `2026-05-29T01:44:44+00:00`,
		product: 'web',
		body: `## Fixed
- Account sign in buttons were showing in mobile navbar on iOs when hidden`,
	},
	{
		date: `2026-05-27T22:30:20+00:00`,
		product: 'app',
		version: '0.14.0',
		body: `## Added
- Skin selections can now be previewed in the Skin selector before applying or resetting them.
- The Tiny Takeover default skin pack in the Skin selector.
- The skin preview in the Skin selections page now feels pain.

## Changed
- Renamed the Skins page to Skin selector and removed its beta label.
- Redesigned the Skin selector with a sticky preview, larger skin cards, and collapsible skin pack sections.
- Moved PNG skin uploads from a separate modal to the Add skin card in Saved skins.
- Changed cape selection so each saved skin controls its own cape instead of using a separate default cape.
- Moved cape selection into the Edit skin modal, with a \`None\` option for saving skins without capes.
- Updated skin previews for more consistent framing across the Skin selector, skin editor, and skin cards.
- Skin and cape changes made outside Modrinth App are now reflected when the Skin selector refreshes or on app launch safely.
- Images from \`user-images.githubusercontent.com\` are no longer proxied.

## Fixed
- Fixed duplicate saved skin cards appearing when the same texture was saved with different arm or cape settings.
- Fixed skins equipped outside Modrinth App disappearing from the Skin selector after switching to another skin.
- Fixed skin selection hanging when a skin texture download stopped responding.
- Fixed the hide nametag setting not updating the Skin selector preview until the page refreshed.`,
	},
	{
		date: `2026-05-27T22:30:20+00:00`,
		product: 'web',
		body: `## Changed
- Images from \`user-images.githubusercontent.com\` are no longer proxied.`,
	},
	{
		date: `2026-05-24T17:46:23+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations.

## Fixed
- Fixed occasional error when loading version pages.`,
	},
	{
		date: `2026-05-24T17:46:23+00:00`,
		product: 'app',
		version: '0.13.24',
		body: `## Changed
- Updated translations.`,
	},
	{
		date: `2026-05-24T16:26:23+00:00`,
		product: 'app',
		version: '0.13.23',
		body: `## Fixed
- Fixed the discover page not working when the spanish language is selected.`,
	},
	{
		date: `2026-05-24T16:26:23+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed the discover page not working when the spanish language is selected.`,
	},
	{
		date: `2026-05-24T05:00:37+00:00`,
		product: 'app',
		version: '0.13.22',
		body: `## Added
- Added log spam detection and line compacting logic to prevent Modrinth App from crashing when viewing large log files.

## Changed
- Increased the default memory for instances from 2GB to 4GB (depending on your system memory).
- Improved "Java installation" settings page design. Thanks [@creeperkatze](https://github.com/creeperkatze)`,
	},
	{
		date: `2026-05-24T05:00:37+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed an issue where the page fails to load sometimes, requiring you to delete your cookies.`,
	},
	{
		date: `2026-05-21T22:13:35+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed project embeds not loading in correctly.`,
	},
	{
		date: `2026-05-21T22:13:35+00:00`,
		product: 'app',
		version: '0.13.21',
		body: `## Fixed
- Fixed issue with content items visually duplicating over other content items in the Content tab table.`,
	},
	{
		date: `2026-05-21T22:13:35+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed issue with content items visually duplicating over other content items in the Content tab table.
- Fixed issue when cancelling a multi-file upload to the Files tab or Content tab, any files fully uploaded before cancelling are not removed on cancel.`,
	},
	{
		date: `2026-05-20T19:48:04+00:00`,
		product: 'web',
		body: `## Changed
- Improved date selection across the website.

## Fixed
- Fixed server project types sometimes appearing as modpacks in page titles and embeds.`,
	},
	{
		date: `2026-05-20T19:48:04+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed the support portal bubble appearing in the wrong position in the bottom-right corner of the server panel.
- Fixed modpack updates in the Content tab not appearing when a newer Modrinth version was available.`,
	},
	{
		date: `2026-05-20T19:48:04+00:00`,
		product: 'app',
		version: '0.13.20',
		body: `## Changed
- Updated linked modpack version switching to show every available version and ask for confirmation before risky changes:
	- Versions for a different game version.
	- Downgrades.

## Fixed
- Fixed instance pages sometimes opening with an empty Content tab.
- Fixed Content tab performance problems.
- Fixed linked modpack content appearing as user-added after switching a bundled project to another version.
- Fixed linked modpack content staying stale after updating, removing, enabling, disabling, or switching bundled content.
- Fixed content installation problems from the Browse content page.`,
	},
	{
		date: `2026-05-20T16:01:04.111Z`,
		product: 'web',
		body: `## Fixed
- Fixed "Permissions" page showing in Modpack settings.`,
	},
	{
		date: `2026-05-19T19:51:55+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed 404 error when changing project URL.`,
	},
	{
		date: `2026-05-19T18:50:27+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations.

## Fixed
- Fixed pages randomly erroring with 404 when coming from another page such as a user, org, or collection.
- Fixed bug with table headers being misaligned if using the website in a non-english language.
- Fixed a problem with Brazil PIX withdrawals being unable to click the withdraw button.`,
	},
	{
		date: `2026-05-19T18:50:27+00:00`,
		product: 'app',
		version: '0.13.19',
		body: `## Changed
- Updated translations.

## Fixed
- Fixed bug with table headers being misaligned if using the app in a non-english language.`,
	},
	{
		date: `2026-05-19T18:50:27+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations.`,
	},
	{
		date: `2026-05-17T20:46:06+00:00`,
		product: 'app',
		version: '0.13.18',
		body: `## Fixed
- Fixed how the app handles ad webview visibility`,
	},
	{
		date: `2026-05-13T05:24:14+00:00`,
		product: 'web',
		body: `## Changed
- Overhauled the 'Moderation' tab on project pages to make the moderation status of your project clearer.
- Updated the report page to a more modern style.
- Adjusted the colors of certain status banner buttons to make them more readable.
- Updated the DMCA registered agent listed on the coypright policy page.

## Fixed
- Fixed status banners at the top of the page having really long buttons.
- Fixed status banners at the top of the page having an unusual amount of padding on the bottom when they didn't have an action.`,
	},
	{
		date: `2026-05-12T20:06:07+00:00`,
		product: 'app',
		version: '0.13.17',
		body: `## Fixed
- Fixed the app automatically re-opening after installing a pending update when the user closes the app.
- Fixed "Open in browser" not working.
- Fixed the lack of margin above the pagination links at the bottom of Discover pages.
- Fixed longstanding issue "Unable to read category tags from any source" that occurs sometimes when the app has cached invalid tags.
- Fixed Windows app control buttons not being clickable at the exact top right corner.
- Fixed Modrinth project links opening inside a broken in-app web browser rather than going to the project's page in the app.
- Fixed not being able to hover over project card tooltip items.`,
	},
	{
		date: `2026-05-12T20:06:07+00:00`,
		product: 'web',
		body: `## Changed
- Changed how dependencies are added and edited on versions to make it clearer when a dependency is added or not when saving.`,
	},
	{
		date: `2026-05-11T20:16:06+00:00`,
		product: 'app',
		version: '0.13.15',
		body: `## Changed
- Updated translations.

## Fixed
- Fixed app launch speed being dramatically slowed by having lots of instances.`,
	},
	{
		date: `2026-05-11T20:16:06+00:00`,
		product: 'web',
		body: `## Changed
- Updated translations.

## Fixed
- Fixed NeoForge version inferring on Minecraft versions 26.1 and newer.
- Improved how NeoForge Minecraft versions are inferred to support more cases.`,
	},
	{
		date: `2026-05-11T20:16:06+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated translations.`,
	},
	{
		date: `2026-05-09T21:42:48+00:00`,
		product: 'app',
		version: '0.13.14',
		body: `## Fixed
- Fixed hidden files showing up in the Content tab on instances.
- Fixed 'Advanced rendering' option not being applied to most of the interface.`,
	},
	{
		date: `2026-05-09T21:42:48+00:00`,
		product: 'hosting',
		body: `## Changed
- Improved stability of content install flow.

## Fixed
- Fixed content install flow breaking if you refresh the page mid-install.`,
	},
	{
		date: `2026-05-09T19:06:18+00:00`,
		product: 'app',
		version: '0.13.13',
		body: `## Changed
- Improved the Browse page header so the back button no longer shifts the layout.

## Fixed
- Fixed instance redirects opening a broken page state.`,
	},
	{
		date: `2026-05-09T19:06:18+00:00`,
		product: 'web',
		body: `## Changed
- Improved performance on search pages.`,
	},
	{
		date: `2026-05-09T19:06:18+00:00`,
		product: 'hosting',
		body: `## Changed
- Updated Modrinth Hosting content browsing so multiple projects can be selected before installation.
- After installing selected content, the Modrinth Hosting content page now reopens immediately and shows pending projects as installing.
- Project icons now appear in the action bar when selecting multiple projects in the Content tab.

## Fixed
- Fixed selected content and dependencies not staying marked as installing.
- Fixed page shifts while dependencies resolve during installation.`,
	},
	{
		date: `2026-05-08T09:58:39+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed some buttons appearing as disabled even when they weren't, such as the project icon settings.`,
	},
	{
		date: `2026-05-08T02:24:09+00:00`,
		product: 'app',
		version: '0.13.12',
		body: `## Changed
- Updated the modpack exporting experience, fixing issues with it and excluding /mods/.connector from the exports.

## Fixed
- Fixed page width changing based on if there is scrollable content or not, causing things to move when you switch tabs between scrollable and non-scrollable content.`,
	},
	{
		date: `2026-05-08T02:24:09+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed failed \`mrpack\` uploads when uploading via the Modrinth App.
- Fixed support bubble being broken when the console is in full screen/expand mode.`,
	},
	{
		date: `2026-05-08T02:24:09+00:00`,
		product: 'web',
		body: `## Changed
- Project pages now have canonical permalink URLs to hopefully optimize SEO a bit.

## Fixed
- Fixed error around editing org member permissions.`,
	},
	{
		date: `2026-05-06T22:11:04+00:00`,
		product: 'app',
		version: '0.13.11',
		body: `## Fixed
- Fixed modpack export including duplicated files as overrides.`,
	},
	{
		date: `2026-05-05T01:34:18+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed unauthorized error when loading a user's own project or organization settings.`,
	},
	{
		date: `2026-05-04T19:57:12+00:00`,
		product: 'web',
		body: `## Changed
- Users who are not members of a project or organization can no longer view settings pages.

## Fixed
- Fixed some project pages failing to load due to invalid iframe links in their descriptions.`,
	},
	{
		date: `2026-05-04T19:57:12+00:00`,
		product: 'app',
		version: '0.13.10',
		body: `## Fixed
- Fixed some project pages failing to load due to invalid iframe links in their descriptions.`,
	},
	{
		date: `2026-05-03T18:07:44+00:00`,
		product: 'web',
		body: `## Changed
- Added git.gay as a recognized sources link domain.

## Fixed
- Fixed useTheme not defined error on project pages.
- Fixed latest snapshot sometimes appearing a second time outside of a version range.`,
	},
	{
		date: `2026-05-03T18:07:44+00:00`,
		product: 'app',
		version: '0.13.9',
		body: `## Fixed
- Fixed update notification closing when pressing the Changelog button.
- Fixed latest snapshot sometimes appearing a second time outside of a version range.`,
	},
	{
		date: `2026-05-02T22:09:01+00:00`,
		product: 'app',
		version: '0.13.8',
		body: `## Fixed
- Fixed exclude open source filter not working.
- Fixed Central Europe server region not displaying ping in the Modrinth Hosting region selector.`,
	},
	{
		date: `2026-05-02T22:09:01+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed exclude open source filter not working.
- Fixed 404 error when returning to collections dashboard from a collection page.
- Fixed error loading revenue transfer history page.
- Fixed Central Europe server region not displaying ping in the Modrinth Hosting region selector.`,
	},
	{
		date: `2026-04-29T17:19:44+00:00`,
		product: 'app',
		version: '0.13.7',
		body: `## Added
- Added a warning when installing unknown modpack files to help prevent users from getting tricked into installing malware.

## Changed
- Updated the content downloading and installation notifications to be consistent with other types of notifications.
- Updated the design of the running instances widget in the action bar to be more consistent with our current designs.
- Increased the click target area of the window control buttons on Windows and Linux.
- Changed the name of the button for creating an instance with a modpack to make it clearer what it's for.

## Fixed
- Fixed Java auto-installation not working on macOS.
- Fix a skin naming error.`,
	},
	{
		date: `2026-04-29T17:19:44+00:00`,
		product: 'hosting',
		body: `## Changed
- Changed the name of the button for installing a modpack to make it clearer what it's for.`,
	},
	{
		date: `2026-04-29T03:54:14+00:00`,
		product: 'hosting',
		body: `## Fixed
- Server settings save action bar not accessible due to being behind modal.`,
	},
	{
		date: `2026-04-27T19:59:24+00:00`,
		product: 'app',
		version: '0.13.6',
		body: `*Note: Modrinth App v0.13.5's release has been skipped - it's changes have been bundled into 0.13.6.*
## Changed
- Renamed the Browse page filter from "Hide installed content/added servers" to "Hide already installed content/added servers".
- Content installed and servers added from an instance now stay visible on the Browse page until the search query or filters change.

## Fixed
- Fixed the instance creation modal incorrectly showing mod loaders as compatible with unsupported game versions.
- Fixed the game version and loader version dropdowns appearing empty for a few seconds in the instance creation modal.`,
	},
	{
		date: `2026-04-27T19:59:24+00:00`,
		product: 'hosting',
		body: `## Added
- Multi-select on the Backups tab for bulk deleting backups.
- Manual and automatic backup filters on the Backups tab.

## Changed
- Server panel banners now stack more cleanly when multiple banners are shown.
- The Backups tab now matches the rest of the server panel design.
- Server panel banners now use clearer text.
- Renamed the Discover page filter from "Hide installed content" to "Hide already installed content".
- Content installed from the Discover page now stays visible until the search query or filters change.
- The server console on the Overview tab now shows a loading animation until historical logs finish loading.

## Fixed
- Fixed backup creation and restoration failing in some cases.`,
	},
	{
		date: `2026-04-27T17:30:17+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed project data not reloading after migrating environment information from \`/project/[id]/environment\` or the migration warning modal.
- Fixed the tax compliance step not appearing for some users in the withdrawal flow.

## Security
- Fixed email template variables rendering URLs.`,
	},
	{
		date: `2026-04-27T17:30:17+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed the server setup and reset modals incorrectly showing mod loaders as compatible with unsupported game versions.
- Fixed the game version and loader version dropdowns appearing empty for a few seconds in the server setup and reset modals.`,
	},
	{
		date: `2026-04-20T20:48:51+00:00`,
		product: 'app',
		version: '0.13.4',
		body: `## Fixed
- Browse page not using relevanced as default search type.
- Fixed problem with the sticky header on scroll in the Files tab of instance pages.`,
	},
	{
		date: `2026-04-20T20:48:51+00:00`,
		product: 'web',
		body: `## Fixed
- Browse page not using relevanced as default search type.`,
	},
	{
		date: `2026-04-19T00:07:46+00:00`,
		product: 'app',
		version: '0.13.3',
		body: `## Fixed
- Fixed overlap of window controls with the instance status card in the top bar of the app.`,
	},
	{
		date: `2026-04-19T00:07:46+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed "You have unsaved changes" popup appearing behind the settings modal fade.
- Fixed broken loader version dropdown in the platform settings.
- Fixed "window not found" error that sometimes happens when loading the server panel.`,
	},
	{
		date: `2026-04-18T19:00:59+00:00`,
		product: 'app',
		version: '0.13.2',
		body: `## Added
- Instances on the Library page are now grouped into collapsible accordions if they have an associated group. Thanks to [@kirushkinx](https://github.com/kirushkinx)!

## Changed
- Redesigned the "Find and Replace" tool in the instance Files tab editor to match the rest of the platform. Thanks to [@Creeperkatze](https://github.com/Creeperkatze)!

## Fixed
- Worlds and servers in the instance Worlds tab now load almost instantly instead of taking one to two seconds.
- Fixed the Modrinth+ upgrade button and ad banner not staying pinned to the bottom right.
- Fixed servers in the "Jump back in" section of the home page loading slowly. Thanks to [@Creeperkatze](https://github.com/Creeperkatze)!
- Fixed several issues with the splash screen.
- Fixed the cancel button when changing the install directory.
- Fixed symlinks breaking directory moves.`,
	},
	{
		date: `2026-04-18T19:00:59+00:00`,
		product: 'hosting',
		body: `## Added
- Alpha and beta indicators next to Paper build numbers in the server onboarding and reset modals and on the platform settings page.

## Changed
- Moved the "Kill server" action into a joined dropdown button with the "Stop" action.
- Swapped the positions of the "Restart" and "Stop" actions in the server panel.
- Redesigned the "Find and Replace" tool in the Files tab editor to match the rest of the platform. Thanks to [@Creeperkatze](https://github.com/Creeperkatze)!

## Fixed
- Fixed slow tab switching in the server panel.
- Fixed slow loading of the "Manage servers" page in the Modrinth App and slow interactions with it on the website.`,
	},
	{
		date: `2026-04-18T19:00:59+00:00`,
		product: 'web',
		body: `## Added
- Tabs in the version edit modal for switching between version pages.

## Fixed
- Fixed incorrect margins on project cards.
- Fixed slow loading of the 404 page. Thanks to [@IsQuyet](https://github.com/IsQuyet)!`,
	},
	{
		date: `2026-04-15T19:39:48+00:00`,
		product: 'hosting',
		body: `## Added
- Server stats inside server settings modal, in info card.
- Feature flag to always display RAM as bytes.

## Changed
- Console search highlighting is clearer and more accurate.
- When memory is shown as bytes, the max RAM is now displayed alongside it.
- Consolidated spacing between server and instance pages in the Modrinth App.
- Moved the "Kill server" action into a dropdown under the "Restart" button.

## Fixed
- The support bubble is now available on hosting pages in the Modrinth App.
- Paper and Purpur build versions can be selected when resetting a server in the Modrinth App.
- Server CPU and memory graphs no longer freeze on the last value after a hard crash or out-of-memory kill.`,
	},
	{
		date: `2026-04-15T19:39:48+00:00`,
		product: 'web',
		body: `## Added
- Publishing checklist added back to project page.

## Fixed
- Fixed version-specific links returning 404.
- Fixed overflow in the project page header on mobile.
- Fixed markdown tables causing the project page to overflow.
- Fixed menu anchoring in the Discover content menu.`,
	},
	{
		date: `2026-04-15T19:39:48+00:00`,
		product: 'app',
		version: '0.13.1',
		body: `## Fixed
- Fixed the sidebar gutter margin on macOS when the scrollbar is set to auto-hide.`,
	},
	{
		date: `2026-04-12T22:12:15+00:00`,
		product: 'app',
		version: '0.13.0',
		body: `## Changed
- The Logs page has been redesigned, and brought into the same style as the new overview page from Modrinth Hosting.
- Refactored the Logs page to share its console, filtering, and share-to-mclo.gs functionality with the Modrinth Hosting server panel.
- Aligned the instance header with the Modrinth Hosting server panel header for a consistent look across the app and web.
- Historical log files are now fetched in the background (and stored much more efficiently) when opening the Logs page, so switching between them is instant.
- Moved live log capture from the frontend to the Rust backend, significantly reducing overhead when an instance produces large volumes of output.`,
	},
	{
		date: `2026-04-12T22:12:15+00:00`,
		product: 'hosting',
		body: `## Added
- Confirmation modal for resubscribing to a server.
- Proper provisioning state for resubscription with live update once server is ready.
- New empty state for manage servers page.
- Brought server panel into app.
- New server hosting console, with better filtering, searching, and sharing functionality.
- New instance logs page with updated console.
- New server settings modal, consistent across website and app, and reorganizes settings where it made sense.
- Overhauled server properties settings, splitting advanced and basic settings.

## Changed
- Refreshed the server cards UI for consistency.
- Contact support button.
- Download cancelled server files button.
- Countdown timer for number of days cancelled server's files are kept.
- Updated existing server card states with better help text.
- Applied consistent styling for purchase and upgrade server modals.
- Applied consistent styling for app and instance settings modals.
- Design refresh for server purchase modal plan selection, with handling for logged out users.

## Fixed
- Storybook global css not being used.
- Server icon sync and reactivity.`,
	},
	{
		date: `2026-04-12T22:12:15+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed certain currencies showing pricing with the incorrect number of digits.
- Fix organization's member settings not persisting after saving and refresh.`,
	},
	{
		date: `2026-04-04T15:48:39+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed a missing gap between the project filter tabs and the project list.
- Fixed collections not being sorted by date updated on the user page.

## Security
- Fixed a security issue.`,
	},
	{
		date: `2026-04-03T16:45:00-07:00`,
		product: 'app',
		version: '0.12.6',
		body: `## Fixed
- Fixed dependencies of dependencies not being automatically installed.
- Improved error modal if the app errors on initialization.`,
	},
	{
		date: `2026-03-26T18:45:00-07:00`,
		product: 'hosting',
		body: `## Added
- Mods that are client-side dependencies now show a more specific warning: "This is a client-side mod that was installed as a dependency and may cause issues when starting your server"
- Mods that depend on a client-side mod now warn: "This mod depends on a client-side mod and may cause issues when starting your server"
- Server address in the panel header can now be clicked to copy it to your clipboard.
- Added Minecraft-aware syntax highlighting for \`.log\` files in the file editor, with color-coded timestamps, log levels, and stack traces.

## Changed
- When updating your game version in the platform settings, incompatible mods are now disabled instead of removed.
- Better UI for installed custom modpack files.
- Redesigned the server panel header — loader, game version, server address, uptime, and linked project are now shown as clean inline stats with the project icon and a link to the project page, matching instances in the Modrinth App.
- Rebuilt the Files tab with right-click context menus, keyboard shortcuts, drag-and-drop, improved modals for moving items and extracting archives, undo/redo for file moves and renames, and smoother scrolling for large directories, now aligned with the Content tab design.
- Cleaned up backup progress indicators to be more compact.

## Fixed
- The "Change version" and "Re-install modpack" buttons are hidden for custom file modpacks, since there's no Modrinth project to pull versions from
- The "Switch version" button on individual mods is hidden for content that isn't linked to a Modrinth project, preventing broken lookups
- Project and version links are no longer generated for content that doesn't exist on Modrinth
- Content type filter labels are now properly translated instead of displaying raw English strings.
- Fixed a bug with server onboarding/reset flow not passing the correct NeoForge loader version for the selected game version.`,
	},
	{
		date: `2026-03-26T18:45:00-07:00`,
		product: 'app',
		version: '0.12.5',
		body: `## Added
- Added a Files tab for instances, matching the Modrinth Hosting experience — browse, edit, and manage all files in your instance folder without leaving the app, ideal for editing config files, viewing crash reports, and more.
- Added new filters to the Worlds tab: Online, Offline, Singleplayer, Modded, and Vanilla, replacing the previous set.
- Added a "Browse servers" option to the Worlds tab, allowing you to search for compatible servers and quickly play or save them for later.
- Added an empty state to the Worlds tab aligned with the Content tabs, with options to add or browse for servers.
- Added icons alongside labels on instance tabs (Content, Files, Worlds, Logs) for easier visual scanning.

## Changed
- Redesigned the Worlds tab to align with the Content tab - searching and filtering for worlds and servers is now cleaner and more consistent.
- The modpack "Already installed" pop-up has been redesigned.
- The "Add server" and "Edit server" pop-ups in the worlds tab have been polished.
- Moved the "switch version" button outside of the overflow menu on the instance Content tab.

## Fixed
- Navigating back from the browse page within an instance now returns you to the tab you came from (e.g. Worlds) instead of always defaulting to Content.
- Content cards no longer sometimes display inconsistent column widths.
- Deleting content that isn't linked to a project no longer causes a crash.
- Fixed mod updates not being detected correctly in some cases.
- Deleting servers from the Worlds tab no longer causes an "out of index" error to occur.
- Server game version filter now correctly includes modded servers on the Browse page.
- Breadcrumbs in the app header now fade at the edges when overflowing instead of clipping abruptly.
- Fixed instance getting stuck at "Installing" after a failed version change.
- Fixed "Invalid game version" error when updating to newly-released Minecraft versions.`,
	},
	{
		date: `2026-03-26T18:45:00-07:00`,
		product: 'web',
		body: `## Added
- Added unsaved changes warnings to project settings pages (general, description, tags, license, and server).

## Fixed
- Server game version filter now correctly includes modded servers on the Discover servers page.
- Fixed Modpack projects with no mod loader displaying as Resource Packs in project page.
- Fixed project versions table overflowing outside of table. Version tags will now truncate.
- Fixed an unexpected styling issue with some buttons.`,
	},
	{
		date: `2026-03-26T07:22:22+00:00`,
		product: 'web',
		body: `## Fixed
- Fixed error on settings page.
- Fixed the "500 Server Error" error on the "Authorized apps" settings page.`,
	},
	{
		date: `2026-03-26T07:22:22+00:00`,
		product: 'hosting',
		body: `## Fixed
- Fixed wrong mod being disabled on hosted servers - Disabling a non-Modrinth mod could incorrectly disable a different mod instead
- Fixed content list not refreshing after installing mods - Navigating back to the content tab after installing something from Browse would show stale data for up to 10 seconds
- Fixed copying mod filenames inserting a newline - Copying a filename or version number from the content tab no longer includes a line break in the middle
- Fixed NeoForge installs sending an empty loader version - Changing to NeoForge on a hosted server could send a blank loader version, resulting in a broken installation`,
	},
	{
		date: `2026-03-24T21:14:30-08:00`,
		product: 'hosting',
		body: `## Added
- Added support for Java 25.`,
	},
	{
		date: `2026-03-17T19:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- Sorted server project categories, regions, and language filter options.
- Added GitHub Pages image links to the list of domains that can bypass the wsrv.nl image proxy for more real-time dynamic images.`,
	},
	{
		date: `2026-03-17T19:30:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Fixed being unable to sort by project type and updates at the same time on the Content tab.
- Fixed a visual flicker when toggling some content on and off.
- Removed redundant org symbol from the Content list that threw off alignment.`,
	},
	{
		date: `2026-03-17T12:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed personal access token settings page erroring.`,
	},
	{
		date: `2026-03-17T12:15:00-08:00`,
		product: 'hosting',
		body: `## [Content Management Overhaul](/news/article/content-management-overhaul)
- We've overhauled the Content tab and improved parity with Modrinth App. Check out our [blog post](/news/article/content-management-overhaul) to learn more.`,
	},
	{
		date: `2026-03-13T00:15:00-00:00`,
		product: 'app',
		version: '0.12.2',
		body: `## Hotfixes
- Fixed search pages not showing beyond the first page.`,
	},
	{
		date: `2026-03-12T16:30:00-00:00`,
		product: 'app',
		version: '0.12.1',
		body: `## Improvements
- Added shift + click multiselect to the content tab.
- Fixed overflow problem with the content sort button in the content tab.
- Bulk enable, bulk disable and bulk delete actions are now done immediately all in one go, rather one by one.
- Improved installing visual and state management for content on the content tab.`,
	},
	{
		date: `2026-03-12T14:05:00-00:00`,
		product: 'app',
		version: '0.12.0',
		body: `## Major changes
- Overhauled the "Content" tab on instances
	- Installed modpacks now display under the content tab
	- Content that came bundled with a modpack is now separated from content you have installed on top of it. To view a modpack's content, click the "Content" button in the modpack's card.
	- Added the ability to sort content by date added.
	- Overhauled the pop-out screen for updating a modpack. It will now make it clearer when a version is likely incompatible, and will show you the changelogs of each version.
	- Various bugs and inconsistencies with the content list has now been fixed.

## Improvements
- Fixed the "add server to instance" pop-out opening slowly.
- Fixed project pages not showing organizations under "Creators" in the sidebar.
- In the library, split "Downloaded" tab into "Modpacks" and "Servers" depending on instance type.`,
	},
	{
		date: `2026-03-10T16:40:00-00:00`,
		product: 'app',
		version: '0.11.4',
		body: `## Improvements
- Fix PostHog analytics
- Improve language selector
- Improve server play analytics tracking`,
	},
	{
		date: `2026-03-06T19:10:00-08:00`,
		product: 'app',
		version: '0.11.3',
		body: `## Improvements
- Added warning banner for installing content to server instance.
- Fixed server instance pinging to be less jumpy and only ping once in instance.
- Fixed unlinking instance not giving sufficient feedback.
- Improved the identification of server project worlds for tracking.
- Fixed many other visual issues with server projects.`,
	},
	{
		date: `2026-03-06T18:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Added the ability to search your own unlisted projects when selecting required content for a server project.
- Added support for bulk editing of links of server projects.
- Fixed server project tags in project settings having missing icons or unformatted names.
- Fixed many other visual issues with server projects.`,
	},
	{
		date: `2026-03-03T17:30:00-08:00`,
		product: 'app',
		version: '0.11.2',
		body: `## [Introducing Server Projects](/news/article/introducing-server-projects)
- Added new Server Project type
  - Three compatibility types: vanilla, modded (published pack), or modded (uploaded pack)
- Added new linked server instance type that receives updates from the server
  - Joining a server from the app downloads the required content and launches you directly into the server.`,
	},
	{
		date: `2026-02-16T12:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed slider inputs not being styled correctly.
- Fixed tabbed modal icons shrinking when the text is too long.
- Fixed version dependencies sometimes appearing as "Unknown project"
- Fixed overflow in the collections list when descriptions contain very long words.`,
	},
	{
		date: `2026-02-09T16:45:00-08:00`,
		product: 'app',
		version: '0.10.29',
		body: `v0.10.28 failed to release due to a technical issue; its changes are included in this changelog.

## Improvements
- Revamped project lists to use a more modern design with new functionality:
	- Tags are now shown more intelligently, relegating themselves to the overflow menu when selected.
	- Loaders will be relegated to overflow when a loader is selected or is of another project type.
	- Non-featured tags now show in the tag overflow menu, rather than not at all.
	- Hover download count, follower count, or date to view a more precise number.
	- The entire card is now clickable to navigate to the project.
	- Project banners now display at a consistent 2:1 aspect ratio, rather than being variable.
- Added app update notification for Linux users.
- Fixed security policy issue updating capes.
- Adjusted pop-up design to include a border.
- Categories are now sorted alphabetically based on language, not just the English names.
- Fixed iframes in descriptions removing all query parameters, even ones that it's supposed to allow.
- Updated translations.`,
	},
	{
		date: `2026-02-09T16:25:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed users running into rate-limiting issues due to the pre-fetching in discover pages.
- Fixed there being no gap between projects and collections on user profiles.`,
	},
	{
		date: `2026-02-09T07:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed tabs on project pages not working properly sometimes, displaying a highlight on the wrong tab.
- Fixed iframes in descriptions removing all query parameters, even ones that it's supposed to allow.`,
	},
	{
		date: `2026-02-09T07:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed creators being unable to edit their projects in certain cases.
- Fixed version metadata inference not working properly when uploading multiple files.
- Fixed pop-up buttons being difficult to press on mobile in some cases.
- Updated tax reporting threshold for 2026 to be $2,000.
- Updated translations.`,
	},
	{
		date: `2026-02-07T12:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Categories are now sorted alphabetically based on language, not just the English names.
- Fixed grid mode project lists sometimes displaying as a single, large column.
- Fixed project icons becoming extremely bright and sometimes blown out on hover.
- Fixed project author displaying as underlined when other hoverable elements are being hovered over.`,
	},
	{
		date: `2026-02-07T12:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed grid project lists not displaying status on user profiles.`,
	},
	{
		date: `2026-02-07T12:10:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed grid project lists displaying too narrow sometimes.
- Fixed grid project list on user profiles not displaying project banners.
- Fixed grid project list cards not matching the height of their neighbor.`,
	},
	{
		date: `2026-02-07T11:45:00-08:00`,
		product: 'web',
		body: `## Improvements
- Revamped project lists to use a more modern design with new functionality:
	- Tags are now shown more intelligently, relegating themselves to the overflow menu when selected.
	- Loaders will be relegated to overflow when a loader is selected or is of another project type.
	- Non-featured tags now show in the tag overflow menu, rather than not at all.
	- Hover download count, follower count, or date to view a more precise number.
	- The entire card is now clickable to navigate to the project.
	- Project banners now display at a consistent 2:1 aspect ratio, rather than being variable.`,
	},
	{
		date: `2026-02-07T10:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some issues with member permissions on projects.
- Enabled Filipino, Indonesian, Korean, Dutch, and Vietnamese.`,
	},
	{
		date: `2026-02-04T15:00:00-08:00`,
		product: 'web',
		body: `## Improvements
- Adjusted pop-up design to include a border.
- Changed Russian and Italian to always use numeric relative dates.
- Made category headers translatable.
- Fixed issue withdrawing gift cards in other currencies.`,
	},
	{
		date: `2026-02-03T09:15:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some .jar files being detected as Resource Packs when uploading new versions.`,
	},
	{
		date: `2026-02-02T13:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Made some clarity improvements to the Personal Access Token screen.
- Updated translations and made mod loader in a number of places translatable.`,
	},
	{
		date: `2026-01-30T13:10:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed more version caching issues.
- Disabled indexing on many non-public pages.`,
	},
	{
		date: `2026-01-30T08:00:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed version caching issues.
- Re-enabled Imgur's ability to bypass the image proxy for now until we find a more permanent solution.`,
	},
	{
		date: `2026-01-28T16:45:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some issues editing projects and updated to modern 'Save' interface for certain pages.
- Fixed issues relating to displaying 26.1 snapshot versions poorly in ranges or version selection.
- Added a line of information when filtering Shaders by game version, to inform users that they may not want to do that. Also collapsed the filter by default and moved it to the bottom of the filters.
- Fixed the Iris shader loader icon looking weird and messed up.
- Removed Imgur from image services that can bypass the image proxy.
- Improved localization loading so that more strings are translated and translatable.
- Relegated Canvas and Quilt to the 'Show more' menu due to disuse.
- Removed the blue color from the Legacy Fabric loader.
- Added Tangled as a recognized source code location.`,
	},
	{
		date: `2026-01-25T13:25:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed version settings not loading versions.`,
	},
	{
		date: `2026-01-25T12:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some issues on project pages with gallery images and tabs being de-synced.`,
	},
	{
		date: `2026-01-23T13:00:00-08:00`,
		product: 'app',
		version: '0.10.27',
		body: `## Improvements
- Fixed installing content from Discover refusing to create NeoForge instances.
- Added circuit-breaker logic to prevent Modrinth App from spamming API requests during downtime.`,
	},
	{
		date: `2026-01-23T12:25:00-08:00`,
		product: 'web',
		body: `## Improvements
- Significant performance improvements to project pages.`,
	},
	{
		date: `2026-01-22T11:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Updated Flathub to be the official recommended way to download Modrinth App on Linux.`,
	},
	{
		date: `2026-01-21T14:55:00-08:00`,
		product: 'web',
		body: `## Improvements
- Cache version changelogs so they don't need to re-fetch every time.`,
	},
	{
		date: `2026-01-18T11:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Updated home page project count to 100,000+.
- Fixed versions with duplicate changelogs not grouping together in Changelog tab on project pages.`,
	},
	{
		date: `2026-01-16T12:05:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Fixed Files tab looking weird in light mode.
- Fixed some errors with Files tab.`,
	},
	{
		date: `2026-01-16T12:05:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed analytics not working.
- Fixed navbar items with icons being invisible in light mode.`,
	},
	{
		date: `2026-01-15T15:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed project pages with many versions with long changelogs not loading.
- Fixed discover page URLs not working with certain filter types.
- Added loader colors to the search filters.`,
	},
	{
		date: `2026-01-15T13:30:00-08:00`,
		product: 'app',
		version: '0.10.26',
		body: `## Improvements
- Fixed many checkboxes not having labels for screen readers.
- Fixed 'Jump back in' setting not working sometimes.
- Fixed crash issues when opening folders.`,
	},
	{
		date: `2026-01-12T16:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- Made a number of enhancements to the version creation & editing flow.`,
	},
	{
		date: `2026-01-08T12:30:00-08:00`,
		product: 'app',
		version: '0.10.25',
		body: `## Added
- Added language selection settings, now available in beta.

## Improvements
- Fixed issue launching 26.1 Snapshot 2.
- Throttled server pinging to fix a server ping spam issue on certain systems.`,
	},
	{
		date: `2026-01-05T17:05:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some issues with the analytics page, causing it to not load countries properly.
- Improved error handling when withdrawing money, and made it easier for support team to help users with errors.
- Updated crowd-sourced translations.`,
	},
	{
		date: `2026-01-05T17:05:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Overhauled the Files tab for servers for better performance, fewer bugs, and new features like file multiselect.`,
	},
	{
		date: `2026-01-05T12:35:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed an issue when upgrading a Modrinth Hosting server.`,
	},
	{
		date: `2026-01-01T17:25:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed balance page displaying NaN.`,
	},
	{
		date: `2025-12-31T10:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed country charts not showing in analytics.
- Fixed status link on error page.
- Fixed collections with many projects failing to load.
- Removed incorrect suggestion to use US PayPal for international users.`,
	},
	{
		date: `2025-12-29T14:40:00-08:00`,
		product: 'web',
		body: `## Added
- Language changer, now available in beta.
## Improvements
- Updated DMCA agent info.
- Fixed withdraw history to show the same information as when you are withdrawing.
- Fixed authorizations page not loading.
- Fixed withdrawing to a company bank account not working when owner info is needed.
- Fixed various issues with version environments.`,
	},
	{
		date: `2025-12-22T14:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed error when withdrawing in certain circumstances.`,
	},
	{
		date: `2025-12-22T12:55:00-08:00`,
		product: 'app',
		version: '0.10.24',
		body: `## Improvements
- Fixed issue with modpack export not working with certain projects.`,
	},
	{
		date: `2025-12-19T13:45:00-08:00`,
		product: 'web',
		body: `## Improvements
- Improved the version creation and editing from feedback we have received:
	- Made it easier to edit exactly what you want to about a version.
	- Restored the ability to create and edit versions and gallery images from the public pages.
	- Changelog stage is now larger.
	- Fixed modpack uploading.
	- Fixed version subtitle being limited to 32 characters.
	- Fixed version links after editing.
	- Fixed dependency search only showing mod projects.`,
	},
	{
		date: `2025-12-18T13:40:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed non-members being informed of version and gallery editing having moved.
- Fixed being able to de-select the project type in version settings, and then getting stuck.
- Fixed some issues with non-USD gift card withdrawal.`,
	},
	{
		date: `2025-12-18T12:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- [Overhauled version creation](/news/article/streamlined-version-creation) to be more intelligent and easier to use.
- Versions and gallery images are now created and edited in project settings.`,
	},
	{
		date: `2025-12-18T11:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Added support for non-USD gift cards.
- Fixed issue with gift cards with lots of denominations.
- Fixed issue with subregions for crypto & bank withdrawals.`,
	},
	{
		date: `2025-12-16T13:15:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed collection pages requiring auth.`,
	},
	{
		date: `2025-12-16T13:15:00-08:00`,
		product: 'app',
		version: '0.10.23',
		body: `## Improvements
- Fixed installation of newer NeoForge versions.
- Added Java 25 support to settings for Minecraft 26.1.`,
	},
	{
		date: `2025-12-11T17:00:00-08:00`,
		product: 'app',
		version: '0.10.22',
		body: `## Improvements
- Updated Modrinth Servers branding to new Modrinth Hosting branding.
- Fixed server pinging blocking the app from loading.
- Fixed instance overrides for window and Java settings not being able to be disabled.`,
	},
	{
		date: `2025-12-11T16:15:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Fixed some issues with the content list when disabling content.
- Improved the design of server notices.`,
	},
	{
		date: `2025-12-11T16:15:00-08:00`,
		product: 'web',
		body: `## Improvements
- Moved search pages to /discover/<type>.
- Updated collections page design to be more modern.
- Fixed some inconsistencies with collection icons around the site.
- Fixed some issues with the revenue balance bar.
- Fixed the width of news articles on the landing page.
- Made game versions automatically update.`,
	},
	{
		date: `2025-12-08T10:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed license URL being unable to remove from projects.`,
	},
	{
		date: `2025-12-05T12:00:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Implemented some feedback from the new backups page.
- Improved node error handling.`,
	},
	{
		date: `2025-12-03T18:40:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Overhauled the backups page to be clearer and significantly more reliable.`,
	},
	{
		date: `2025-12-03T14:45:00-08:00`,
		product: 'web',
		body: `## Changes
- Updated Modrinth Servers branding to new Modrinth Hosting branding.`,
	},
	{
		date: `2025-11-28T11:45:00-08:00`,
		product: 'app',
		version: '0.10.21',
		body: `## Improvements
- Install dependencies added in an update automatically.
- Fixed auth server check.`,
	},
	{
		date: `2025-11-19T15:15:00-08:00`,
		product: 'app',
		version: '0.10.20',
		body: `## Improvements
- Improved contrast, visibility, and consistency of UI elements, especially in light mode.
- Fixed ads showing up in the loading screen, even when you have Modrinth+.
- Added a warning banner when Minecraft's authentication servers are detected to be down.
- Fixed icon when creating an instance not being saved.`,
	},
	{
		date: `2025-11-14T12:15:00-08:00`,
		product: 'hosting',
		body: `## Improvements
- Improved the performance of the servers list.
- Fixed startup commands not being updated properly.
- Fixed autocomplete on pardon-ip and ban-ip commands.`,
	},
	{
		date: `2025-11-14T12:15:00-08:00`,
		product: 'web',
		body: `## Improvements
- Improved contrast, visibility, and consistency of UI elements, especially in light mode.
- Fixed the chargest page not working properly.
- Fixed certain icons showing above the mobile navbar.`,
	},
	{
		date: `2025-11-11T12:50:00-08:00`,
		product: 'app',
		version: '0.10.19',
		body: `## Improvements
- Fixed automatic dependency resolution ignoring the selected mod loader.`,
	},
	{
		date: `2025-11-10T11:20:00-08:00`,
		product: 'app',
		version: '0.10.18',
		body: `No changes.`,
	},
	{
		date: `2025-11-07T21:10:00-08:00`,
		product: 'web',
		body: `## Improvements
- Enhanced syntax highlighting support for skript, mcfunction, and kubejs code blocks in Markdown descriptions.`,
	},
	{
		date: `2025-11-07T15:45:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed download button pop-up on Resource Pack projects.`,
	},
	{
		date: `2025-11-07T09:30:00-08:00`,
		product: 'app',
		version: '0.10.17',
		body: `## Improvements
- Sorting and grouping options in the Library page are now persistent.
- Instance content filters are now remembered until you close the app.
- Improved performance when 'Advanced rendering' is disabled, especially on Linux.
- Fixed account list not being scrollable.
- Fixed glitchy text selection in Logs page.`,
	},
	{
		date: `2025-11-07T09:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed 'Advanced rendering' toggle not working properly on many popups.`,
	},
	{
		date: `2025-11-07T08:05:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed some further issues with the new withdrawal experience.`,
	},
	{
		date: `2025-11-04T18:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Fixed an issue with PayPal International fees.`,
	},
	{
		date: `2025-11-04T16:20:00-08:00`,
		product: 'web',
		body: `## Improvements
- Some bugfixes to the new withdrawal experience.`,
	},
	{
		date: `2025-11-03T15:30:00-08:00`,
		product: 'web',
		body: `## Improvements
- Revamped creator revenue page and withdrawal experience.`,
	},
	{
		date: `2025-10-30T16:30:00-07:00`,
		product: 'app',
		version: '0.10.16',
		body: `## Security fixes
- Fixed a security vulnerability with .mrpack import zip parsing. Thanks to [Thinkseal](https://github.com/Thinkseal) for reporting this.

## Improvements
- Fixed stacking multiple instance wrapper commands.
- Fixed instance-provided filters still showing as locked in the filters bar even when the filter is unlocked.
- Fixed "Friends" title showing up in the sidebar twice when you have no friends.
- Fixed the "Add friends" button not working properly.`,
	},
	{
		date: `2025-10-26T18:30:00-07:00`,
		product: 'app',
		version: '0.10.15',
		body: `## Improvements
- Fixed skins page uploading modified 'normalized' versions of the skin texture instead of the original.
- Improved skins page lighting to have the player model be lit more from the front.`,
	},
	{
		date: `2025-10-26T18:05:00-07:00`,
		product: 'web',
		body: `## Improvements
- Fixed the colors of OLED mode being brighter than intended.`,
	},
	{
		date: `2025-10-24T21:05:00-07:00`,
		product: 'app',
		version: '0.10.14',
		body: `## Improvements
- Fixed window maximized state not being saved properly.
- Fixed padding issue when Friends are loading.
- Fixed the colors of OLED mode being brighter than intended.`,
	},
	{
		date: `2025-10-19T17:45:00-07:00`,
		product: 'app',
		version: '0.10.13',
		body: `## Improvements
- Revamped the app sidebar and friends UI to be more straightforward and easier to use.
- Improved the UI of the Modrinth account button in the bottom left corner. It's now more visually consistent with the other navigation buttons and it has a link to your profile.
- Updated the ad fallback to be green again instead of blue.
- Fixed 'Open folder' in the instance page context menu having the wrong icon.`,
	},
	{
		date: `2025-10-15T12:15:00-07:00`,
		product: 'app',
		version: '0.10.12',
		body: `## Improvements
- Fixed cache sticking around for way too long (30 hours instead of 30 minutes).`,
	},
	{
		date: `2025-10-15T04:11:00-07:00`,
		product: 'app',
		version: '0.10.11',
		body: `## Improvements
- Fixed ads being able to play audio.`,
	},
	{
		date: `2025-10-14T18:45:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Removed 'Prepare download' step for downloading backups, you can now just download them directly.`,
	},
	{
		date: `2025-10-08T13:45:00-07:00`,
		product: 'web',
		body: `### Improvements
- Add ability to download tax form after submission.`,
	},
	{
		date: `2025-10-07T09:50:00-07:00`,
		product: 'web',
		body: `### Improvements
- Allow users to fill out tax form when attempting a withdraw that exceeds $600/yr threshold.`,
	},
	{
		date: `2025-10-04T17:20:00-07:00`,
		product: 'app',
		version: '0.10.10',
		body: `## Improvements
- Fixed Minecraft versions 1.12.2 and earlier failing to install.`,
	},
	{
		date: `2025-10-04T09:45:00-07:00`,
		product: 'app',
		version: '0.10.9',
		body: `### Security fixes
- Fixed a couple Modrinth Pack (\`.mrpack\`) importing security vulnerabilities.`,
	},
	{
		date: `2025-10-01T19:05:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added banner informing Russian users of our non-compliance with censorship laws that will lead to Modrinth being blocked in Russia. For more info, see [our news article on it](/news/article/standing-by-our-values).`,
	},
	{
		date: `2025-09-29T12:50:00-07:00`,
		product: 'web',
		body: `### Improvements
- Re-enabled the creation of organizations.
- Added limits for creating content on Modrinth
	- Up to 256 projects
	- Up to 16 organizations
	- Up to 64 collections
	- If you need more, please contact [support](https://support.modrinth.com) and explain why, and we can increase your limits.`,
	},
	{
		date: `2025-09-29T12:50:00-07:00`,
		product: 'app',
		version: '0.10.8',
		body: `### Improvements
- Overhauled Modrinth App updater to make it easier to stay up-to-date.
  - Updates will now be downloaded in the background to make a seamless updating experience.
  - When an update is downloaded, it will prompt you to reload the app.
  - If a metered internet connection is detected, it will ask you before downloading the update.
- Fixed how transparency is handled on the skins page. (Contributed by [Jerozgen](https://github.com/modrinth/code/pull/4373))
- Removed the 'Advanced' toggle in the Instance creation interface.
- Improved version selection when installing content.
	- Installing versions from the Discover content page will now install a version according to your filters, rather than simply the latest.
	- Dependencies will now download with the same logic as the content being installed.
	- Non-mod projects and dependencies will now be installed properly.
- Fixed window dragging issues with the top bar. (Contributed by [aervxa](https://github.com/modrinth/code/pull/4218))
- Fixed an empty servers.dat file being created when one doesn't already exist, preventing certain mods from providing defaults.
- Fixed long creator names overflowing on project pages.
- Strings in Markdown descriptions that look like domain names or IP addresses will no longer automatically be converted to links, such as \`README.md\`.
- When adding friends, unknown users will now show an error.
- Pressing 'Enter' after typing in a friend's username will now send the friend request.
- Improved error handling from Modrinth API.
- Fixed the white flash when the app is opened on certain systems. (Contributed by [aervxa](https://github.com/modrinth/code/pull/4177))`,
	},
	{
		date: `2025-09-25T19:15:00-07:00`,
		product: 'web',
		body: `### Improvements
- Temporarily disabled the creation of Organizations.`,
	},
	{
		date: `2025-09-21T15:45:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added tax compliance for creators who have withdrawn over the tax reporting threshold.
- Fixed project download interface displaying empty for projects that only support snapshots.`,
	},
	{
		date: `2025-09-08T14:45:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed world seed being rounded in options.`,
	},
	{
		date: `2025-09-07T15:55:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed Modrinth App sign in redirect when using SSO.`,
	},
	{
		date: `2025-09-03T15:40:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed a number of bugs with the Modrinth App marketing page
- Added clearer notices about Modrinth App's beta status on marketing page.
- Added disclaimer about Modrinth App's issues on Linux to marketing page.
- Fixed certain icons in settings shrinking size on mobile.
- In project settings, the description page no longer refers to all projects as mods.
- Fixed spelling error during sign up.`,
	},
	{
		date: `2025-09-02T10:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed text animation timing on landing page.
- Fixed file upload buttons on gallery and version pages not being selectable with the keyboard.
- Fixed long creator names overflowing on project pages.
- Fixed project summaries with long words in search results causing overflow issues.`,
	},
	{
		date: `2025-09-01T16:20:00-07:00`,
		product: 'web',
		body: `### Improvements
- Significantly improved the performance of certain project pages.
- Strings in Markdown descriptions that look like domain names or IP addresses will no longer automatically be converted to links, such as \`README.md\`.
- Fixed project environment settings sometimes showing the wrong warning/info message.`,
	},
	{
		date: `2025-08-31T17:15:00-07:00`,
		product: 'web',
		body: `### Improvements
- Updated some of the publishing checklist messages.
- Fixed certain buttons having the wrong focus effect in Firefox browsers.`,
	},
	{
		date: `2025-08-31T11:50:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed mods with datapack or plugin versions being unable to set environment.
- Fixed users getting empty notifications for messages they can't see.`,
	},
	{
		date: `2025-08-31T10:35:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed screen reader accessibility of the new project environments settings page.
- Fixed mobile responsiveness of project settings page.
- Fixed error loading project pages when using the project ID in the URL.
- Updated the message for unverified environments when the user does not have permission to update the environment.
- Improved handling of projects with multiple environments.
- Fixed blog posts not loading images when missing a slash at the end of the URL.`,
	},
	{
		date: `2025-08-28T18:45:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed modpacks showing an environment migration warning perpetually.
- Fixed environment settings being unclear about permissions.`,
	},
	{
		date: `2025-08-28T16:50:00-07:00`,
		product: 'web',
		body: `### Improvements
- Overhauled creator-facing project environment metadata
	- This is part of a larger project to make environment data across Modrinth more reliable. Read [this blog post](/news/article/new-environments) for more information.
- Improved performance of project pages.`,
	},
	{
		date: `2025-08-28T16:50:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed issue with Files page not showing files in the correct order sometimes.
- Fixed Medal servers showing a confusing cancellation/suspension notice.`,
	},
	{
		date: `2025-08-20T13:30:00-07:00`,
		product: 'app',
		version: '0.10.7',
		body: `### Improvements
- Fixed Quick Play not working with Singleplayer worlds.
- Updated ad fallback to Medal promo.`,
	},
	{
		date: `2025-08-19T13:56:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed Modrinth Servers marketing page requiring auth.
- Fixed mobile responsiveness of Modrinth Servers Medal collaboration banner.`,
	},
	{
		date: `2025-08-19T11:10:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Improved upgrading experience.`,
	},
	{
		date: `2025-08-19T11:10:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added Modrinth Servers free trial promotion in partnership with Medal.
- Fixed typo in revenue page.`,
	},
	{
		date: `2025-08-18T09:10:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed various dropdowns not appearing.`,
	},
	{
		date: `2025-08-18T09:10:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed a bunch of random NaNs appearing throughout the UI.`,
	},
	{
		date: `2025-08-17T15:35:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed notification pages not loading.`,
	},
	{
		date: `2025-08-15T13:15:00-07:00`,
		product: 'app',
		version: '0.10.6',
		body: `### Improvements
- Fixed Forge versions between 1.17.1 and 1.20.3 failing to launch.
- Fixed search page constantly resetting back to page 1.`,
	},
	{
		date: `2025-08-15T11:55:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed project version pages not loading.`,
	},
	{
		date: `2025-08-15T11:45:00-07:00`,
		product: 'app',
		version: '0.10.5',
		body: `### Improvements
- On Windows, the app will now install per-user rather than system-wide.
	- This allows future versions of Modrinth App to update seamlessly if the user is not an administrator.
	- When updating to this version, the app will prompt you for Admin elevation in order to remove the old system-wide installation.
	- Desktop shortcuts should be migrated automatically to the new installation location.
- Improvements to the Skins page.
	- Fixed skins being mirrored.
	- Added automatic detection of arm style from skin file.
	- Improved performance of skin renderer.
	- Added anti-aliasing to the skin renderer to make it appear smoother.
	- Tweaked the rendering of the spotlight below the player model.
- Allow offline servers to still be joined from Worlds tab.
	- Some servers display as offline as a privacy measure, or only start up once a player attempts to join.
- Improved Modrinth user account login to use your default web browser.
- Updated the appearance and functionality of error notifications to match the Modrinth website.
- Fixed search not returning to first page when filters are changed.
- Fixed modpacks showing up with the "Optimization" tag on Home page even when it's not a featured category on the project.
- Improved pinging Minecraft servers for older versions in the Worlds tab to more closely match how the client would ping them.
- Added Quick Play functionality for Minecraft servers on versions before 1.20.
- Fixed the tracking of last played time for Minecraft servers on versions before 1.7.2.
- Fixed the order when sorting Library page by game version.
- Fixed the incompatibility warning not remembering the version you clicked on.
- Added common snapping points to memory allocation sliders.
- Increased the size of the 'Logs' page on instances.
- Fixed failure when clicking 'Test' on Java versions.
- Fixed the back/forward buttons appearing with white icons in light mode.
- Fixed 'Party Alex' skin not using slim character model.
- Improved resilience of Minecraft launching on Java 8 under certain circumstances.
- Added system for showing users surveys to provide feedback on their experience with Modrinth App.

**This update was originally launched as 0.10.4, but was pulled due to issues with many functions of the app.**`,
	},
	{
		date: `2025-08-14T14:20:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added additional items to the publishing checklist to help ensure creators address potential issues before submitting for review.`,
	},
	{
		date: `2025-08-01T21:30:00-04:00`,
		product: 'web',
		body: `### Improvements
- Fixed issues with the newsletter subscription checkbox & buttons on news pages. ([#4072](https://github.com/modrinth/code/pull/4072), [#4073](https://github.com/modrinth/code/pull/4073))
- You can now access the "Moderation" tab on project pages again even if your project is approved. ([#4067](https://github.com/modrinth/code/pull/4067))
- Fixed issues with collection visibility. ([#4070](https://github.com/modrinth/code/pull/4070))
- Fixed text issue on collection icon upload dropdown. ([#4069](https://github.com/modrinth/code/pull/4069))`,
	},
	{
		date: `2025-08-01T21:30:00-04:00`,
		product: 'hosting',
		body: `### Improvements
- Server status information is now correctly displayed in the 'My Servers' page. ([#4071](https://github.com/modrinth/code/pull/4071))
- Fixed an error with displaying startup settings.
- Improved ratelimit error message.`,
	},
	{
		date: `2025-07-19T15:20:00-07:00`,
		product: 'web',
		body: `### Improvements
- Removed Tumblr icon from footer as we no longer use it.
- Reverted changes to publishing checklist since they need more work.`,
	},
	{
		date: `2025-07-16T12:40:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed report body overflowing with large images.`,
	},
	{
		date: `2025-07-15T13:55:00-07:00`,
		product: 'web',
		body: `### Improvements
- Updated language around DDoS protection of Modrinth Servers products.`,
	},
	{
		date: `2025-07-15T12:40:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added copyright policy and DMCA links to footer.
- Updated Modrinth Servers FAQ to include the new UK location.`,
	},
	{
		date: `2025-07-15T08:20:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed gallery images from overflowing with long words in their descriptions.`,
	},
	{
		date: `2025-07-09T22:15:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed pasted links being unnecessarily wrapped in Markdown formatting in Markdown editor.
- Added a security.txt file to the site.
- Changed the Europe location for Modrinth Servers to show as Central Europe with the flag of Germany to reflect its location better.`,
	},
	{
		date: `2025-07-08T14:00:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed Modrinth Servers showing as out of stock when navigating to the page directly.`,
	},
	{
		date: `2025-07-08T11:10:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Reapplied error handling improvements, with more improvements.`,
	},
	{
		date: `2025-07-07T22:20:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed issue with Servers panel failing to load.`,
	},
	{
		date: `2025-07-07T17:45:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Reverted error handling improvements.`,
	},
	{
		date: `2025-07-07T01:10:00-07:00`,
		product: 'app',
		version: `0.10.3`,
		body: `### Improvements
- Added a workaround for Java 8 instances failing to load.

### Known issues
- Java installations will show as 'Failed' when you test them. This is a visual bug, and does not mean the Java installation is not working.`,
	},
	{
		date: `2025-07-06T16:30:00-07:00`,
		product: 'app',
		version: `0.10.2`,
		body: `### Improvements
- Added additional default skins from free official Minecraft skin packs.
- Fixed some parts of the player model on Skins page rendering incorrectly.
- Fixed a number of issues with skin images not loading on macOS.
- Fixed old Forge versions not loading properly.
- Fixed a typo in Appearance settings for hiding Skins page nametag.

### Known issues
- Java installations will show as 'Failed' when you test them. This is a visual bug, and does not mean the Java installation is not working.`,
	},
	{
		date: `2025-07-05T12:00:00-07:00`,
		product: 'app',
		version: `0.10.1`,
		body: `### Improvements
- News section will now only show up to 4 articles.
- Fixed critical issue with updating on Windows.
- Fixed search being broken after a query that yields no results.
- Fixed 'Jump back in' section on Home page not working.
- Fixed too many Quick Instance items on the sidebar causing the UI to overflow.`,
	},
	{
		date: `2025-07-04T12:00:00-07:00`,
		product: 'app',
		version: `0.10.0`,
		body: `**Note: This update is no longer available to download due to issues, you should use v0.10.1**

### Added
- Added Skins page as a beta feature. There may be some minor bugs with it, but we'd love to get user feedback on this feature as it's been one of our most highly requested features.
  - Save as many of your own skins as you'd like to swap between them at any moment.
  - Pick a default cape, or override the cape on any of your saved skin profiles to tailor each look perfectly.
  - Choose between any of the default Minecraft skins.

### Improvements
- Updated News section to pull data from our new custom news feed.
- Fixed videos from GitHub not working in project descriptions.
- Fixed data related to a world not being deleted from the database when the world was deleted.
- Standardized relative date timestamps across the app.
- Fixed 'Reset icon' button for Singleplayer worlds state not being reset when opening the Edit interface.
- Fixed 'Repair' button showing while an instance is installing.
- Fixed instances with non-UTF8 text files failing to launch or import.
- Fixed launch hooks being unable to be cleared on an instance.
- Fixed search results breaking if page number goes out of bounds.
- Fixed servers running old Minecraft versions not showing last played time.`,
	},
	{
		date: `2025-07-04T12:00:00-07:00`,
		product: 'web',
		body: `### Changed
- Changed fallback ad placeholder from promoting Modrinth+ to Modrinth Servers.
- Fixed news section rendering incorrectly in light mode on landing page and Modrinth App page.`,
	},
	{
		date: `2025-06-30T19:15:00-07:00`,
		product: 'web',
		body: `### Added
- Added news page, with all our old blog posts now hosted on our website.

### Improvements
- Changed download count rounding to be more precise.
- Fixed Creator Monetization Program page to show accurate information again.`,
	},
	{
		date: `2025-06-30T19:15:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Progress will now show when installing Modrinth Pack (.mrpack) files.
- Fixed storage stats not linking to Files page.
- Fixed missing icons in some places.`,
	},
	{
		date: `2025-06-29T16:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Removed ads for logged in users.
- Fixed tooltips being unreadable sometimes.`,
	},
	{
		date: `2025-06-26T11:00:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed support bubble overlapping notifications sometimes.
- Fixed race condition when creating backups.`,
	},
	{
		date: `2025-06-26T11:00:00-07:00`,
		product: 'web',
		body: `### Added
- Added a dismissable Modrinth Servers promotion to project Download interface to inform users of the service's availability.

### Improvements
- Added colors for the newly added legacy mod loaders
- Improved file upload error message in some places.`,
	},
	{
		date: `2025-06-16T11:00:00-07:00`,
		product: 'web',
		body: `### Improvements
- Rolled out hotfixes with the previous days' updates.
- Failed subscriptions can now be cancelled.`,
	},
	{
		date: `2025-06-16T11:00:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Improved error handling.
- Rolled out hotfixes with the previous days' updates.'`,
	},
	{
		date: `2025-06-15T16:25:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed installing modpacks from search.
- Fixed setting subdomains.`,
	},
	{
		date: `2025-06-15T14:30:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed various issues with the panel loading improperly in certain cases.
- Fixed CPU icon being smaller than the rest.
- Server panel performance should be a little faster now.`,
	},
	{
		date: `2025-06-15T14:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Creator analytics charts will now show up to 15 projects in a tooltip instead of 5.
- Made certain scrollable containers not have a fixed height, and allow them to be smaller if they have fewer items. (Contributed by [Erb3](https://github.com/modrinth/code/pull/2898))
- Made organizations sort consistently alphabetically. (Contributed by [WorldWidePixel](https://github.com/modrinth/code/pull/3755))
- Clarified the 'File too large' error message when uploading an image larger than 1MiB in the text editor. (Contributed by [IThundxr](https://github.com/modrinth/code/pull/3774))`,
	},
	{
		date: `2025-06-03T14:35:00-07:00`,
		product: 'hosting',
		body: `### Added
- Added support for servers in Europe.
- Added server setup for new servers upon opening the panel for the first time.`,
	},
	{
		date: `2025-06-03T14:35:00-07:00`,
		product: 'web',
		body: `### Improvements
- Overhauled Modrinth Servers purchase flow.
- Added the ability to donate creator rewards to charity.`,
	},
	{
		date: `2025-05-08T09:00:00-07:00`,
		product: 'hosting',
		body: `### Added
- Added the ability to extract .zip files in the Files page.
- Added the ability to extract a remote .zip file from a URL, or from a CurseForge modpack version URL.
- Dependencies will now automatically be installed when installing a mod from Modrinth.`,
	},
	{
		date: `2025-05-08T09:00:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed game version and loader selection when editing a version only showing up to 6 selected items, making it frustrating to remove a specific version.
- Fixed organization URLs being case sensitive. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3621))
- Fixed notifications not loading sometimes. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3624))
- Fixed marking all notifications as read. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3624))
- Fixed relative time sometimes having poor rounding, and sometimes showing future dates unexpectedly. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3612))
- Fixed localized pricing not showing in some cases for Modrinth+. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3623))
- Fixed Modrinth changelog page link back to the full changelog not being clickable sometimes. (Contributed by [ThatGravyBoat](https://github.com/modrinth/code/pull/3593))
- Fixed analytics 'Views' tab not having the updated display for 'Other' regions.`,
	},
	{
		date: `2025-05-01T18:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added a button to switch Modrinth+ billing between monthly and yearly.
- Updated Modrinth App marketing page screenshots.`,
	},
	{
		date: `2025-05-01T18:10:00-07:00`,
		product: 'app',
		version: `0.9.5`,
		body: `### Improvements
- Fixed certain mods with a large number of versions not being able to be installed or load their versions.
- Fixed server descriptions not being rendered with the Minecraft font.
- When installing a modpack, the page will now change to the instance once it's created.
- Last played time for existing servers will now be loaded from log files instead of displaying "Never played".
- Home page's "Jump back in" section will now display in multiple columns when the screen is very large.
- Added the ability to launch the instance from a World entry on the Home page.
- Added the ability to hide a world from the Home page.
- Added an appearance setting to only show instances instead of worlds on the Home page.
- Fixed Home page rendering being blocked by server pings.
- Fixed Home page sometimes not sending the correct protocol version when fetching server data.
- Fixed server data not being loaded immediately after adding it.
- Fixed Worlds tab filters showing up in the wrong situations.
- Fixed new Singleplayer worlds not being added to the Worlds tab without a refresh.
- Fixed an excessive number of items showing up in "Jump back in" sometimes.
- Fixed critical error modal cutting off long single-line error messages.`,
	},
	{
		date: `2025-04-29T08:20:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed multiple 'Hidden' countries showing up in analytics, updated flag and changed to 'Other'.`,
	},
	{
		date: `2025-04-28T19:45:00-07:00`,
		product: 'hosting',
		body: `### Added
- Added support for installing snapshot versions of Minecraft.

### Improvements
- Fixed a bug where the loader version wouldn't update after changing Minecraft version if the old loader version did not support the newly selected Minecraft version.
- Improved wording of unprovisioned servers, to inform people that newly purchased servers may be unprovisioned for a small amount of time.`,
	},
	{
		date: `2025-04-28T19:45:00-07:00`,
		product: 'web',
		body: `### Improvements
- Combined Apple Silicon and Intel download links for Modrinth App into one link.
- Added an option to copy a permanent link (using IDs instead of changeable slugs) to projects, users, and organizations.
- Fixed overflow issue with dev-mode Maven coordinates widget, and changed wording.`,
	},
	{
		date: `2025-04-26T19:15:00-07:00`,
		product: 'app',
		version: `0.9.4`,
		body: `### Added
- Added a Worlds tab to instances that allow you to manage your worlds and servers directly from the app
  - Server ping, play count, and descriptions will all show before having to open the game.
  - Add, edit, and remove servers
  - Edit and delete singleplayer worlds
- Added 'Quick Play' functionality, allowing you to jump straight into worlds and servers from the app
- Added new launcher-log.txt file to log stdout to a file, similar to the Minecraft Launcher which can be helpful for debugging.

### Improvements
- Overhauled the 'Jump back in' section of the Home page, showing recently played worlds instead of just instances.
  - This supports the new 'Quick Play' functionality, allowing you to jump back into your recent worlds (on supported Minecraft versions 1.20+)
- Improved the fatal error dialog to show debug information more prominently, and allow you to copy it to share with support.
- Fixed the display of critical announcements that has been broken since 0.9.0.
- Fixed content authors not displaying properly on Content page if the content was owned by an organization.
- Fixed random errors on the Library page, causing no instances to load.
- Fixed .mrpack file association on Linux.
- Fixed occasional failures when moving app directory between disks.`,
	},
	{
		date: `2025-04-25T19:45:00-07:00`,
		product: 'web',
		body: `### Improvements
- Added feedback survey upon Modrinth Servers cancellation.
- Added FAQ question about the currency for Modrinth Servers subscription payments.`,
	},
	{
		date: `2025-04-18T22:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Updated Modrinth Servers marketing page to be accurate to post-Pyro infrastructure.`,
	},
	{
		date: `2025-04-17T02:25:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Completely overhauled the Backups interface and fixed them being non-functional.
  - Backups will now show progress when creating and restoring.
  - Backups now have a "Prepare download" phase, which will prepare a backup file for downloading.
  - You can now cancel a backup in progress and retry a failed backup.
- When a backup is in progress, you will no longer be allowed to modify the modpack or loader.
- Removed the ability to create backups on install automatically, and replaced with a notice that you may want to create a backup before installing a new modpack or loader. This is because the previous implementation of backup on install was unreliable and buggy. We are working on a better implementation for this feature and plan for it to return in the future.
- Temporarily disabled auto backups button, since they are currently not working.`,
	},
	{
		date: `2025-04-15T16:35:00-07:00`,
		product: 'hosting',
		body: `### Added
- Added ability to send surveys to customers in the panel via notices.

### Improvements
- Added titles to notices.`,
	},
	{
		date: `2025-04-12T22:10:00-07:00`,
		product: 'hosting',
		body: `### Added
- Added ability to notify customers in the panel with notices concerning their servers.`,
	},
	{
		date: `2025-04-12T22:10:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fix missing dropdown icon in publishing checklist.`,
	},
	{
		date: `2025-04-01T21:15:00-07:00`,
		product: 'web',
		body: `### Added
- Reverted Modrinth Pizza due to issues in pizza processing leading to users being redirected to [this page](https://modrinth.com/pizza/error).
- Fixed bug causing theme color to turn orange and corners turn sharp.`,
	},
	{
		date: `2025-04-01T12:00:00`,
		product: 'web',
		body: `### Added
- Added Modrinth Pizza.`,
	},
	{
		date: `2025-04-01T00:00:00`,
		product: 'web',
		body: `### Improvements
- Fixed project version field accepting more than 32 characters.`,
	},
	{
		date: `2025-03-25T18:25:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed random 'displayName' error on search pages on some browsers such as Firefox.
- Fixed 'Resubmit' icon in publishing checklist showing up when it hasn't been submitted before.`,
	},
	{
		date: `2025-03-25T10:40:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed error with links on error pages.`,
	},
	{
		date: `2025-03-24T22:30:00-07:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed server plugin loaders not being populated when browsing for plugins
- Fixed modpack search being filtered by Minecraft version when browsing for modpacks.`,
	},
	{
		date: `2025-03-24T22:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Improved error handling, especially when the Modrinth API is down.`,
	},
	{
		date: `2025-03-13T19:30:00-07:00`,
		product: 'web',
		body: `### Improvements
- Updated Modrinth Servers marketing page, removing Pyro branding.`,
	},
	{
		date: `2025-03-12T10:15:00-07:00`,
		product: 'web',
		body: `### Improvements
- Fixed low-res icons being pixelated.
- Fixed mobile navbar hiding bottom of footer.
- Updated CMP info page to correct some incorrect information.
- Updated CCPA notice with updated information since Modrinth Servers and Modrinth+.
- Fixed review page failing under edge case.`,
	},
	{
		date: `2025-03-05T17:40:00-08:00`,
		product: 'web',
		body: `### Improvements
- Fixed moderation-end pages failing under edge cases.`,
	},
	{
		date: `2025-03-05T12:40:00-08:00`,
		product: 'web',
		body: `### Improvements
- Fixed various errors with modals for some users.
- Fixed hold R button not working on some systems.`,
	},
	{
		date: `2025-03-03T22:30:00-08:00`,
		product: 'web',
		body: `### Added
- Hold R for a random project :D

### Improvements
- Improved admin navigation and admin panels.`,
	},
	{
		date: `2025-03-02T18:45:00-08:00`,
		product: 'web',
		body: `### Improvements
- Added option to copy version IDs from the version list for project members and developer mode.
- Fixed the staff moderation checklist going off the screen.`,
	},
	{
		date: `2025-02-25T10:20:00-08:00`,
		product: 'hosting',
		body: `### Improvements
- Fixed server upgrades being allowed when out of stock, despite warning.`,
	},
	{
		date: `2025-02-25T10:20:00-08:00`,
		product: 'web',
		body: `### Improvements
- Moved Minecraft brand disclaimer to bottom of footer.
- Improved clarity of the ongoing revenue period footnote on the Revenue page.
- Fixed collections without a summary being unable to be edited.`,
	},
	{
		date: `2025-02-21T13:30:00-08:00`,
		product: 'web',
		body: `### Improvements
- Collections are now sorted by creation date. (Contributed by [worldwidepixel](https://github.com/modrinth/code/pull/3286))
- Collections are no longer required to have summaries. (Contributed by [Erb3](https://github.com/modrinth/code/pull/3281))
- Fixed padding issue on revenue page.
- Fixed last modified date on Rewards Program Info page. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3287))`,
	},
	{
		date: `2025-02-20T18:15:00-08:00`,
		product: 'web',
		body: `### Improvements
- Revenue page has been updated to more clearly display pending revenue and when it will be available to withdraw. (Contributed by [IMB11](https://github.com/modrinth/code/pull/3250))
- Footer will now be forced to the bottom of the page on short pages.
- Styling fixes to moderation checklist proof form.`,
	},
	{
		date: `2025-02-19T22:20:00-08:00`,
		product: 'web',
		body: `### Added
- All-new site footer with more links, better organization, and a new aesthetic.

### Improvements
- Added Dallas location to Modrinth Servers landing page.
- Updated staff moderation checklist to be more visually consistent and more dynamic.`,
	},
	{
		date: `2025-02-18T14:30:00-08:00`,
		product: 'hosting',
		body: `### Added
- Links will now be detected in console line viewer modal.

### Improvements
- Initial loading of pages in the server panel are now up to 400% faster.
- Syncing and uploading new server icons no longer requires a full page refresh.
- Fix a case where opening the platform modal, closing it, and reopening it would cause the loader version to be unselected.
- Prevents an issue where, if crash log analysis fails, the Overview page would unrender.
- Suspended server listings now have a copy ID button.
- Fixed bugs from Modrinth Servers February Release.`,
	},
	{
		date: `2025-02-16T19:10:00-08:00`,
		product: 'web',
		body: `### Improvements
- Fixed spacing issue on confirmation modals.`,
	},
	{
		date: `2025-02-16T19:10:00-08:00`,
		product: 'hosting',
		body: `### Improvements
- Check for availability before allowing a server upgrade.`,
	},
	{
		date: `2025-02-12T19:10:00-08:00`,
		product: 'web',
		body: `### Improvements
- Servers out of stock link now links to Modrinth Discord instead of support page.`,
	},
	{
		date: `2025-02-12T19:10:00-08:00`,
		product: 'hosting',
		body: `### Added
- Added server upgrades to switch to a larger plan as an option in billing settings.`,
	},
	{
		date: `2025-02-12T12:10:00-08:00`,
		product: 'web',
		body: `### Added
- Added a 3D globe to visualize node locations to Modrinth Servers marketing page.
- Added an indicator to show when certain server plans are running low on availability.

### Improvements
- Improved out-of-stock notifications on Modrinth Servers page to be more accurate.`,
	},
	{
		date: `2025-02-11T13:00:00-08:00`,
		product: 'web',
		body: `### Improvements
- Added project issues link to report page if present.
- Added relative times for all recent versions to changelog page.
- Added header to changelog sub-pages.
- Fixed various padding issues and changelog overlapping navbar on mobile.`,
	},
	{
		date: `2025-02-11T09:00:00-08:00`,
		product: 'web',
		body: `### Added
- Added a changelog page to view recent changes to Modrinth.`,
	},
	{
		date: `2025-02-10T14:00:00-08:00`,
		product: 'web',
		body: `### Improvements
- The license selector in project settings has been updated to make selecting a license a clearer process. (Contributed by [Erb3](https://github.com/modrinth/code/pull/3225))`,
	},
	{
		date: `2025-02-10T08:00:00-08:00`,
		product: 'hosting',
		version: `February Release`,
		body: `### Added
- You can now search and filter through your server's console in the Overview tab, jump to specific results to see the log in context, select them, and copy them.
- You can now drag and select any number of lines in the console, copy them. and view them formatted.
- Hide your server's \`.modrinth.gg\` custom URL using the new **Hide subdomain label** toggle in Options > Preferences.
- The Content page has been updated to make managing your server's mods and plugins easier than ever. Now, only versions that are available for your server's Minecraft version and platform are shown by default, and you can now show beta and alpha versions in the selector.
### Improvements
- The Overview page loads faster.
- The Options > Properties page loads faster.
- The server hardware graphs in the Overview page have been rewritten to improve power efficiency and fix rendering bugs.
- The modpack selector in Options > Platform now shows more information about a modpack, like its tags, downloads, and followers.
- Reinstalling your server no longer requires the browser to refresh the page in order to work properly. We now also lock more options while a server installs to prevent your server from bricking itself.
- The server console has been rewritten to implement proper batching. All performance issues with the console previously have now been fixed.
- An error state has been added in the server list if servers are unable to be fetched.
- Sorting in the Files tab is now accessible by clicking the column headers.
- Backing up a server and erasing all its data simultaneously in the Platform page now works as expected.
- Opening a platform modal, then opening another, no longer causes versions of that platform to fail to load.`,
	},
	{
		date: `2025-02-06T10:00:00-08:00`,
		product: 'app',
		version: `0.9.3`,
		body: `### Improvements
- Prevent ads from being able to open additional windows.
- Fixed update checking only checking for mod updates.
- Fixed issue importing newer Prism instances.
- Fixed issue where instances get stuck "Installing" forever when the app is closed during an install.
- Minecraft profile is now updated every time the user's token is refreshed.
- Improved ability for package managers to update Modrinth App by skipping the updater at runtime with an environment variable.`,
	},
	{
		date: `2025-02-02T14:00:00-08:00`,
		product: 'web',
		body: `### Improvements
- The report form has been updated to walk you through the report process better and clarify some things like that the form is for Modrinth rules and terms violations, not for bug reports or DMCA takedowns.

![A screenshot of the new report form on Modrinth, using Iris Shaders as an example. The title says "Report Iris Shaders to moderators". Below that, it says "Please report violations of Modrinth Rules or Terms of Use. Examples include malicious, spam, offensive, deceptive, misleading, and illegal content. This form is not for bug reports or DMCA takedowns (See our Copyright Policy)." Then, there is a form that asks "Which of Modrinth's rules is this project violating?" with many options: Spam, Reuploaded work, Inappropriate, Malicious, Name-squatting, Poor description, Invalid metadata, Other. Reuploaded work is selected. Below that, is a note in an orange box with a warning icon: "Please note that you are *not* submitting a DMCA takedown request, but rather a report of reuploaded content. If you meant to file a DMCA takedown request (which is a legal action) instead, please see our Copyright Policy." Then, it asks you to provide additional context, including links and images, with a text editor and a submit button at the bottom.](https://cdn.modrinth.com/changelog/web/2025-02-02/reports.jpg)`,
	},
	{
		date: `2025-01-28T19:00:00-08:00`,
		product: 'web',
		body: `### Improvements
- The UI for analytics has been updated to make it way more useful. What was previously called "Last month" really meant "Previous 30 days". Now, many more options have been added such as:
  - "This month" which refers to the current calendar month (Jan 1st - Jan 28th, currently)
  - "Last month" which refers to the previous calendar month (currently, Dec 1st thru Dec 31st)

Contributed by [IMB11](https://github.com/modrinth/code/pull/1301).`,
	},
	{
		date: `2025-01-10T09:00:00-08:00`,
		product: 'hosting',
		version: 'January Release',
		body: `### Added
- Added drag & drop upload support for mod and plugin files on the content page.
- Added a button to upload files to the content page.
- Added extra info (file name, author) to each mod on the content page.
- Show number of mods in search box.
- Adds a "No mods/plugins found for your query!" message if nothing is found, with a button to show everything again.

### Improvements
- The content page layout has been enhanced, now showing the file name and author of each installed item.
- You can now upload directly from the content page, instead of having to go to the Files page.
- Auto-backup now lists options in a dropdown instead of number input.
- Auto-backup 'Save changes' button now disables when no changes are made and backups are off.
- Servers dropdowns now have rounded corners on the last elements for consistency.
- Added support for more suspension reasons.
- Will now show resubscribe button on servers when payment status is "failed" instead of just "cancelled".
- Tweak button styles for consistency.
- Only scroll to the top of the mod/plugin list when searching if already scrolled down.
- Tweak content page mobile UI.`,
	},
	{
		date: `2025-01-10T09:00:00-08:00`,
		product: 'web',
		body: `### Improvements
- Tags on project pages are now clickable to view other projects with that tag (Contributed by [Neddo](https://github.com/modrinth/code/pull/3126))
- You can now send someone a link to the download interface with a specific version and loader selected, like so: https://modrinth.com/mod/sodium?version=1.21.2&loader=quilt#download (Contributed by [AwakenedRedstone](https://github.com/modrinth/code/pull/3138))`,
	},
	{
		date: `2024-12-26T22:05:00-08:00`,
		product: 'hosting',
		body: `### Added
- Added ability for users to clean install modpacks when switching versions.

### Improvements
- New status bar in ServerListing that shows suspension reasons/upgrade status.
- Displays a new screen for servers that are being upgraded.`,
	},
	{
		date: `2024-12-25T14:00:00-08:00`,
		product: 'app',
		version: `0.9.2`,
		body: `### Improvements
- Prevent ads from being able to play audio.`,
	},
	{
		date: `2024-12-24T22:00:00-08:00`,
		product: 'app',
		version: `0.9.1`,
		body: `### Added
- Added filter to filter projects by disabled.
- Re-added back/forward navigation buttons.
### Improvements
- Fixed environment tags missing from search.
- Fixed an issue where ads could play audio.
- Changed content enable/disable buttons to toggle switches.
- Show "install" button at all time on project cards.
- Fixed issue where cards would shrink when clicking button inside them causing click not to register.
- Made sidebar hide instantly.`,
	},
	{
		date: `2024-12-23T22:16:00-08:00`,
		product: 'app',
		version: `0.9.0`,
		body: `### Improvements
- New, updated design that brings the app in-line with the website.
  - A dynamic sidebar that adjusts to the most relevant content for each page, and keeps the ad in a consistent place instead of moving all around your screen.
  - More organized settings interfaces that makes each option clearer and easier to find.
  - Managing your content is much easier with enhanced filters for content types or checking for updates.
  - Content discovery has been overhauled and now has fully-featured project pages that match the website.
  - Instances now show your total play time, and will show the last time you played on the Home screen.
  - The library page now gives responsive feedback as instances are installing.
- The beginnings of a Friends system. In the future, you will be able to share the instances you’re playing and invite them to servers.
- Access your most recent instances with ease with Quick Instances.
- Fixed “Database is locked” errors on devices with slow disks.
- Fixed a few edge cases where API downtime could lead to an invalid state.`,
	},
	{
		date: `2024-12-21T16:00:00-08:00`,
		product: 'hosting',
		body: `### Added
- Drag and drop anything in the file manager.
- Added file upload queue status bar.
- Added support for parallel file uploads to upload multiple files faster.
- Added ability to cancel in-progress file uploads.
- Creation dates are now displayed for files.
- Can now sort by most recently created files
- YAML and TOML files now support syntax highlighting
- Find and replace support in files editor

### Improvements
- Files list renders up to 200% faster.
- Image viewer performance improvements, improved UI, and better handling of large-to-display images.
- UI inconsistency fixes.
- When reinstalling the loader, the current Minecraft version is automatically selected.
- Allow user to clean install modpacks on the modpack search page.
- Fixed 'Change platform' button leading to the wrong page on a vanilla server.`,
	},
	{
		date: `2024-12-11T22:18:45-08:00`,
		product: 'hosting',
		version: `December Release`,
		body: `### Added
- Expanded loader support to include **Paper** and **Purpur** servers, offering fully native plugin compatibility.
- A live chat button has been added to the bottom right of all server pages, making it easier for customers to contact our support team.
- Automatic backups are now *rolling*. This means older backups will be deleted to make space for new backups when a new one is being created. You can also now **lock** specific backups so that they don't get deleted by the automatic backup process.
- Users can now easily create backups before reinstalling a server with a different loader.

### Improvements
- The Platform options page has been completely redesigned to streamline user interactions and improve overall clarity.
- Suspended servers now display a clear "Suspended" status instead of a confusing "Connection lost" message, allowing users to easily check their billing information.
- The console has been internally reworked to improve responsiveness and prevent freezing during high-volume spam.
- Resolved CPU usage readings that previously exceeded 100% during high-load scenarios. CPU usage is now accurately normalized to a 0–100% range across all cores.
- Corrected CPU limit settings for some servers, potentially improving performance by up to half a core.
- Fixed an issue preventing server reinstallation when at the maximum backup limit.
- Resolved installation and runtime problems with older Minecraft versions.
- Added missing dynamic system libraries to our images, ensuring compatibility with the vast majority of mods.
- Implemented several additional bug fixes and performance optimizations.
- Removed Herobrine.

### Known Issues
- Backups may occasionally take longer than expected or become stuck. If a backup is unresponsive, please submit a support inquiry, and we'll investigate further.`,
	},
].map((x) => ({ ...x, date: dayjs(x.date) }) as VersionEntry)

export function getChangelog() {
	return VERSIONS
}
