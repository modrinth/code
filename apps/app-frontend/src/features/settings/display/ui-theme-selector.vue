<script setup lang="ts">
import { RadioButtonCheckedIcon, RadioButtonIcon } from '@modrinth/assets'
import { defineMessages, useVIntl } from '@modrinth/ui'

import { type UiTheme, useTheme } from '@/composables/use-theme.ts'

const { formatMessage } = useVIntl()
const theme = useTheme()

const { modelValue, options, activeColorMode } = defineProps<{
	modelValue: UiTheme
	options: readonly UiTheme[]
	activeColorMode: string
}>()

const emit = defineEmits<{
	'update:modelValue': [theme: UiTheme]
}>()

const messages = defineMessages({
	title: {
		id: 'app.appearance-settings.ui-theme.title',
		defaultMessage: 'Theme',
	},
	description: {
		id: 'app.appearance-settings.ui-theme.description',
		defaultMessage: 'Choose the visual material style of the Modrinth App interface.',
	},
	default: {
		id: 'app.appearance-settings.ui-theme.default',
		defaultMessage: 'Default',
	},
	liquidGlass: {
		id: 'app.appearance-settings.ui-theme.liquid-glass',
		defaultMessage: 'Liquid Glass',
	},
})

function formatUiTheme(option: UiTheme): string {
	return formatMessage(option === 'liquid-glass' ? messages.liquidGlass : messages.default)
}

function getColorModeClass(colorMode: string): string {
	return colorMode.endsWith('-mode') ? colorMode : `${colorMode}-mode`
}
</script>

<template>
	<section class="mt-8 border-0 border-t border-solid border-divider pt-6">
		<div class="flex flex-col gap-1">
			<h2 class="m-0 text-xl font-semibold text-contrast">
				{{ formatMessage(messages.title) }}
			</h2>
			<p class="m-0 text-secondary">
				{{ formatMessage(messages.description) }}
			</p>
		</div>

		<div class="ui-theme-options mt-4" role="group" :aria-label="formatMessage(messages.title)">
			<button
				v-for="option in options"
				:key="option"
				type="button"
				class="preview-radio button-base"
				:class="{ selected: modelValue === option }"
				:aria-pressed="modelValue === option"
				@click="emit('update:modelValue', option)"
			>
				<div
					class="preview"
					:class="[
						getColorModeClass(activeColorMode),
						option === 'liquid-glass'
							? 'ui-theme-preview--liquid-glass'
							: 'ui-theme-preview--default',
						{ 'ui-theme-preview--no-blur': !theme.advancedRendering },
					]"
					aria-hidden="true"
				>
					<div class="example-card rounded-lg border border-solid border-surface-4 bg-surface-3">
						<div class="example-icon"></div>
						<div class="example-text-1"></div>
						<div class="example-text-2"></div>
					</div>
				</div>
				<div class="label">
					<RadioButtonCheckedIcon
						v-if="modelValue === option"
						class="radio shrink-0"
						aria-hidden="true"
					/>
					<RadioButtonIcon v-else class="radio shrink-0" aria-hidden="true" />
					{{ formatUiTheme(option) }}
				</div>
			</button>
		</div>
	</section>
</template>

