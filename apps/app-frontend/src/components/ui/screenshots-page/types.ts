export type ScreenshotSortField = 'date' | 'name'
export type ScreenshotGroupBy = 'custom' | 'instance' | 'date' | 'none'

export type ActiveScreenshotDrag = {
	primarySelectionKey: string
	selectionKeys: string[]
}
