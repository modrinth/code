// `esm-resolver` reads the global `ace`, so `ace-core` must be evaluated first.
// eslint-disable-next-line simple-import-sort/imports
import ace from './ace-core'
import 'ace-builds/esm-resolver'

import cssText from '@modrinth/assets/styles/ace.css?raw'

ace['define'](
	'ace/theme/modrinth',
	['require', 'exports', 'module', 'ace/lib/dom'],
	function (require, exports, _module) {
		exports.isDark = false
		exports.cssClass = 'ace-modrinth'
		exports.cssText = cssText

		const dom = require('ace/lib/dom')
		dom.importCssString(exports.cssText, exports.cssClass, false)
	},
)
