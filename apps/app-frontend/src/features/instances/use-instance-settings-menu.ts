import { SettingsIcon } from '@modrinth/assets'
import { type ButtonMenuLeafOption, defineMessage, useVIntl } from '@modrinth/ui'

import { injectInstanceActions } from '@/features/instances/instance-actions/context'
import type { GameInstance } from '@/helpers/types'

const instanceSettingsMessage = defineMessage({
	id: 'app.library.instance.action.settings',
	defaultMessage: 'Settings',
})

export function useInstanceSettingsMenu() {
	const { formatMessage } = useVIntl()
	const { openSettings } = injectInstanceActions()

	function getInstanceSettingsOption(instance: GameInstance): ButtonMenuLeafOption {
		return {
			id: 'instance-settings',
			label: formatMessage(instanceSettingsMessage),
			icon: SettingsIcon,
			disabled: instance.install_stage.includes('installing'),
			action: () => openSettings(instance),
		}
	}

	return { getInstanceSettingsOption }
}
