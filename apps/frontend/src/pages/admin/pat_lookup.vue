<template>
	<div>
		<ConfirmModal
			ref="revokeModal"
			title="Revoke personal access token?"
			:description="`This will immediately revoke **${result?.pat.name ?? 'this token'}**${result?.owner ? ` owned by **${result.owner.username}**` : ''}. This cannot be undone.`"
			proceed-label="Revoke token"
			@proceed="revoke()"
		/>
		<h2 class="m-0 mb-4 text-2xl font-semibold">PAT lookup</h2>
		<form class="card flex flex-col gap-3" @submit.prevent="lookup()">
			<label for="pat-token">
				<span class="text-lg font-semibold text-contrast">Personal access token</span>
			</label>
			<div class="flex gap-2">
				<Input
					id="pat-token"
					v-model="token"
					:icon="KeyIcon"
					placeholder="mrp_..."
					autocomplete="off"
					:spellcheck="false"
					wrapper-class="flex-1"
					input-class="font-mono"
					:disabled="isLookingUp"
					@paste="onPaste"
				/>
				<Button
					type="colored"
					color="brand"
					native-type="submit"
					:disabled="!token.trim() || isLookingUp"
					:loading="isLookingUp"
				>
					<SearchIcon aria-hidden="true" />
					Look up
				</Button>
			</div>
			<Admonition v-if="lookupError" type="critical" header="Lookup failed">
				{{ lookupError }}
			</Admonition>
		</form>

		<div v-if="result" class="card flex flex-col gap-4">
			<div class="flex flex-wrap items-start justify-between gap-3">
				<div class="flex flex-col gap-1">
					<div class="flex items-center gap-2">
						<h3 class="m-0 text-xl font-bold text-contrast">{{ result.pat.name }}</h3>
						<span
							v-if="isExpired"
							class="rounded-full bg-highlight-red px-2 py-0.5 text-sm font-semibold text-red"
						>
							Expired
						</span>
					</div>
					<span class="font-mono text-sm text-secondary">{{ result.pat.id }}</span>
				</div>
				<Button type="colored" color="red" :loading="isRevoking" @click="revokeModal?.show()">
					<TrashIcon aria-hidden="true" />
					Revoke
				</Button>
			</div>

			<div class="flex flex-col gap-1">
				<span class="text-sm font-semibold text-secondary">Owner</span>
				<nuxt-link
					v-if="result.owner"
					class="flex w-fit items-center gap-2 font-semibold text-contrast hover:underline"
					target="_blank"
					:to="`/user/${encodeURIComponent(result.owner.username)}`"
				>
					<Avatar :src="result.owner.avatar_url" alt="" size="32px" circle />
					{{ result.owner.username }}
					<span class="font-mono text-sm font-normal text-secondary">{{ result.owner.id }}</span>
				</nuxt-link>
				<span v-else class="text-secondary">
					Unknown user <span class="font-mono">{{ result.pat.user_id }}</span>
				</span>
			</div>

			<div class="grid gap-3 sm:grid-cols-3">
				<div v-for="date in dates" :key="date.label" class="flex flex-col gap-1">
					<span class="text-sm font-semibold text-secondary">{{ date.label }}</span>
					<span
						v-if="date.value"
						v-tooltip="formatDateTime(date.value)"
						class="w-fit text-contrast"
					>
						{{ formatRelativeTime(date.value) }}
					</span>
					<span v-else class="text-secondary">Never</span>
				</div>
			</div>

			<div class="flex flex-col gap-1">
				<span class="text-sm font-semibold text-secondary">Scopes ({{ scopes.length }})</span>
				<span v-if="scopes.length === 0" class="text-secondary">No scopes</span>
				<div v-else class="grid gap-1 sm:grid-cols-2">
					<div v-for="scope in scopes" :key="scope.id" class="flex items-center gap-1">
						<CheckIcon class="size-5 shrink-0 text-green" />
						<span
							v-tooltip="scope.id"
							:class="{
								'text-orange': scope.accent === 'moderation',
								'text-red': scope.accent === 'admin',
							}"
						>
							{{ scope.text }}
						</span>
					</div>
				</div>
			</div>
		</div>
	</div>
</template>

<script setup lang="ts">
import { getApiErrorMessage, type Labrinth } from '@modrinth/api-client'
import { CheckIcon, KeyIcon, SearchIcon, TrashIcon } from '@modrinth/assets'
import {
	Admonition,
	Avatar,
	Button,
	ConfirmModal,
	formatRelativeTime as formatRelativeTimeWith,
	injectModrinthClient,
	injectNotificationManager,
	Input,
} from '@modrinth/ui'
import { useMutation } from '@tanstack/vue-query'

import { decodeScopes, getEnglishScopeDescription, scopeAccent } from '~/composables/auth/scopes.ts'

const client = injectModrinthClient()
const { addNotification } = injectNotificationManager()
const relativeTimeFormatter = new Intl.RelativeTimeFormat('en-US', { numeric: 'auto' })
const dateTimeFormatter = new Intl.DateTimeFormat('en-US', {
	timeStyle: 'short',
	dateStyle: 'long',
})
const formatRelativeTime = (value: string) => formatRelativeTimeWith(value, relativeTimeFormatter)
const formatDateTime = (value: string) => dateTimeFormatter.format(new Date(value))

const token = ref('')
const result = ref<Labrinth.Pats.Internal.PatLookup | null>(null)
const lookupError = ref('')
const revokeModal = ref<InstanceType<typeof ConfirmModal>>()

const { mutate: lookupPat, isPending: isLookingUp } = useMutation({
	mutationFn: (value: string) => client.labrinth.moderation_internal.lookupPat(value),
	onMutate: () => {
		result.value = null
		lookupError.value = ''
	},
	onSuccess: (data) => {
		result.value = data
	},
	onError: (error) => {
		lookupError.value = getApiErrorMessage(error, 'Failed to look up token.')
	},
})

const { mutate: revokePat, isPending: isRevoking } = useMutation({
	mutationFn: (patId: string) => client.labrinth.moderation_internal.revokePat(patId),
	onSuccess: () => {
		addNotification({
			title: 'Token revoked',
			text: `${result.value?.pat.name ?? 'The token'} has been revoked.`,
			type: 'success',
		})
		result.value = null
		token.value = ''
	},
	onError: (error) => {
		addNotification({
			title: 'Failed to revoke token',
			text: getApiErrorMessage(error, 'Failed to revoke token.'),
			type: 'error',
		})
	},
})

function lookup(value = token.value) {
	const trimmed = value.trim()
	if (!trimmed || isLookingUp.value) return
	lookupPat(trimmed)
}

function onPaste(event: ClipboardEvent) {
	const pasted = event.clipboardData?.getData('text')
	if (!pasted) return
	event.preventDefault()
	token.value = pasted.trim()
	lookup()
}

function revoke() {
	if (result.value) revokePat(result.value.pat.id)
}

const isExpired = computed(() => !!result.value && new Date(result.value.pat.expires) <= new Date())

const dates = computed(() =>
	result.value
		? [
				{ label: 'Created', value: result.value.pat.created },
				{ label: 'Expires', value: result.value.pat.expires },
				{ label: 'Last used', value: result.value.pat.last_used },
			]
		: [],
)

const scopes = computed(() => {
	if (!result.value) return []
	return decodeScopes(BigInt(result.value.pat.scopes)).map((scope) => ({
		id: scope,
		text: getEnglishScopeDescription(scope),
		accent: scopeAccent(scope),
	}))
})
</script>
