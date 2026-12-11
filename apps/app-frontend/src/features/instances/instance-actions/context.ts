import { createContext } from '@modrinth/ui'
import { useTemplateRef } from 'vue'

import type { GameInstance } from '@/helpers/types'

import type InstanceActionModals from './instance-action-modals.vue'

export interface InstanceActionsContext {
	confirmDelete: (instance: GameInstance) => void
	editIcon: (instance: GameInstance) => void
	duplicateInstance: (instance: GameInstance) => void
	openSettings: (instance: GameInstance, tab?: number) => void
}

export const [injectInstanceActions, provideInstanceActions] =
	createContext<InstanceActionsContext>('InstanceActionModals', 'instanceActions')

export function setupInstanceActionsProvider() {
	const modals = useTemplateRef<InstanceType<typeof InstanceActionModals>>('instanceActionModals')

	provideInstanceActions({
		confirmDelete: (instance) => modals.value?.confirmDelete(instance),
		editIcon: (instance) => void modals.value?.editIcon(instance),
		duplicateInstance: (instance) => modals.value?.duplicateInstance(instance),
		openSettings: (instance, tab) => void modals.value?.openSettings(instance, tab),
	})
}
