<template>
	<li ref="card" class="list-none rounded-xl border border-solid border-surface-5 bg-surface-2">
		<button
			ref="header"
			type="button"
			class="flex !w-full flex-wrap items-center justify-between gap-x-6 gap-y-2 rounded-xl px-3 py-2.5 text-left"
			:class="{
				'sticky top-0 z-10 rounded-b-none border-0 border-b border-solid border-surface-5 bg-surface-2':
					open,
			}"
			:aria-expanded="open"
			@click="emit('toggle')"
		>
			<span class="flex min-w-0 grow basis-64 items-center gap-2">
				<ChevronRightIcon
					class="size-4 shrink-0 text-secondary transition-transform"
					:class="{ 'rotate-90': open }"
					aria-hidden="true"
				/>
				<slot name="title" />
			</span>
			<span class="flex flex-wrap items-center gap-x-5 gap-y-1 text-sm text-secondary">
				<slot name="stats" />
			</span>
		</button>
		<div
			v-if="open"
			class="flex flex-col gap-4 p-3"
			:style="{ '--sticky-top': `${headerHeight}px` }"
		>
			<slot />
		</div>
	</li>
</template>

<script setup lang="ts">
import { ChevronRightIcon } from '@modrinth/assets'
import { useElementSize } from '@vueuse/core'

const props = defineProps<{ open: boolean }>()
const emit = defineEmits<{ toggle: [] }>()

const card = useTemplateRef<HTMLLIElement>('card')
const header = useTemplateRef<HTMLButtonElement>('header')
const { height: headerHeight } = useElementSize(header, undefined, { box: 'border-box' })

/** After closing a card whose header was stuck, jumps back to where the card sits. */
watch(
	() => props.open,
	(open) => {
		const top = card.value?.getBoundingClientRect().top
		if (!open && top !== undefined && top < 0) window.scrollBy({ top, behavior: 'instant' })
	},
	{ flush: 'post' },
)
</script>
