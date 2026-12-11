<script setup lang="ts">
import {
	CheckIcon,
	DropdownIcon,
	LogInIcon,
	MessagesSquareIcon,
	TextSearchIcon,
	WrenchIcon,
} from '@modrinth/assets'
import { Admonition, Button, ButtonLink, Collapsible, NewModal } from '@modrinth/ui'
import { computed, ref } from 'vue'

import { handleSevereError } from '@/composables/use-error.js'
import { login as login_flow, set_default_user } from '@/helpers/auth.js'
import { openExternalUrl } from '@/platform/external-links'
import { useCopyAsPaste } from '@/shared/composables/use-copy-as-paste'

import { type MinecraftAuthError, minecraftAuthErrors } from './minecraft-auth-errors'

const modal = ref<InstanceType<typeof NewModal>>()
const rawError = ref<string>('')
const matchedError = ref<MinecraftAuthError | null>(null)
const debugCollapsed = ref(true)
const copied = ref(false)
const copying = ref(false)
const copyAsPaste = useCopyAsPaste()
const loadingSignIn = ref(false)

function show(errorVal: { message?: string; code?: string }) {
	rawError.value = errorVal?.message ?? String(errorVal)

	matchedError.value = (errorVal?.code && minecraftAuthErrors[errorVal.code]) || null

	debugCollapsed.value = true
	modal.value?.show()
}

function hide() {
	modal.value?.hide()
}

defineExpose({
	show,
	hide,
})

async function signInAgain() {
	try {
		loadingSignIn.value = true
		const loggedIn = await login_flow()
		if (loggedIn) {
			await set_default_user(loggedIn.profile.id)
		}
		loadingSignIn.value = false
		modal.value?.hide()
	} catch (err) {
		loadingSignIn.value = false
		handleSevereError(err)
	}
}

const debugInfo = computed(() => rawError.value || 'No error message.')

async function inspectDebugInfo(text: string) {
	copying.value = true
	try {
		const url = await copyAsPaste(text)
		if (url) await openExternalUrl(url)
	} finally {
		copying.value = false
	}
	copied.value = true
	setTimeout(() => {
		copied.value = false
	}, 3000)
}
</script>

<template>
	<NewModal ref="modal" header="Sign in Failed" :max-width="'548px'">
		<div class="flex flex-col gap-6">
			<Admonition
				class="shadow-none"
				type="warning"
				body="	We couldn't sign you into your Microsoft account. This may be due to account restrictions or
				regional limitations."
			>
			</Admonition>

			<!-- Matched error details -->
			<div class="card-surface border-0 shadow-none bg-surface-2 p-4 px-5 flex flex-col gap-3">
				<template v-if="matchedError">
					<div class="flex flex-col gap-1.5">
						<h3 class="text-base font-bold m-0">What we think happened</h3>
						<p class="text-sm text-secondary m-0">
							{{ matchedError.whatHappened }}
						</p>
					</div>

					<div class="flex flex-col gap-1.5">
						<h3 class="text-base font-bold m-0">How to fix it</h3>
						<ol class="list-none flex flex-col gap-2 m-0 pl-0">
							<li
								v-for="(step, index) in matchedError.stepsToFix"
								:key="index"
								class="flex items-baseline gap-2"
							>
								<span
									class="inline-flex items-center justify-center shrink-0 w-5 h-5 rounded-full bg-surface-4 border border-solid border-surface-5 text-xs font-medium"
								>
									{{ index + 1 }}
								</span>
								<!-- eslint-disable-next-line vue/no-v-html -->
								<span
									class="text-sm [&_a]:text-info [&_a]:font-medium [&_a]:underline"
									v-html="step"
								/>
							</li>
						</ol>
					</div>
				</template>
				<template v-else>
					<div class="flex flex-col gap-1.5">
						<h3 class="text-base font-bold m-0">Unknown error</h3>
						<p class="text-sm text-secondary m-0">
							We don’t recognize this error and can’t recommend specific steps to resolve it.
						</p>
						<p class="text-sm text-secondary m-0">
							Try visiting
							<a
								class="text-info font-medium underline hover:underline"
								href="https://www.minecraft.net/en-us/login"
								>Minecraft Login</a
							>
							and signing in, as it may prompt you with the necessary steps. You can also contact
							support and we can look into it further.
						</p>
					</div>
				</template>
			</div>

			<!-- Action buttons -->
			<div class="flex items-center gap-1">
				<ButtonLink href="https://support.modrinth.com" class="flex-1" @click="modal?.hide()">
					<MessagesSquareIcon /> Contact support
				</ButtonLink>
				<Button
					type="colored"
					color="brand"
					:disabled="loadingSignIn"
					class="flex-1"
					@click="signInAgain"
				>
					<LogInIcon /> Sign in again
				</Button>
			</div>

			<div class="flex flex-col gap-2">
				<div class="w-full h-[1px] bg-surface-5"></div>

				<!-- Debug info -->
				<div class="overflow-clip">
					<button
						class="flex items-center justify-between w-full bg-transparent border-0 py-4 cursor-pointer"
						@click="debugCollapsed = !debugCollapsed"
					>
						<span class="flex items-center gap-2 text-contrast font-extrabold m-0">
							<WrenchIcon class="h-4 w-4" />
							Debug information
						</span>
						<DropdownIcon
							class="h-5 w-5 text-secondary transition-transform"
							:class="{ 'rotate-180': !debugCollapsed }"
						/>
					</button>
					<Collapsible :collapsed="debugCollapsed">
						<div
							class="card-surface border-0 shadow-none p-3 bg-surface-2 text-xs flex flex-col gap-3 max-w-full"
						>
							<div
								class="m-0 p-0 rounded-none bg-transparent text-sm font-mono break-words overflow-auto"
							>
								{{ debugInfo }}
							</div>
							<Button
								type="outlined"
								size="xs"
								class="w-fit"
								:disabled="copied || copying"
								@click="inspectDebugInfo(debugInfo)"
							>
								<CheckIcon v-if="copied" />
								<TextSearchIcon v-else />
								{{ copied ? 'Copied' : 'Inspect debug info' }}
							</Button>
						</div>
					</Collapsible>
				</div>
			</div>
		</div>
	</NewModal>
</template>
