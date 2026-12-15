<script setup lang="ts">
import type { Labrinth } from '@modrinth/api-client'
import { CheckIcon } from '@modrinth/assets'
import {
	Admonition,
	commonProjectSettingsMessages,
	defineMessages,
	EnvironmentSelector,
	injectModrinthClient,
	injectNotificationManager,
	injectProjectPageContext,
	UnsavedChangesPopup,
	useSavable,
	useVIntl,
} from '@modrinth/ui'
import { computed } from 'vue'

const { formatMessage } = useVIntl()

const props = withDefaults(
	defineProps<{
		showFloatingSave?: boolean
		bulkEnvironment?: Labrinth.Projects.v3.Environment
	}>(),
	{
		showFloatingSave: true,
	},
)

const { currentMember, projectV2, projectV3, invalidate, refreshProjectValidation } =
	injectProjectPageContext()
const { handleError } = injectNotificationManager()
const client = injectModrinthClient()

const supportsEnvironment = computed(() =>
	(projectV3.value?.project_types ?? []).some((type) => ['mod', 'modpack'].includes(type)),
)

const needsToVerify = computed(
	() =>
		projectV3.value?.side_types_migration_review_status === 'pending' &&
		(projectV3.value?.environment?.length ?? 0) > 0 &&
		projectV3.value?.environment?.[0] !== 'unknown' &&
		supportsEnvironment.value,
)

const hasPermission = computed(() => {
	const EDIT_DETAILS = 1 << 2
	return ((currentMember.value?.permissions ?? 0) & EDIT_DETAILS) === EDIT_DETAILS
})

function getInitialEnv() {
	const env = projectV3.value?.environment
	return env?.length === 1 ? env[0] : undefined
}

const {
	saved,
	current,
	saving,
	reset,
	save: saveChanges,
	hasChanges,
} = useSavable(
	() => ({
		environment: getInitialEnv(),
		side_types_migration_review_status: projectV3.value?.side_types_migration_review_status,
	}),
	async ({ environment }) => {
		await client.labrinth.projects_v3.edit(projectV2.value.id, {
			environment: environment ?? current.value.environment,
			side_types_migration_review_status: 'reviewed',
		})
		await invalidate()
		await refreshProjectValidation()
		reset()
	},
)
// Set current to reviewed, which will trigger unsaved changes popup.
// It should not be possible to save without reviewing it.
if (props.bulkEnvironment) {
	current.value.environment = props.bulkEnvironment
}
const originalEnv = current.value.environment
if (originalEnv && originalEnv !== 'unknown') {
	current.value.side_types_migration_review_status = 'reviewed'
}

const canReset = computed(() => !needsToVerify.value)
const canSave = computed(
	() =>
		supportsEnvironment.value &&
		hasPermission.value &&
		!!current.value.environment &&
		current.value.environment !== 'unknown' &&
		(!!props.bulkEnvironment || (projectV3.value?.environment?.length ?? 0) <= 1),
)

async function save() {
	if (!canSave.value || !hasChanges.value || saving.value) return false
	try {
		await saveChanges()
		return true
	} catch (err) {
		handleError(err as Error)
		return false
	}
}

defineExpose({
	hasChanges,
	saving,
	canReset,
	canSave,
	needsToVerify,
	reset,
	save,
})

