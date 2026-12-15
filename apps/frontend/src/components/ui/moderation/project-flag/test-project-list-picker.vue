<template>
	<div class="flex items-center gap-1">
		<Combobox
			:model-value="selectedListName"
			:options="listOptions"
			:disabled="controlsDisabled"
			class="min-w-0 flex-1"
			placeholder="Project list"
			trigger-size="sm"
			dropdown-min-width="12rem"
			@update:model-value="selectList"
		/>
		<IconButton
			v-tooltip="'Edit project list'"
			class="shrink-0"
			label="Edit project list"
			aria-haspopup="dialog"
			size="sm"
			:circular="false"
			:disabled="controlsDisabled || !selectedListName"
			@click="openListEditor(selectedListName)"
		>
			<EditIcon aria-hidden="true" />
		</IconButton>
		<IconButton
			v-tooltip="'New project list'"
			class="shrink-0"
			label="New project list"
			aria-haspopup="dialog"
			size="sm"
			:circular="false"
			:disabled="controlsDisabled"
			@click="openListEditor()"
		>
			<PlusIcon aria-hidden="true" />
		</IconButton>
	</div>
	<p v-if="loadError || selectionError" role="alert" class="m-0 mt-2 text-sm text-red">
		{{ loadError || selectionError }}
		<Button v-if="loadError" size="sm" @click="reload()">Try again</Button>
	</p>
	<p v-else-if="!savedLists" role="status" class="m-0 mt-2 text-sm text-secondary">
		Loading project lists…
	</p>
	<NewModal
		ref="listModal"
		:header="editingListName ? 'Edit project list' : 'New project list'"
		width="100%"
		max-width="36rem"
		:initial-focus="() => listForm?.querySelector('input') ?? null"
		:disable-close="saving"
	>
		<form :id="listFormId" ref="listForm" class="flex flex-col gap-4" @submit.prevent="saveList">
			<div class="flex flex-col gap-2">
				<label :for="listNameId" class="text-sm font-medium text-contrast">List name</label>
				<Input
					:id="listNameId"
					v-model="draftListName"
					:disabled="controlsDisabled"
					autocomplete="off"
					@input="listError = ''"
				/>
			</div>
			<div class="flex flex-col gap-2">
				<span class="text-sm font-medium text-contrast">
					Projects ({{ draftProjectIds.length }})
				</span>
				<Combobox
					:options="addOptions"
					:search-value="searchInput"
					:no-options-message="
						isSearching
							? 'Searching…'
							: searchError
								? 'Could not search projects'
								: 'No projects found'
					"
					:sync-with-selection="false"
					:show-chevron="false"
					:disabled="controlsDisabled"
					:min-search-length-to-open="1"
					:search-input-attrs="{
						'aria-label': 'Add test projects',
						class: '[&::-webkit-search-cancel-button]:hidden',
					}"
					searchable
					disable-search-filter
					search-placeholder="Project name, id or slug"
					search-type="search"
					search-name="flag-rule-add-test-projects"
					search-autocomplete="off"
					:search-spellcheck="false"
					@search-input="searchInput = $event"
					@select="addFromOption"
				/>
				<ul
					v-if="draftProjectIds.length"
					class="m-0 max-h-40 list-none overflow-y-auto rounded-xl bg-surface-3 p-1"
				>
					<li
						v-for="id in draftProjectIds"
						:key="id"
						class="flex items-center gap-2 px-2 py-1 text-sm"
					>
						<Avatar :src="draftProjects.get(id)?.icon_url ?? undefined" size="1.5rem" no-shadow />
						<span class="min-w-0 flex-1 truncate">{{ draftProjects.get(id)?.title ?? id }}</span>
						<IconButton
							v-tooltip="'Remove project'"
							:label="`Remove ${draftProjects.get(id)?.title ?? id}`"
							:disabled="controlsDisabled"
							type="quiet"
							size="xs"
							@click="removeDraftProject(id)"
						>
							<TrashIcon aria-hidden="true" />
						</IconButton>
					</li>
				</ul>
				<div
					v-if="draftProjectIds.length"
					class="min-w-0 rounded-xl border border-solid border-surface-5 bg-surface-3 p-2"
				>
					<div class="flex items-center justify-between gap-2">
						<span class="text-sm text-secondary">Project IDs</span>
						<CopyCode type="button" :text="draftProjectIdsText" display-text="Copy IDs" />
					</div>
					<pre
						class="m-0 mt-2 max-h-24 overflow-auto whitespace-pre-wrap break-words font-mono text-xs"
						tabindex="0"
						aria-label="Project IDs"
						v-text="draftProjectIdsText"
					/>
				</div>
			</div>
			<div class="flex flex-col gap-2">
				<label :for="importInputId" class="text-sm text-secondary">
					Add comma-separated project IDs
				</label>
				<Textarea
					:id="importInputId"
					v-model="importInput"
					:rows="5"
					:spellcheck="false"
					:disabled="controlsDisabled"
					:error="Boolean(importError)"
					:aria-describedby="importError ? importErrorId : undefined"
					@input="importError = ''"
				/>
				<p v-if="importError" :id="importErrorId" role="alert" class="m-0 text-sm text-red">
					{{ importError }}
				</p>
				<Button
					class="self-start"
					:disabled="controlsDisabled || !importInput.trim()"
					@click="addImportedIds"
				>
					Add IDs
				</Button>
			</div>
			<p v-if="listError" role="alert" class="m-0 text-sm text-red">{{ listError }}</p>
		</form>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button :disabled="saving" @click="listModal?.hide()">Cancel</Button>
				<Button
					native-type="submit"
					:form="listFormId"
					type="colored"
					color="brand"
					:disabled="controlsDisabled || !draftListName.trim()"
					:loading="saving"
				>
					Save list
				</Button>
			</div>
		</template>
	</NewModal>
