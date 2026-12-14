export interface SliderInsets {
	left: number
	top: number
	right: number
	bottom: number
}

export function measureSliderInsets(container: HTMLElement, target: HTMLElement): SliderInsets {
	const style = (container.ownerDocument.defaultView ?? window).getComputedStyle(container)
	const containerRect = container.getBoundingClientRect()
	const targetRect = target.getBoundingClientRect()

	const borderLeft = parseFloat(style.borderLeftWidth) || 0
	const borderRight = parseFloat(style.borderRightWidth) || 0
	const borderTop = parseFloat(style.borderTopWidth) || 0
	const borderBottom = parseFloat(style.borderBottomWidth) || 0

	const contentBox = style.boxSizing === 'content-box'
	const extraWidth = contentBox
		? borderLeft + borderRight + parseFloat(style.paddingLeft) + parseFloat(style.paddingRight)
		: 0
	const extraHeight = contentBox
		? borderTop + borderBottom + parseFloat(style.paddingTop) + parseFloat(style.paddingBottom)
		: 0
	const layoutWidth = parseFloat(style.width) + extraWidth || containerRect.width
	const layoutHeight = parseFloat(style.height) + extraHeight || containerRect.height
	const scaleX = containerRect.width / layoutWidth || 1
	const scaleY = containerRect.height / layoutHeight || 1

	const innerWidth = layoutWidth - borderLeft - borderRight
	const innerHeight = layoutHeight - borderTop - borderBottom

	const left = (targetRect.left - containerRect.left) / scaleX - borderLeft + container.scrollLeft
	const top = (targetRect.top - containerRect.top) / scaleY - borderTop + container.scrollTop
	const width = targetRect.width / scaleX
	const height = targetRect.height / scaleY

	return {
		left,
		top,
		right: innerWidth - left - width,
		bottom: innerHeight - top - height,
	}
}
