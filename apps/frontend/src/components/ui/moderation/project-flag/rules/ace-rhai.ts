// eslint-disable-next-line simple-import-sort/imports -- The Rust mode reads the global initialized by Ace.
import type { SaveProjectFlagModuleRequest } from '@modrinth/api-client'
import type { Ace } from 'ace-builds'
import ace from '@modrinth/ui/src/utils/ace-core.ts'
import 'ace-builds/src-noconflict/mode-rust'

const RHAI_KEYWORDS =
	'let const fn private if else switch for in while loop do until break continue return throw try catch import export as is this'

const RHAI_SNIPPETS = [
	{ caption: 'let', snippet: 'let ${1:name} = ${2:value};' },
	{ caption: 'const', snippet: 'const ${1:NAME} = ${2:value};' },
	{ caption: 'fn', snippet: 'fn ${1:name}(${2:args}) {\n\t${0}\n}' },
	{ caption: 'if', snippet: 'if ${1:condition} {\n\t${0}\n}' },
	{ caption: 'for', snippet: 'for ${1:item} in ${2:items} {\n\t${0}\n}' },
	{ caption: 'while', snippet: 'while ${1:condition} {\n\t${0}\n}' },
	{ caption: 'try', snippet: 'try {\n\t${1}\n} catch (${2:error}) {\n\t${0}\n}' },
]

const defaultCompletions: Ace.Completion[] = [
	...`${RHAI_KEYWORDS} true false`.split(' ').map((value) => ({
		caption: value,
		value,
		meta: 'Rhai keyword',
		score: 100,
	})),
	...RHAI_SNIPPETS.map((snippet) => ({ ...snippet, meta: 'Rhai snippet', score: 90 })),
]

function moduleFunctions(script: string): Ace.Completion[] {
	const code = tokenizeRhai(script)
		.map((line) =>
			line
				.map(({ type, value }) => {
					if (type === 'comment') return ' '
					if (type === 'string' || type === 'constant.language.escape') return '"'
					return value
				})
				.join(''),
		)
		.join('\n')
	const signatures = /\b(private\s+)?fn\s+([a-zA-Z_]\w*)\s*\(\s*([\w,\s]*)\)/g
	const functions: Ace.Completion[] = []
	for (const [, isPrivate, name, parameters] of code.matchAll(signatures)) {
		if (isPrivate) continue
		const args = parameters
			.split(',')
			.map((arg) => arg.trim())
			.filter(Boolean)
		const placeholders = args.map((arg, index) => `\${${index + 1}:${arg}}`)
		functions.push({
			caption: `${name}(${args.join(', ')})`,
			snippet: `${name}(${placeholders.join(', ')})$0`,
			meta: 'module function',
			score: 100,
		})
	}
	return functions
}

function importedModule(session: Ace.EditSession, position: Ace.Point, alias: string) {
	const scopes: (string | undefined)[] = [undefined]
	const tokens: Ace.Token[] = []
	for (let row = 0; row <= position.row; row++) {
		let column = 0
		for (const token of session.getTokens(row)) {
			column += token.value.length
			if (row === position.row && column > position.column) break
			if (token.type === 'comment' || !token.value.trim()) continue
			if (token.type === 'paren.lparen') {
				for (const char of token.value) if (char === '{') scopes.push(undefined)
			} else if (token.type === 'paren.rparen') {
				for (const char of token.value) if (char === '}' && scopes.length > 1) scopes.pop()
			}
			if (token.type === 'identifier' && token.value === alias && tokens.at(-1)?.value === 'as') {
				const literal = tokens.at(-2)
				if (literal?.type === 'string' && tokens.at(-3)?.value === 'import') {
					scopes[scopes.length - 1] = literal.value.slice(1, -1)
				}
			}
			tokens.push(token)
		}
	}
	return scopes.reverse().find((name) => name !== undefined)
}

export function createRhaiEditorOptions(
	getModules: () => readonly SaveProjectFlagModuleRequest[],
): Partial<Ace.EditorOptions> {
	const cache = new WeakMap<SaveProjectFlagModuleRequest, Ace.Completion[]>()
	const completer: Ace.Completer = {
		triggerCharacters: [':'],
		getCompletions(_editor, session, position, prefix, callback) {
			const before = session.getLine(position.row).slice(0, position.column - prefix.length)
			const alias = before.match(/\b([a-zA-Z_]\w*)\s*::\s*$/)?.[1]
			if (!alias) {
				callback(null, before.endsWith(':') ? [] : defaultCompletions)
				return
			}
			const token = session.getTokenAt(position.row, before.trimEnd().length)
			if (token?.type !== 'keyword.operator') return callback(null, [])
			const name = importedModule(session, position, alias)
			const module = getModules().find((item) => item.name === name)
			if (!module) return callback(null, [])
			let functions = cache.get(module)
			if (!functions) {
				functions = moduleFunctions(module.script)
				cache.set(module, functions)
			}
			callback(null, functions)
		},
	}
	return {
		useWorker: false,
		tabSize: 4,
		useSoftTabs: false,
		enableBasicAutocompletion: [completer],
		enableLiveAutocompletion: [completer],
		enableSnippets: true,
	}
}