</template>

<script setup lang="ts">
import { EditIcon, PlusIcon, TrashIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	type ComboboxOption,
	CopyCode,
	IconButton,
	injectModrinthClient,
	Input,
	NewModal,
	Textarea,
} from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { refDebounced } from '@vueuse/core'
import { computed, nextTick, ref, useId, useTemplateRef } from 'vue'

import { isProjectId, normalizeProjectId, testProjectDetailsOptions } from './test-projects'
import type { useTestProjectIds } from './use-test-project-ids'

const props = defineProps<{
	projectLists: ReturnType<typeof useTestProjectIds>
	disabled?: boolean
}>()
const { busy, loadError, reload, savedLists, selectedListName } = props.projectLists
const controlsDisabled = computed(() => props.disabled || busy.value || !!loadError.value)
const selectionError = ref('')
const saving = ref(false)
const listOptions = computed(() =>
	(savedLists.value?.listNames ?? []).map((name) => ({ label: name, value: name })),
)
const client = injectModrinthClient()

async function selectList(name: string) {
	if (controlsDisabled.value) return
	selectionError.value = ''
	try {
		await props.projectLists.selectList(name)
	} catch {
		selectionError.value = 'Could not select that project list.'
	}
}

const searchInput = ref('')
const query = refDebounced(
	computed(() => searchInput.value.trim()),
	250,
)
const listModal = useTemplateRef<InstanceType<typeof NewModal>>('listModal')
const listForm = useTemplateRef<HTMLFormElement>('listForm')
const listFormId = useId()
const listNameId = `${listFormId}-name`
const importInputId = `${listFormId}-ids`
const importErrorId = `${listFormId}-error`
const editingListName = ref('')
const draftListName = ref('')
const draftProjectIds = ref<string[]>([])
const draftProjectIdsText = computed(() => draftProjectIds.value.join(', '))
const listError = ref('')
const importInput = ref('')
const importError = ref('')

const { data: draftProjectDetails } = useQuery(
	computed(() => ({
		...testProjectDetailsOptions(client, draftProjectIds.value),
		placeholderData: (previous) => previous,
	})),
)
const draftProjects = computed(
	() => new Map(draftProjectDetails.value?.map((project) => [project.id, project])),
)
const {
	data: search,
	isPending: searchPending,
	isError: searchError,
} = useQuery(
	computed(() => ({
		queryKey: ['moderation', 'project-flag', 'test-project-search', query.value] as const,
		queryFn: async ({ queryKey: [, , , term] }) => {
			const [search, exact] = await Promise.all([
				client.labrinth.projects_v2.search({ query: term, limit: 10 }),
				/^[\w-]+$/.test(term)
					? client.labrinth.projects_v2.get(term).catch(() => undefined)
					: undefined,
			])
			return { hits: search.hits, exact }
		},
		enabled: Boolean(query.value),
		staleTime: 30_000,
	})),
)

const isSearching = computed(() => {
	const term = searchInput.value.trim()
	return Boolean(term) && (term !== query.value || searchPending.value)
})

const addOptions = computed<ComboboxOption<string>[]>(() => {
	const term = searchInput.value.trim()
	if (!term || isSearching.value) return []
	const options = new Map<string, ComboboxOption<string>>()
	const exact = search.value?.exact
	if (exact) options.set(exact.id, { label: exact.title, subLabel: exact.slug, value: exact.id })
	for (const hit of search.value?.hits ?? []) {
		if (!options.has(hit.project_id))
			options.set(hit.project_id, { label: hit.title, subLabel: hit.slug, value: hit.project_id })
	}
	for (const id of draftProjectIds.value) options.delete(id)
	const id = normalizeProjectId(term)
	if (isProjectId(id) && !exact && !options.has(id) && !draftProjectIds.value.includes(id)) {
		options.set(id, { label: `Add ID ${id}`, value: id })
	}
	return [...options.values()]
})

function openListEditor(name = '') {
	editingListName.value = name
	draftListName.value = name
	draftProjectIds.value = name ? [...(savedLists.value?.lists[name] ?? [])] : []
	listError.value = ''
	importInput.value = ''
	importError.value = ''
	searchInput.value = ''
	listModal.value?.show()
}

function addDraftProjects(ids: string[]) {
	draftProjectIds.value = [...new Set([...draftProjectIds.value, ...ids])]
}

function addFromOption(option: ComboboxOption<string>) {
	if (controlsDisabled.value || !option.value) return
	addDraftProjects([option.value])
	searchInput.value = ''
}

function removeDraftProject(id: string) {
	draftProjectIds.value = draftProjectIds.value.filter((entry) => entry !== id)
	listError.value = ''
	importError.value = ''
}

function addImportedIds() {
	if (controlsDisabled.value) return false
	if (!importInput.value.trim()) return true
	const ids = importInput.value.split(',').map(normalizeProjectId)
	if (!ids.every(isProjectId)) {
		importError.value = 'Enter valid project IDs separated by commas.'
		return false
	}
	addDraftProjects(ids)
	importError.value = ''
	importInput.value = ''
	return true
}

async function saveList() {
	const name = draftListName.value.trim()
	if (controlsDisabled.value || !name || !addImportedIds()) return

	saving.value = true
	listError.value = ''
	try {
		await props.projectLists.saveList(editingListName.value, name, [...draftProjectIds.value])
	} catch (error) {
		listError.value = error instanceof Error ? error.message : 'Could not save the project list.'
		return
	} finally {
		saving.value = false
	}
	await nextTick()
	listModal.value?.hide()
}
</script>
