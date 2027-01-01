import { injectNotificationManager } from '@modrinth/ui'
import { useMutation, useQueryClient } from '@tanstack/vue-query'

import { type AppSettings, appSettingsKeys, get, set } from '@/helpers/settings.ts'

interface AppSettingsPatch {
	patch: Partial<AppSettings>
	rollback: () => void
}

export function useAppSettingsPatch() {
	const queryClient = useQueryClient()
	const { handleError } = injectNotificationManager()

	const mutation = useMutation({
		mutationKey: appSettingsKeys.update,
		scope: { id: 'app-settings' },
		networkMode: 'always',
		mutationFn: async ({ patch }: AppSettingsPatch) => set({ ...(await get()), ...patch }),
		onMutate: async ({ patch }) => {
			await queryClient.cancelQueries({ queryKey: appSettingsKeys.all })
			const previous = queryClient.getQueryData<AppSettings>(appSettingsKeys.all)
			if (previous) queryClient.setQueryData(appSettingsKeys.all, { ...previous, ...patch })
			return { previous }
		},
		onError: (error, { rollback }, context) => {
			if (context?.previous) queryClient.setQueryData(appSettingsKeys.all, context.previous)
			rollback()
			handleError(error)
		},
		onSettled: async () => {
			if (queryClient.isMutating({ mutationKey: appSettingsKeys.update }) === 1) {
				await queryClient.invalidateQueries({ queryKey: appSettingsKeys.all })
			}
		},
	})

	return (patch: Partial<AppSettings>, rollback: () => void) => mutation.mutate({ patch, rollback })
}
