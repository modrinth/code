<template>
	<div class="flex flex-col">
		<ConfirmModal
			ref="modal_confirm"
			:title="formatMessage(messages.deleteConfirmTitle)"
			:description="formatMessage(messages.deleteConfirmDescription)"
			:proceed-label="formatMessage(messages.deleteConfirmButton)"
			@proceed="removeApp(editingId)"
		/>
		<NewModal ref="appModal" :header="formatMessage(messages.modalHeader)" width="40rem" scrollable>
			<div class="flex flex-col">
				<label for="app-name" class="m-0 mb-2 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.nameLabel) }}
				</label>
				<Input
					id="app-name"
					v-model="name"
					:maxlength="2048"
					autocomplete="off"
					:placeholder="formatMessage(messages.namePlaceholder)"
				/>
				<label
					v-if="editingId"
					for="app-icon"
					class="mb-2 mt-4 text-lg font-semibold text-contrast"
				>
					{{ formatMessage(messages.iconLabel) }}
				</label>
				<div v-if="editingId" class="icon-submission">
					<Avatar size="md" :src="icon" />
					<FileButton
						:disabled="!globals?.max_oauth_client_icon_size"
						:max-size="globals?.max_oauth_client_icon_size"
						class="button-like"
						:prompt="formatMessage(messages.uploadIcon)"
						accept="image/png,image/jpeg,image/gif,image/webp"
						@change="onImageSelection"
					>
						<UploadIcon />
					</FileButton>
				</div>
				<label v-if="editingId" for="app-url" class="mb-2 mt-4 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.urlLabel) }}
				</label>
				<Input
					v-if="editingId"
					id="app-url"
					v-model="url"
					:maxlength="255"
					type="url"
					autocomplete="off"
					:placeholder="formatMessage(messages.urlPlaceholder)"
				/>
				<label
					v-if="editingId"
					for="app-description"
					class="mb-2 mt-4 text-lg font-semibold text-contrast"
				>
					{{ formatMessage(messages.descriptionLabel) }}
				</label>
				<Textarea
					v-if="editingId"
					id="app-description"
					v-model="description"
					:maxlength="255"
					autocomplete="off"
					:placeholder="formatMessage(messages.descriptionPlaceholder)"
					input-class="h-24 resize-y"
				/>
				<label for="app-scopes" class="mb-2 mt-4 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.scopesLabel) }}
				</label>
				<div id="app-scopes" class="scope-items grid grid-cols-1 gap-6 min-[600px]:grid-cols-2">
					<div v-for="category in scopeCategories" :key="category.name" class="flex flex-col gap-2">
						<h4 class="m-0 text-base font-medium text-primary">
							{{ category.name }}
						</h4>
						<div class="flex flex-col gap-2">
							<Checkbox
								v-for="scope in category.scopes"
								:key="scope"
								:label="scopesToLabels(getScopeValue(scope)).join(', ')"
								:model-value="hasScope(scopesVal, scope)"
								@update:model-value="() => (scopesVal = toggleScope(scopesVal, scope))"
							/>
						</div>
					</div>
				</div>
				<label for="app-redirect-uris" class="mb-2 mt-4 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.redirectUrisLabel) }}
				</label>
				<div class="uri-input-list">
					<div v-for="(_, index) in redirectUris" :key="index">
						<div class="input-group url-input-group-fixes">
							<Input
								v-model="redirectUris[index]"
								:maxlength="2048"
								type="url"
								class="w-80"
								autocomplete="off"
								:placeholder="formatMessage(messages.redirectUriPlaceholder)"
							/>
							<IconButton
								v-if="index !== 0"
								:label="formatMessage(commonMessages.deleteLabel)"
								@click="() => redirectUris.splice(index, 1)"
							>
								<TrashIcon />
							</IconButton>
							<Button
								v-if="index === 0"
								type="colored"
								color="brand"
								@click="() => redirectUris.push('')"
							>
								<PlusIcon /> {{ formatMessage(messages.addMore) }}
							</Button>
						</div>
					</div>
					<div v-if="redirectUris.length <= 0">
						<Button type="colored" color="brand" @click="() => redirectUris.push('')">
							<PlusIcon /> {{ formatMessage(messages.addRedirectUri) }}
						</Button>
					</div>
				</div>
			</div>

			<template #actions>
				<div class="flex justify-end gap-2 p-2">
					<Button @click="$refs.appModal.hide()">
						<XIcon />
						{{ formatMessage(commonMessages.cancelButton) }}
					</Button>
					<Button
						v-if="editingId"
						type="colored"
						color="brand"
						:disabled="!canSubmit"
						@click="editApp"
					>
						<SaveIcon />
						{{ formatMessage(commonMessages.saveChangesButton) }}
					</Button>
					<Button v-else type="colored" color="brand" :disabled="!canSubmit" @click="createApp">
						<PlusIcon />
						{{ formatMessage(messages.createApp) }}
					</Button>
				</div>
			</template>
		</NewModal>

		<div class="flex flex-wrap items-center justify-between gap-3">
			<h2 class="m-0 text-2xl font-semibold">
				{{ formatMessage(commonSettingsMessages.applications) }}
			</h2>
			<Button type="colored" color="brand" @click="openCreateApp">
				<PlusIcon />
				{{ formatMessage(messages.newApplication) }}
			</Button>
		</div>
		<p class="mb-4 mt-2 leading-tight">
			<IntlFormatted :message-id="messages.descriptionIntro">
				<template #docs-link="{ children }">
					<a class="text-link" href="https://docs.modrinth.com">
						<component :is="() => normalizeChildren(children)" />
					</a>
				</template>
			</IntlFormatted>
		</p>
		<template v-if="isLoading">
			<div class="flex flex-col gap-3">
				<div
					v-for="i in 2"
					:key="`application-skeleton-${i}`"
					class="overflow-hidden rounded-2xl border border-solid border-surface-4 bg-surface-3"
				>
					<div
						class="flex flex-wrap items-center gap-3 border-0 border-b border-solid border-surface-4 p-4"
					>
						<div class="size-12 shrink-0 animate-pulse rounded-xl bg-surface-4" />
						<div class="flex min-w-0 flex-1 flex-col gap-2">
							<div class="h-4 w-36 animate-pulse rounded-lg bg-surface-4" />
							<div class="h-3 w-48 animate-pulse rounded-lg bg-surface-4" />
						</div>
						<div class="flex gap-2">
							<div class="h-9 w-20 animate-pulse rounded-xl bg-surface-4" />
							<div class="h-9 w-24 animate-pulse rounded-xl bg-surface-4" />
						</div>
					</div>
					<div class="bg-surface-2 p-4">
						<div class="mb-3 h-3 w-24 animate-pulse rounded-lg bg-surface-3" />
						<div class="mb-4 h-8 w-56 max-w-full animate-pulse rounded-lg bg-surface-3" />
						<div class="mb-3 h-3 w-28 animate-pulse rounded-lg bg-surface-3" />
						<div class="grid gap-2 sm:grid-cols-2">
							<div
								v-for="j in 4"
								:key="`application-skeleton-${i}-scope-${j}`"
								class="h-4 w-full animate-pulse rounded-lg bg-surface-3"
							/>
						</div>
					</div>
				</div>
			</div>
		</template>
		<EmptyState
			v-else-if="!usersApps?.length"
			:icon="AppWindowIcon"
			:heading="formatMessage(messages.emptyStateHeading)"
			:description="formatMessage(messages.emptyStateDescription)"
		/>
		<div v-else class="flex flex-col gap-3">
			<div
				v-for="app in usersApps"
				:key="app.id"
				class="rounded-2xl border border-solid border-surface-4 bg-surface-3"
			>
				<div
					class="flex flex-wrap items-start justify-between gap-3 border-0 border-b border-solid border-surface-4 p-4"
				>
					<div class="flex min-w-0 flex-1 items-center gap-3">
						<Avatar :src="app.icon_url" :raw-src="app.raw_icon_url" size="48px" no-shadow />
						<div class="flex min-w-0 flex-col gap-0.5">
							<h2 class="m-0 break-words text-base font-semibold">{{ app.name }}</h2>
							<PageHeaderMetadata>
								<PageHeaderMetadataItem :tooltip="formatDateTime(app.created)">
									{{
										formatMessage(messages.createdOn, {
											date: formatDate(new Date(app.created)),
										})
									}}
								</PageHeaderMetadataItem>
								<PageHeaderMetadataItem v-if="app.url">
									<a
										class="max-w-64 truncate text-link hover:underline"
										:href="app.url"
										target="_blank"
										rel="noopener noreferrer"
									>
										{{ app.url }}
									</a>
								</PageHeaderMetadataItem>
							</PageHeaderMetadata>
						</div>
					</div>
					<div class="flex shrink-0 flex-wrap gap-2">
						<Button @click="openEditApp(app)">
							<EditIcon />
							{{ formatMessage(commonMessages.editButton) }}
						</Button>
						<Button type="colored" color="red" @click="confirmDeleteApp(app.id)">
							<TrashIcon />
							{{ formatMessage(messages.delete) }}
						</Button>
					</div>
				</div>
				<div class="flex flex-col gap-4 rounded-b-2xl bg-surface-2 p-4">
					<div v-if="app.description">
						<label :for="`app-about-${app.id}`" class="mb-1 flex font-semibold text-contrast">
							{{ formatMessage(messages.aboutLabel) }}
						</label>
						<div :id="`app-about-${app.id}`">{{ app.description }}</div>
					</div>
					<div>
						<label :for="`app-client-id-${app.id}`" class="mb-1 flex font-semibold text-contrast">
							{{ formatMessage(messages.clientId) }}
						</label>
						<div :id="`app-client-id-${app.id}`" class="max-w-full overflow-x-auto">
							<CopyCode :text="app.id" />
						</div>
					</div>
					<div v-if="clientCreatedInState(app.id)">
						<label
							:for="`app-client-secret-${app.id}`"
							class="mb-1 flex font-semibold text-contrast"
						>
							{{ formatMessage(messages.clientSecret) }}
						</label>
						<div :id="`app-client-secret-${app.id}`" class="max-w-full overflow-x-auto">
							<CopyCode :text="clientCreatedInState(app.id)?.client_secret" />
						</div>
						<p class="mb-0 mt-2 text-sm text-orange">
							{{ formatMessage(messages.secretDisclaimer) }}
						</p>
					</div>
					<div>
						<label :for="`app-scopes-${app.id}`" class="mb-1 flex font-semibold text-contrast">
							{{ formatMessage(commonMessages.scopesLabel) }}
						</label>
						<p
							v-if="appScopes(app).length === 0"
							:id="`app-scopes-${app.id}`"
							class="m-0 text-secondary"
						>
							{{ formatMessage(messages.noScopes) }}
						</p>
						<div v-else :id="`app-scopes-${app.id}`" class="grid gap-1 sm:grid-cols-2">
							<div
								v-for="(scope, index) in appScopes(app)"
								:key="`${app.id}-scope-${index}`"
								class="flex items-center gap-1"
							>
								<CheckIcon class="size-5 shrink-0 text-green" />
								{{ scope }}
							</div>
						</div>
					</div>
				</div>
			</div>
		</div>
	</div>
