import type { NuxtModrinthClient } from '@modrinth/api-client'
import { useRuntimeConfig } from 'nitropack/runtime'

import {
	createServerModrinthClient,
	type ServerModrinthClientOptions,
} from '~/helpers/server-api-client'

export function useServerModrinthClient(options?: ServerModrinthClientOptions): NuxtModrinthClient {
	return createServerModrinthClient(useRuntimeConfig(options?.event), options)
}
