<template>
	<div>
		<header
			class="break-all border-0 border-b border-solid border-surface-4 px-3 py-2 font-mono text-sm font-semibold leading-snug text-contrast"
		>
			{{ module.name }}
		</header>
		<pre
			v-if="module.script"
			:aria-label="`Code preview for ${module.name}`"
			class="ace-modrinth m-0 max-h-[min(24rem,60dvh)] overflow-auto overscroll-contain rounded-b-xl !bg-transparent p-3 font-mono text-xs font-normal [tab-size:4]"
		><code class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 whitespace-normal p-0 !leading-relaxed"><template v-for="(line, index) in lines" :key="index"><span class="select-none text-right tabular-nums text-secondary" aria-hidden="true">{{ index + 1 }}</span><span class="whitespace-pre-wrap [overflow-wrap:anywhere]"><span v-for="(token, tokenIndex) in line" :key="tokenIndex" :class="token.type.split('.').map((part) => 'ace_' + part)">{{ token.value }}</span>{{ index < lines.length - 1 ? '\n' : '' }}</span></template></code></pre>
		<p v-else class="m-0 p-3 text-sm font-normal text-secondary">Empty module.</p>
	</div>
</template>

<script setup lang="ts">
import type { ProjectFlagModule } from '@modrinth/api-client'
import '@modrinth/assets/styles/ace.css'
import { computed } from 'vue'

import type { RhaiEditorRuntime } from '../rhai-editor-runtime'

const props = defineProps<{
	module: ProjectFlagModule
	tokenize: RhaiEditorRuntime['tokenize']
}>()

const lines = computed(() => props.tokenize(props.module.script))
</script>
