interface StoredAccount {
	expires: string | number | Date
}

export interface SignInRequest {
	flow: string
	addAccount: boolean
	hasSession: boolean
}

export function getReusableStoredAccount<T extends StoredAccount>(
	request: SignInRequest,
	accounts: readonly T[],
): T | null {
	if (request.flow !== 'sign-in' || request.addAccount || request.hasSession) return null
	if (accounts.length !== 1) return null

	const [account] = accounts
	return new Date(account.expires).getTime() > Date.now() ? account : null
}
