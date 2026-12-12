import {
	ClipboardCopyIcon,
	CopyIcon,
	FolderOpenIcon,
	PlayIcon,
	SettingsIcon,
	TrashIcon,
} from '@modrinth/assets'
import type { Meta, StoryObj } from '@storybook/vue3-vite'
import { useMagicKeys } from '@vueuse/core'
import { fn } from 'storybook/test'
import { computed, nextTick, onMounted, ref } from 'vue'

import ContextMenu from '../../components/base/buttons/ContextMenu.vue'
import type { ButtonMenuOption } from '../../components/base/buttons/types'
import { contextMenuEventForElement } from '../../utils/context-menu-event'

function createOptions(shiftHeld: boolean): ButtonMenuOption[] {
	return [
		{
			id: 'play',
			label: 'Play',
			icon: PlayIcon,
			tone: 'brand',
			action: () => undefined,
		},
		{
			id: 'copy',
			label: 'Copy',
			icon: CopyIcon,
			type: 'submenu',
			options: [
				{ id: 'copy_name', label: 'Copy name', icon: CopyIcon, action: () => undefined },
				{ id: 'copy_path', label: 'Copy path', icon: CopyIcon, action: () => undefined },
				{ id: 'copy_id', label: 'Copy ID', icon: CopyIcon, action: () => undefined },
			],
		},
		{
			id: 'open_folder',
			label: shiftHeld ? 'Copy path' : 'Open folder',
			icon: shiftHeld ? ClipboardCopyIcon : FolderOpenIcon,
			action: () => undefined,
		},
		{ type: 'divider' },
		{ id: 'settings', label: 'Settings', icon: SettingsIcon, action: () => undefined },
		{
			id: 'delete',
			label: 'Delete',
			icon: TrashIcon,
			tone: 'red',
			hoverFilledOnly: true,
			action: () => undefined,
		},
	]
}

const meta = {
	title: 'Buttons/Context Menu',
	component: ContextMenu,
	parameters: {
		layout: 'fullscreen',
	},
	args: {
		label: 'Instance actions',
		onSelect: fn(),
		onOpen: fn(),
		onClose: fn(),
	},
} satisfies Meta<typeof ContextMenu>

export default meta
type Story = StoryObj<typeof meta>

export const Default: Story = {
	parameters: {
		docs: {
			description: {
				story:
					'Right-click to open. Hold Shift while the menu is open to live-update labels from an options factory.',
			},
		},
	},
	render: (args) => ({
		components: { ContextMenu },
		setup() {
			const contextMenu = ref<InstanceType<typeof ContextMenu>>()
			const target = ref<HTMLElement>()
			const { shift } = useMagicKeys()
			const shiftHeld = computed(() => !!shift.value)

			function openMenu(event: MouseEvent) {
				contextMenu.value?.open(event, () => createOptions(shiftHeld.value))
			}

			onMounted(() => {
				nextTick(() => {
					const rect = target.value?.getBoundingClientRect()
					openMenu(
						new MouseEvent('contextmenu', {
							clientX: (rect?.left ?? 80) + 80,
							clientY: (rect?.top ?? 80) + 80,
							view: window,
						}),
					)
				})
			})

			return { args, contextMenu, openMenu, target }
		},
		template: /*html*/ `
			<div
				ref="target"
				style="box-sizing: border-box; min-height: 100vh; padding: 5rem; background: var(--color-bg); color: var(--color-text-primary);"
				@contextmenu.prevent.stop="openMenu"
			>
				<div style="max-width: 32rem; border: 1px dashed var(--color-divider); border-radius: var(--radius-lg); padding: 2rem;">
					<p style="margin: 0; color: var(--color-text-secondary);">
						Right-click anywhere in this panel to reopen the menu. Hold Shift to switch
						“Open folder” to “Copy path”.
					</p>
				</div>

				<ContextMenu
					ref="contextMenu"
					:label="args.label"
					@select="args.onSelect"
					@open="args.onOpen"
					@close="args.onClose"
				/>
			</div>
		`,
	}),
}

export const Keyboard: Story = {
	parameters: {
		docs: {
			description: {
				story:
					'Shift+Enter opens the menu from the focused control, focuses the first item, and Escape/Tab restores focus to that control.',
			},
		},
	},
	render: (args) => ({
		components: { ContextMenu },
		setup() {
			const contextMenu = ref<InstanceType<typeof ContextMenu>>()
			const trigger = ref<HTMLButtonElement>()
			const { shift } = useMagicKeys()
			const shiftHeld = computed(() => !!shift.value)

			function openMenu(event: MouseEvent) {
				contextMenu.value?.open(event, () => createOptions(shiftHeld.value))
			}

			function handleTriggerKeydown(event: KeyboardEvent) {
				if (
					event.key !== 'Enter' ||
					!event.shiftKey ||
					!(event.currentTarget instanceof HTMLElement)
				) {
					return
				}
				event.preventDefault()
				openMenu(contextMenuEventForElement(event.currentTarget))
			}

			onMounted(() => {
				nextTick(() => trigger.value?.focus())
			})

			return { args, contextMenu, trigger, openMenu, handleTriggerKeydown }
		},
		template: /*html*/ `
			<div
				style="box-sizing: border-box; min-height: 100vh; padding: 5rem; background: var(--color-bg); color: var(--color-text-primary);"
			>
				<div style="max-width: 32rem; display: flex; flex-direction: column; gap: 1rem;">
					<p style="margin: 0; color: var(--color-text-secondary);">
						Focus the button, then press Shift+Enter. The first menu item is focused.
						Press Escape or Tab to close and return focus to the button.
					</p>
					<button
						ref="trigger"
						type="button"
						style="align-self: start; border: 1px solid var(--color-divider); border-radius: var(--radius-lg); background: var(--color-raised-bg); color: var(--color-contrast); padding: 0.75rem 1rem; cursor: pointer;"
						@contextmenu.prevent.stop="openMenu"
						@keydown="handleTriggerKeydown"
					>
						Focused instance
					</button>
				</div>

				<ContextMenu
					ref="contextMenu"
					:label="args.label"
					@select="args.onSelect"
					@open="args.onOpen"
					@close="args.onClose"
				/>
			</div>
		`,
	}),
}