</template>
<script setup>
import { getApiErrorMessage } from '@modrinth/api-client'
import {
	AppWindowIcon,
	CheckIcon,
	EditIcon,
	PlusIcon,
	SaveIcon,
	TrashIcon,
	UploadIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Avatar,
	Button,
	Checkbox,
	commonMessages,
	commonSettingsMessages,
	ConfirmModal,
	CopyCode,
	defineMessages,
	EmptyState,
	FileButton,
	IconButton,
	injectModrinthClient,
	injectNotificationManager,
	Input,
	IntlFormatted,
	NewModal,
	normalizeChildren,
	PageHeaderMetadata,
	PageHeaderMetadataItem,
	Textarea,
	useFormatDateTime,
	useGlobals,
	useVIntl,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'

import {
	getScopeValue,
	hasScope,
	scopeCategoryMessages,
	scopeList,
	toggleScope,
	useScopes,
} from '~/composables/auth/scopes.ts'
import { ensurePrivileged, isReauthCancelled, runPrivileged } from '~/composables/reauth.ts'

const { data: globals } = useGlobals()

const client = injectModrinthClient()
const { addNotification } = injectNotificationManager()
const { formatMessage } = useVIntl()
const formatDate = useFormatDateTime()
const formatDateTime = useFormatDateTime({
	timeStyle: 'short',
	dateStyle: 'long',
})

definePageMeta({
	middleware: 'auth',
})

const messages = defineMessages({
	headTitle: {
		id: 'settings.applications.head-title',
		defaultMessage: 'Applications',
	},
	modalHeader: {
		id: 'settings.applications.modal.header',
		defaultMessage: 'Application information',
	},
	deleteConfirmTitle: {
		id: 'settings.applications.delete.confirm.title',
		defaultMessage: 'Are you sure you want to delete this application?',
	},
	deleteConfirmDescription: {
		id: 'settings.applications.delete.confirm.description',
		defaultMessage:
			'This will permanently delete this application and revoke all access tokens. (forever!)',
	},
	deleteConfirmButton: {
		id: 'settings.applications.delete.confirm.button',
		defaultMessage: 'Delete this application',
	},
	nameLabel: {
		id: 'settings.applications.field.name',
		defaultMessage: 'Name',
	},
	namePlaceholder: {
		id: 'settings.applications.field.name.placeholder',
		defaultMessage: "Enter the application's name...",
	},
	iconLabel: {
		id: 'settings.applications.field.icon',
		defaultMessage: 'Icon',
	},
	uploadIcon: {
		id: 'settings.applications.button.upload-icon',
		defaultMessage: 'Upload icon',
	},
	urlLabel: {
		id: 'settings.applications.field.url',
		defaultMessage: 'URL',
	},
	urlPlaceholder: {
		id: 'settings.applications.field.url.placeholder',
		defaultMessage: 'https://example.com',
	},
	descriptionLabel: {
		id: 'settings.applications.field.description',
		defaultMessage: 'Description',
	},
	descriptionPlaceholder: {
		id: 'settings.applications.field.description.placeholder',
		defaultMessage: "Enter the application's description...",
	},
	scopesLabel: {
		id: 'settings.applications.field.scopes',
		defaultMessage: 'Scopes',
	},
	redirectUrisLabel: {
		id: 'settings.applications.field.redirect-uris',
		defaultMessage: 'Redirect URIs',
	},
	redirectUriPlaceholder: {
		id: 'settings.applications.field.redirect-uri.placeholder',
		defaultMessage: 'https://example.com/auth/callback',
	},
	addMore: {
		id: 'settings.applications.button.add-more',
		defaultMessage: 'Add more',
	},
	addRedirectUri: {
		id: 'settings.applications.button.add-redirect-uri',
		defaultMessage: 'Add a redirect URI',
	},
	createApp: {
		id: 'settings.applications.button.create',
		defaultMessage: 'Create app',
	},
	newApplication: {
		id: 'settings.applications.button.new',
		defaultMessage: 'New application',
	},
	descriptionIntro: {
		id: 'settings.applications.description.intro',
		defaultMessage:
			"Applications can be used to authenticate Modrinth's users with your products. For more information, see <docs-link>Modrinth's API documentation</docs-link>.",
	},
	aboutLabel: {
		id: 'settings.applications.about',
		defaultMessage: 'About',
	},
	clientId: {
		id: 'settings.applications.client-id',
		defaultMessage: 'Client ID',
	},
	clientSecret: {
		id: 'settings.applications.client-secret',
		defaultMessage: 'Client secret',
	},
	secretDisclaimer: {
		id: 'settings.applications.secret.disclaimer',
		defaultMessage: 'Save your secret now, it will be hidden after you leave this page!',
	},
	createdOn: {
		id: 'settings.applications.created-on',
		defaultMessage: 'Created on {date}',
	},
	delete: {
		id: 'settings.applications.button.delete',
		defaultMessage: 'Delete',
	},
	emptyStateHeading: {
		id: 'settings.applications.empty-state.heading',
		defaultMessage: 'No applications',
	},
	emptyStateDescription: {
		id: 'settings.applications.empty-state.description',
		defaultMessage: 'Applications you create will appear here.',
	},
	noScopes: {
		id: 'settings.applications.no-scopes',
		defaultMessage: 'No scopes',
	},
	iconUpdatedTitle: {
		id: 'settings.applications.notification.icon-updated.title',
		defaultMessage: 'Icon updated',
	},
	iconUpdatedDescription: {
		id: 'settings.applications.notification.icon-updated.description',
		defaultMessage: 'Your application icon has been updated.',
	},
})

useHead({
	title: () => `${formatMessage(messages.headTitle)} - Modrinth`,
})

const { scopesToLabels, scopesToDefinitions } = useScopes()

const scopeCategories = computed(() => {
	return [
		{
			name: formatMessage(scopeCategoryMessages.categoryUserAccount),
			scopes: scopeList.filter((s) => s.startsWith('USER_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryProjects),
			scopes: scopeList.filter((s) => s.startsWith('PROJECT_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryVersions),
			scopes: scopeList.filter((s) => s.startsWith('VERSION_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryCollections),
			scopes: scopeList.filter((s) => s.startsWith('COLLECTION_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryOrganizations),
			scopes: scopeList.filter((s) => s.startsWith('ORGANIZATION_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryReports),
			scopes: scopeList.filter((s) => s.startsWith('REPORT_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryThreads),
			scopes: scopeList.filter((s) => s.startsWith('THREAD_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryPats),
			scopes: scopeList.filter((s) => s.startsWith('PAT_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categorySessions),
			scopes: scopeList.filter((s) => s.startsWith('SESSION_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryNotifications),
			scopes: scopeList.filter((s) => s.startsWith('NOTIFICATION_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryPayouts),
			scopes: scopeList.filter((s) => s.startsWith('PAYOUTS_')),
		},
		{
			name: formatMessage(scopeCategoryMessages.categoryAnalytics),
			scopes: scopeList.filter(
				(s) => s.startsWith('ANALYTICS') || s.startsWith('PERFORM_ANALYTICS'),
			),
		},
	].filter((c) => c.scopes.length > 0)
})

const appModal = ref()
const modal_confirm = ref()

// Any apps created in the current state will be stored here
// Users can copy Client Secrets and such before the page reloads
const createdApps = ref([])

const editingId = ref(null)
const name = ref(null)
const icon = ref(null)
const scopesVal = ref(BigInt(0))
const redirectUris = ref([''])
const url = ref(null)
const description = ref(null)

const loading = ref(false)

const auth = await useAuth()

const {
	data: usersApps,
	isLoading,
	refetch: refresh,
} = useQuery({
	queryKey: computed(() => ['user', auth.value?.user?.id, 'oauth_apps']),
	queryFn: () => client.labrinth.oauth_internal.getUserApps(auth.value.user.id),
	enabled: computed(() => !!auth.value?.user?.id),
})

async function openCreateApp() {
	if (!(await ensurePrivileged())) return
	name.value = null
	icon.value = null
	scopesVal.value = BigInt(0)
	redirectUris.value = ['']
	url.value = null
	description.value = null
	editingId.value = null
	appModal.value.show()
}

function openEditApp(app) {
	setForm(app)
	appModal.value.show()
}

function confirmDeleteApp(id) {
	editingId.value = id
	modal_confirm.value.show()
}

function appScopes(app) {
	return scopesToDefinitions(BigInt(app.max_scopes || 0))
}

const setForm = (app) => {
	if (app?.id) {
		editingId.value = app.id
	} else {
		editingId.value = null
	}
	name.value = app?.name || ''
	icon.value = app?.icon_url || ''
	scopesVal.value = app?.max_scopes || BigInt(0)
	url.value = app?.url || ''
	description.value = app?.description || ''

	if (app?.redirect_uris) {
		redirectUris.value = app.redirect_uris.map((uri) => uri?.uri || uri)
	} else {
		redirectUris.value = ['']
	}
}

const canSubmit = computed(() => {
	// Make sure name, scopes, and return uri are at least filled in
	const filledIn =
		name.value && name.value !== '' && name.value?.length > 2 && redirectUris.value.length > 0
	// Make sure the redirect uris are either one empty string or all filled in with valid urls
	const oneValid = redirectUris.value.length === 1 && redirectUris.value[0] === ''
	let allValid
	try {
		allValid = redirectUris.value.every((uri) => {
			const url = new URL(uri)
			return !!url
		})
	} catch {
		allValid = false
	}
	return filledIn && (oneValid || allValid)
})

const clientCreatedInState = (id) => {
	return createdApps.value.find((app) => app.id === id)
}

async function onImageSelection(files) {
	if (!editingId.value) {
		throw new Error('No editing id')
	}

	if (files.length > 0) {
		const file = files[0]
		const extFromType = file.type.split('/')[1]

		await client.labrinth.oauth_internal.uploadAppIcon(editingId.value, file, extFromType)

		await refresh()

		const app = usersApps.value.find((app) => app.id === editingId.value)
		if (app) {
			setForm(app)
		}

		addNotification({
			title: formatMessage(messages.iconUpdatedTitle),
			text: formatMessage(messages.iconUpdatedDescription),
			type: 'success',
		})
	}
}

async function createApp() {
	startLoading()
	loading.value = true
	try {
		await runPrivileged(async () => {
			const createdAppInfo = await client.labrinth.oauth_internal.createApp({
				name: name.value,
				max_scopes: Number(scopesVal.value),
				redirect_uris: redirectUris.value,
			})

			createdApps.value.push(createdAppInfo)

			setForm(null)
			appModal.value.hide()

			await refresh()
		})
	} catch (err) {
		if (!isReauthCancelled(err)) {
			addNotification({
				title: formatMessage(commonMessages.errorNotificationTitle),
				text: getApiErrorMessage(err),
				type: 'error',
			})
		}
	}
	loading.value = false
	stopLoading()
}

async function editApp() {
	startLoading()
	loading.value = true
	try {
		if (!editingId.value) {
			throw new Error('No editing id')
		}

		// check if there's any difference between the current app and the one in the state
		const app = usersApps.value.find((app) => app.id === editingId.value)
		if (!app) {
			throw new Error('No app found')
		}

		if (
			app.name === name.value &&
			app.icon_url === icon.value &&
			app.max_scopes === scopesVal.value &&
			app.redirect_uris === redirectUris.value &&
			app.url === url.value &&
			app.description === description.value
		) {
			setForm(null)
			editingId.value = null
			appModal.value.hide()
			throw new Error('No changes detected')
		}

		const body = {
			name: name.value,
			max_scopes: Number(scopesVal.value),
			redirect_uris: redirectUris.value,
		}

		if (url.value && url.value?.length > 0) {
			body.url = url.value
		}

		if (description.value && description.value?.length > 0) {
			body.description = description.value
		}

		if (icon.value && icon.value?.length > 0) {
			body.icon_url = icon.value
		}

		await client.labrinth.oauth_internal.editApp(editingId.value, body)

		await refresh()
		setForm(null)
		editingId.value = null

		appModal.value.hide()
	} catch (err) {
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: getApiErrorMessage(err),
			type: 'error',
		})
	}
	loading.value = false
	stopLoading()
}

async function removeApp() {
	startLoading()
	try {
		if (!editingId.value) {
			throw new Error('No editing id')
		}
		await client.labrinth.oauth_internal.deleteApp(editingId.value)
		await refresh()
		editingId.value = null
	} catch (err) {
		addNotification({
			title: formatMessage(commonMessages.errorNotificationTitle),
			text: getApiErrorMessage(err),
			type: 'error',
		})
	}
	stopLoading()
}
</script>
<style lang="scss" scoped>
.uri-input-list {
	display: grid;
	row-gap: 0.5rem;
}
.url-input-group-fixes {
	width: 100%;

	input {
		width: 100% !important;
		flex-basis: 24rem !important;
	}
}

.scope-items :deep(.checkbox-outer) {
	white-space: nowrap !important;
	justify-content: flex-start !important;
}

.icon-submission {
	display: flex;
	flex-direction: row;
	align-items: center;
	gap: var(--gap-md);
}
</style>