<style scoped lang="scss">
.ui-theme-options {
	display: grid;
	grid-template-columns: repeat(2, minmax(0, 1fr));
	gap: var(--gap-lg);

	.preview .example-card {
		margin: 0;
		padding: 1rem;
		display: grid;
		grid-template: 'icon text1' 'icon text2';
		grid-template-columns: auto 1fr;
		gap: 0.5rem;
		outline: 2px solid transparent;

		.example-icon {
			grid-area: icon;
			width: 2rem;
			height: 2rem;
			background-color: var(--surface-4);
			border-radius: var(--radius-sm);
			outline: 2px solid transparent;
		}

		.example-text-1,
		.example-text-2 {
			height: 0.5rem;
			border-radius: var(--radius-sm);
			outline: 2px solid transparent;
		}

		.example-text-1 {
			grid-area: text1;
			width: 100%;
			background-color: var(--color-text-default);
		}

		.example-text-2 {
			grid-area: text2;
			width: 60%;
			background-color: var(--color-text-tertiary);
		}
	}

	.preview.ui-theme-preview--default .example-card {
		background-color: var(--surface-3);
		border-color: var(--surface-4);
		box-shadow: none;
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}

	.preview.ui-theme-preview--liquid-glass {
		position: relative;
		overflow: hidden;
		background:
			radial-gradient(68% 64% at 14% 12%, rgba(27, 217, 106, 0.28) 0%, transparent 70%),
			radial-gradient(58% 62% at 90% 18%, rgba(56, 189, 248, 0.24) 0%, transparent 68%),
			radial-gradient(62% 56% at 68% 92%, rgba(167, 139, 250, 0.2) 0%, transparent 72%), #0d1117;

		&.oled-mode {
			background:
				radial-gradient(64% 60% at 14% 12%, rgba(27, 217, 106, 0.22) 0%, transparent 72%),
				radial-gradient(56% 58% at 90% 18%, rgba(56, 189, 248, 0.18) 0%, transparent 70%), #020305;
		}

		&.retro-mode {
			background:
				radial-gradient(64% 60% at 14% 12%, rgba(77, 146, 39, 0.28) 0%, transparent 72%),
				radial-gradient(56% 58% at 90% 18%, rgba(232, 141, 13, 0.18) 0%, transparent 70%), #141612;
		}

		.example-card {
			position: relative;
			overflow: hidden;
			background: linear-gradient(
				142deg,
				rgba(255, 255, 255, 0.2) 0%,
				rgba(22, 26, 34, 0.42) 48%,
				rgba(255, 255, 255, 0.08) 100%
			);
			border-color: rgba(255, 255, 255, 0.28);
			backdrop-filter: blur(16px) saturate(185%);
			-webkit-backdrop-filter: blur(16px) saturate(185%);
			box-shadow:
				inset 0 1.5px 1px rgba(255, 255, 255, 0.56),
				inset 0 -1px 2px rgba(255, 255, 255, 0.16),
				inset 1px 0 1px rgba(255, 255, 255, 0.24),
				0 8px 20px rgba(0, 0, 0, 0.28);

			.example-icon {
				background: linear-gradient(
					135deg,
					rgba(255, 255, 255, 0.28) 0%,
					rgba(255, 255, 255, 0.1) 100%
				);
				box-shadow:
					inset 0 1px 1px rgba(255, 255, 255, 0.52),
					inset 0 -1px 1px rgba(255, 255, 255, 0.14);
			}

			.example-text-1 {
				background-color: rgba(255, 255, 255, 0.86);
			}

			.example-text-2 {
				background-color: rgba(255, 255, 255, 0.48);
			}
		}

		&.light-mode {
			background:
				radial-gradient(68% 64% at 14% 12%, rgba(0, 175, 92, 0.22) 0%, transparent 70%),
				radial-gradient(58% 62% at 90% 18%, rgba(37, 99, 235, 0.2) 0%, transparent 68%),
				radial-gradient(62% 56% at 68% 92%, rgba(139, 92, 246, 0.16) 0%, transparent 72%), #eaf0f7;

			.example-card {
				background: linear-gradient(
					142deg,
					rgba(255, 255, 255, 0.88) 0%,
					rgba(241, 246, 252, 0.56) 50%,
					rgba(255, 255, 255, 0.74) 100%
				);
				border-color: rgba(255, 255, 255, 0.92);
				box-shadow:
					inset 0 1.5px 1px rgba(255, 255, 255, 0.98),
					inset 0 -1px 2px rgba(15, 23, 42, 0.08),
					inset 1px 0 1px rgba(255, 255, 255, 0.84),
					0 8px 20px rgba(15, 23, 42, 0.12);

				.example-icon {
					background: linear-gradient(
						135deg,
						rgba(255, 255, 255, 0.94) 0%,
						rgba(226, 232, 240, 0.72) 100%
					);
					box-shadow:
						inset 0 1px 1px rgba(255, 255, 255, 0.96),
						inset 0 -1px 1px rgba(15, 23, 42, 0.08);
				}

				.example-text-1 {
					background-color: rgba(15, 23, 42, 0.78);
				}

				.example-text-2 {
					background-color: rgba(51, 65, 85, 0.48);
				}
			}

			&.ui-theme-preview--no-blur .example-card {
				background: linear-gradient(145deg, #ffffff 0%, #f1f6fc 100%);
			}
		}

		&.ui-theme-preview--no-blur .example-card {
			background: linear-gradient(145deg, #252b36 0%, #1d222b 100%);
			backdrop-filter: none !important;
			-webkit-backdrop-filter: none !important;
		}
	}
}
</style>