const messages = defineMessages({
	bulkEnvironmentTitle: {
		id: 'project.settings.environment.bulk.title',
		defaultMessage: 'Apply environment to all versions',
	},
	bulkEnvironmentDescription: {
		id: 'project.settings.environment.bulk.description',
		defaultMessage: 'This will replace the environment on every version of this project.',
	},
	verifyButton: {
		id: 'project.settings.environment.verification.verify-button',
		defaultMessage: 'Verify',
	},
	verifyLabel: {
		id: 'project.settings.environment.verification.verify-text',
		defaultMessage: `Verify that this project's environment is set correctly.`,
	},
	wrongProjectTypeTitle: {
		id: 'project.settings.environment.notice.wrong-project-type.title',
		defaultMessage: `This project type does not support environment metadata`,
	},
	wrongProjectTypeDescription: {
		id: 'project.settings.environment.notice.wrong-project-type.description',
		defaultMessage: `Only mod or modpack projects can have environment metadata.`,
	},
	missingEnvTitle: {
		id: 'project.settings.environment.notice.missing-env.title',
		defaultMessage: `Please select an environment for your project`,
	},
	missingEnvDescription: {
		id: 'project.settings.environment.notice.missing-env.description',
		defaultMessage: `Your project is missing environment metadata, please select the appropriate option below.`,
	},
	multipleEnvironmentsTitle: {
		id: 'project.settings.environment.notice.multiple-environments.title',
		defaultMessage: 'Your project has multiple environments',
	},
	multipleEnvironmentsDescription: {
		id: 'project.settings.environment.notice.multiple-environments.description',
		defaultMessage:
			"Different versions of your project have different environments selected, so you can't edit them globally at this time.",
	},
	reviewOptionsTitle: {
		id: 'project.settings.environment.notice.review-options.title',
		defaultMessage: 'Please review the options below',
	},
	reviewOptionsDescription: {
		id: 'project.settings.environment.notice.review-options.description',
		defaultMessage:
			"We've just overhauled the Environments system on Modrinth and new options are now available. Please ensure the correct option is selected below and then click 'Verify' when you're done!",
	},
})
</script>
<template>
	<div>
		<Admonition
			v-if="!supportsEnvironment"
			type="critical"
			:header="formatMessage(messages.wrongProjectTypeTitle)"
			:body="formatMessage(messages.wrongProjectTypeDescription)"
			class="mb-3 shadow-none"
		/>
		<template v-else>
			<Admonition
				v-if="!hasPermission"
				type="critical"
				:header="formatMessage(commonProjectSettingsMessages.noPermissionTitle)"
				:body="formatMessage(commonProjectSettingsMessages.noPermissionDescription)"
				class="mb-3 shadow-none"
			/>
			<Admonition
				v-else-if="props.bulkEnvironment"
				type="warning"
				:header="formatMessage(messages.bulkEnvironmentTitle)"
				:body="formatMessage(messages.bulkEnvironmentDescription)"
				class="mb-3 shadow-none"
			/>
			<Admonition
				v-else-if="
					!projectV3?.environment ||
					projectV3.environment.length === 0 ||
					(projectV3.environment.length === 1 && projectV3.environment[0] === 'unknown')
				"
				type="critical"
				:header="formatMessage(messages.missingEnvTitle)"
				:body="formatMessage(messages.missingEnvDescription)"
				class="mb-3 shadow-none"
			/>
			<Admonition
				v-else-if="(projectV3?.environment?.length ?? 0) > 1"
				type="info"
				:header="formatMessage(messages.multipleEnvironmentsTitle)"
				:body="formatMessage(messages.multipleEnvironmentsDescription)"
				class="mb-3 shadow-none"
			/>
			<Admonition
				v-else-if="needsToVerify"
				type="warning"
				:header="formatMessage(messages.reviewOptionsTitle)"
				:body="formatMessage(messages.reviewOptionsDescription)"
				class="mb-3 shadow-none"
			/>
			<EnvironmentSelector
				v-model="current.environment"
				:disabled="
					!hasPermission ||
					saving ||
					(!props.bulkEnvironment && (projectV3?.environment?.length ?? 0) > 1)
				"
			/>
		</template>
		<UnsavedChangesPopup
			v-if="props.showFloatingSave && canSave"
			:original="saved"
			:modified="current"
			:saving="saving"
			:can-reset="canReset"
			:text="needsToVerify ? messages.verifyLabel : undefined"
			:save-label="needsToVerify ? messages.verifyButton : undefined"
			:save-icon="needsToVerify ? CheckIcon : undefined"
			@reset="reset"
			@save="save"
		/>
	</div>
</template>
