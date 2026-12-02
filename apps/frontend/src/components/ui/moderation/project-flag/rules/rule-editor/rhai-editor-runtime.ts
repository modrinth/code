export async function loadRhaiEditor() {
	await import('@modrinth/ui/src/utils/ace-theme')
	const [{ VAceEditor }, { createRhaiEditorOptions, tokenizeRhai }] = await Promise.all([
		import('vue3-ace-editor'),
		import('../ace-rhai'),
		import('ace-builds/src-noconflict/ext-language_tools'),
	])
	return { component: VAceEditor, createOptions: createRhaiEditorOptions, tokenize: tokenizeRhai }
}

export type RhaiEditorRuntime = Awaited<ReturnType<typeof loadRhaiEditor>>
