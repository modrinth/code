export async function loadRhaiEditor() {
	const [{ default: AceEditor }, { createRhaiEditorOptions, tokenizeRhai }] = await Promise.all([
		import('@modrinth/ui/src/components/base/AceEditor.vue'),
		import('../ace-rhai'),
	])
	// Ace's noconflict bundles need the global that ace-rhai sets up when it loads.
	await import('ace-builds/src-noconflict/ext-language_tools')
	return { component: AceEditor, createOptions: createRhaiEditorOptions, tokenize: tokenizeRhai }
}

export type RhaiEditorRuntime = Awaited<ReturnType<typeof loadRhaiEditor>>
