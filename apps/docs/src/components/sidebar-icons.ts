import BookOpenIcon from '@modrinth/assets/icons/book-open.svg'
import KeyIcon from '@modrinth/assets/icons/key.svg'
import PaintbrushIcon from '@modrinth/assets/icons/paintbrush.svg'
import WrenchIcon from '@modrinth/assets/icons/wrench.svg'

/** Icons for top-level sidebar items, keyed by path for links and by label for groups. */
export const sidebarIcons: Record<string, typeof BookOpenIcon | undefined> = {
	'/contributing/getting-started/': BookOpenIcon,
	'Project setup': WrenchIcon,
	'/contributing/frontend-work/': PaintbrushIcon,
	'/guide/oauth/': KeyIcon,
}
