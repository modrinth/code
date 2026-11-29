;(() => {
	try {
		const theme = window.localStorage.getItem('modrinth-ui-theme')
		document.documentElement.dataset.uiTheme = theme === 'liquid-glass' ? 'liquid-glass' : 'default'
	} catch {
		document.documentElement.dataset.uiTheme = 'default'
	}
})()
