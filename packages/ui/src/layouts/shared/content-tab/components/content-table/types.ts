import type { ContentTableItem } from '../../types'

export type ContentTableAction = 'update' | 'switchVersion' | 'toggle' | 'remove'

export interface ContentTableColumns {
	selection?: boolean
	version?: boolean
	enabledFor?: boolean
	actions?: ContentTableAction[]
}

export interface ContentTableSection {
	id: string
	label?: string
	collapsed?: boolean
	droppable?: boolean
	emptyLabel?: string
	items: ContentTableItem[]
}

export type ContentTableLayout = 'wide' | 'compact' | 'stacked' | 'narrow'

export const ROW_GATHER_DURATION = 350
