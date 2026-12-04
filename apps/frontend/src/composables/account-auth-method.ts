import type { Labrinth } from '@modrinth/api-client'

const STORED_ACCOUNT_AUTH_METHODS = [
	'password',
	'passkey',
	'github',
	'discord',
	'microsoft',
	'gitlab',
	'google',
	'steam',
	'paypal',
] as const

export type StoredAccountAuthMethod = (typeof STORED_ACCOUNT_AUTH_METHODS)[number]
type AccountAuthMethod = { authMethod?: StoredAccountAuthMethod; authMethodConfirmed?: boolean }
type AuthCapabilities = Pick<Labrinth.Users.v2.User, 'has_password' | 'auth_providers'>
type OAuthSignInMethod = Exclude<StoredAccountAuthMethod, 'password' | 'passkey' | 'paypal'>

export const OAUTH_PROVIDER_QUERY_PARAM = 'oauth_provider'
export const PENDING_SIGN_IN_OAUTH_PROVIDER_STORAGE_KEY = 'auth-pending-sign-in-oauth-provider'

export const isStoredAccountAuthMethod = (value: unknown): value is StoredAccountAuthMethod =>
	typeof value === 'string' && (STORED_ACCOUNT_AUTH_METHODS as readonly string[]).includes(value)

function isOAuthSignInMethod(method: unknown): method is OAuthSignInMethod {
	return (
		isStoredAccountAuthMethod(method) &&
		method !== 'password' &&
		method !== 'passkey' &&
		method !== 'paypal'
	)
}

export function linkedOAuthMethods(user?: AuthCapabilities | null) {
	return user?.auth_providers?.filter(isOAuthSignInMethod) ?? []
}

export function availableAuthMethod(
	method: StoredAccountAuthMethod | undefined,
	user?: AuthCapabilities | null,
): StoredAccountAuthMethod | undefined {
	if (!method || method === 'paypal') return undefined
	if (method === 'password') return user?.has_password === false ? undefined : method
	if (method === 'passkey') return method
	return user?.auth_providers?.includes(method) === false ? undefined : method
}

export function confirmedAuthMethod(
	account?: AccountAuthMethod | null,
	user?: AuthCapabilities | null,
) {
	if (!account?.authMethodConfirmed || !user) return undefined
	const method = account.authMethod
	if (method === 'password') return user.has_password === true ? method : undefined
	if (method === 'passkey') return method
	return isOAuthSignInMethod(method) && linkedOAuthMethods(user).includes(method)
		? method
		: undefined
}

export function inferLauncherAuthMethod(
	account: AccountAuthMethod,
	lastMethod: StoredAccountAuthMethod | undefined,
	user?: AuthCapabilities | null,
) {
	const stored = availableAuthMethod(account.authMethod, user)
	const last = availableAuthMethod(lastMethod, user)
	if (!user) return stored ?? last
	const confirmed = confirmedAuthMethod(account, user)
	if (confirmed) return confirmed
	const linked = linkedOAuthMethods(user)
	if (stored === 'password' && user.has_password === true) return stored
	if (isOAuthSignInMethod(stored) && linked.includes(stored)) return stored
	if (linked.length === 1) return linked[0]
	if (!linked.length && user.has_password === true) return 'password'
	return stored ?? last
}

export function consumeOAuthProviderHint(
	storage: Pick<Storage, 'getItem' | 'removeItem'>,
	returned: string | null,
) {
	const pending = storage.getItem(PENDING_SIGN_IN_OAUTH_PROVIDER_STORAGE_KEY)
	storage.removeItem(PENDING_SIGN_IN_OAUTH_PROVIDER_STORAGE_KEY)
	return isOAuthSignInMethod(pending) && pending === returned ? pending : null
}

export function resolveStoredAuthMethod(
	user: AuthCapabilities,
	existing: AccountAuthMethod | undefined,
	method: StoredAccountAuthMethod | null | undefined,
): AccountAuthMethod {
	const candidate = method === undefined ? existing?.authMethod : (method ?? undefined)
	const authMethod = availableAuthMethod(candidate, user)
	if (!authMethod) return {}

	const authMethodConfirmed =
		method === undefined
			? existing?.authMethodConfirmed
			: authMethod === 'password' ||
				authMethod === 'passkey' ||
				(isOAuthSignInMethod(authMethod) && linkedOAuthMethods(user).includes(authMethod))

	return { authMethod, authMethodConfirmed }
}