ace['define'](
	'ace/mode/rhai_highlight_rules',
	['require', 'exports', 'ace/lib/oop', 'ace/mode/text_highlight_rules'],
	function (require, exports) {
		const oop = require('ace/lib/oop')
		const TextHighlightRules = require('ace/mode/text_highlight_rules').TextHighlightRules

		const RhaiHighlightRules = function (this: any) {
			const keywords = this.createKeywordMapper(
				{
					keyword: RHAI_KEYWORDS.replaceAll(' ', '|'),
					'constant.language': 'true|false',
				},
				'identifier',
				false,
			)

			this.$rules = {
				start: [
					{ token: 'comment', regex: /\/\/.*$/.source },
					{ token: 'comment', regex: /\/\*/.source, push: 'comment' },
					{ token: 'string', regex: /"/.source, push: 'string' },
					{ token: 'string', regex: /`/.source, push: 'template' },
					{
						token: 'string',
						regex: /'(?:\\(?:u\{[\da-fA-F]+\}|u[\da-fA-F]{4}|x[\da-fA-F]{2}|.)|[^'\\])'/.source,
					},
					{ token: 'constant.language', regex: /\(\s*\)/.source },
					{
						token: 'constant.numeric',
						regex:
							/\b(?:0x[\da-fA-F][\da-fA-F_]*|0o[0-7][0-7_]*|0b[01][01_]*|\d[\d_]*(?:\.(?!\.)\d[\d_]*)?(?:[eE][+-]?\d[\d_]*)?)\b/
								.source,
					},
					{
						token: (value: string) => {
							const token = keywords(value)
							return token === 'identifier' ? 'entity.name.function' : token
						},
						regex: /[a-zA-Z_][\w]*(?=\s*\()/.source,
					},
					{ token: keywords, regex: /[a-zA-Z_][\w]*/.source },
					{ token: 'paren.lparen', regex: /#\{|[[({]/.source },
					{ token: 'paren.rparen', regex: /[\])}]/.source },
					{
						token: 'keyword.operator',
						regex:
							/\*\*=|<<=|>>=|\.\.=|==|!=|<=|>=|&&|\|\||\?\?|\?\.|=>|::|\*\*|<<|>>|\.\.|[+\-*/%&|^]=?|[!~<>=?:.]/
								.source,
					},
					{ token: 'punctuation.operator', regex: /[,;]/.source },
					{ token: 'text', regex: /\s+/.source },
				],
				comment: [
					{ token: 'comment', regex: /\/\*/.source, push: 'comment' },
					{ token: 'comment', regex: /\*\//.source, next: 'pop' },
					{ defaultToken: 'comment' },
				],
				string: [
					{ token: 'constant.language.escape', regex: /\\./.source },
					{ token: 'string', regex: /"/.source, next: 'pop' },
					{ defaultToken: 'string' },
				],
				template: [
					{ token: 'constant.language.escape', regex: /\\./.source },
					{ token: 'paren.lparen', regex: /\$\{/.source, push: 'interpolation' },
					{ token: 'string', regex: /`/.source, next: 'pop' },
					{ defaultToken: 'string' },
				],
				interpolation: [
					{ token: 'paren.lparen', regex: /#?\{/.source, push: 'interpolation' },
					{ token: 'paren.rparen', regex: /\}/.source, next: 'pop' },
					{ include: 'start' },
				],
			}
			this.normalizeRules()
		}

		oop.inherits(RhaiHighlightRules, TextHighlightRules)
		exports.RhaiHighlightRules = RhaiHighlightRules
	},
)

ace['define'](
	'ace/mode/rhai',
	[
		'require',
		'exports',
		'ace/lib/oop',
		'ace/mode/rust',
		'ace/mode/rhai_highlight_rules',
		'ace/mode/folding/cstyle',
	],
	function (require, exports) {
		const oop = require('ace/lib/oop')
		const RustMode = require('ace/mode/rust').Mode
		const RhaiHighlightRules = require('ace/mode/rhai_highlight_rules').RhaiHighlightRules
		const FoldMode = require('ace/mode/folding/cstyle').FoldMode

		const Mode = function (this: any) {
			RustMode.call(this)
			this.HighlightRules = RhaiHighlightRules
			this.foldingRules = new FoldMode()
			this.lineCommentStart = '//'
			this.blockComment = { start: '/*', end: '*/', nestable: true }
			this.$id = 'ace/mode/rhai'
		}

		oop.inherits(Mode, RustMode)
		exports.Mode = Mode
	},
)

export function tokenizeRhai(source: string) {
	const { Mode } = ace.require('ace/mode/rhai') as { Mode: new () => Ace.SyntaxMode }
	const tokenizer = new Mode().getTokenizer()
	let state: string | string[] = 'start'
	return source.split(/\r\n|\r|\n/).map((line) => {
		const result = tokenizer.getLineTokens(line, state)
		state = result.state
		return result.tokens
	})
}
