<script setup lang="ts">
import SpinnerIcon from '@modrinth/assets/icons/spinner.svg'
import { computed } from 'vue'

const props = withDefaults(
	defineProps<{
		progress: number
		max?: number
		color?: 'brand' | 'green' | 'red' | 'orange' | 'blue' | 'purple' | 'gray'
		waiting?: boolean
		fullWidth?: boolean
		striped?: boolean
		gradientBorder?: boolean
		animated?: boolean
		label?: string
		labelClass?: string
		showProgress?: boolean
	}>(),
	{
		max: 1,
		color: 'brand',
		waiting: false,
		fullWidth: false,
		striped: false,
		gradientBorder: true,
		animated: true,
		showProgress: false,
	},
)

const colors = {
	brand: {
		fg: 'bg-brand',
		bg: 'bg-brand-highlight',
		stripe: 'var(--color-brand)',
	},
	green: {
		fg: 'bg-green',
		bg: 'bg-bg-green',
		stripe: 'var(--color-green)',
	},
	red: {
		fg: 'bg-red',
		bg: 'bg-bg-red',
		stripe: 'var(--color-red)',
	},
	orange: {
		fg: 'bg-orange',
		bg: 'bg-bg-orange',
		stripe: 'var(--color-orange)',
	},
	blue: {
		fg: 'bg-blue',
		bg: 'bg-bg-blue',
		stripe: 'var(--color-blue)',
	},
	purple: {
		fg: 'bg-purple',
		bg: 'bg-bg-purple',
		stripe: 'var(--color-purple)',
	},
	gray: {
		fg: 'bg-gray',
		bg: 'bg-bg-gray',
		stripe: 'var(--color-divider-dark)',
	},
} as const

const percent = computed(() => props.progress / props.max)

const barStyle = computed(() => {
	const style: Record<string, string> = {
		'--_progress-color': colors[props.color].stripe,
	}
	if (!props.waiting) {
		style.width = `${percent.value * 100}%`
	}
	return style
})
</script>
<template>
	<div class="flex w-full flex-col gap-2" :class="fullWidth ? '' : 'max-w-[15rem]'">
		<div v-if="label || showProgress" class="flex items-center justify-between">
			<span v-if="label" :class="labelClass">{{ label }}</span>
			<div v-if="showProgress" class="flex items-center gap-1 text-sm text-secondary">
				<span>{{ Math.round(percent * 100) }}%</span>
				<slot name="progress-icon">
					<SpinnerIcon class="size-5 animate-spin" aria-hidden="true" />
				</slot>
			</div>
		</div>
		<div
			role="progressbar"
			:aria-valuenow="waiting ? undefined : Math.round(percent * 100)"
			aria-valuemin="0"
			aria-valuemax="100"
			:aria-label="label || undefined"
			class="flex h-2 w-full overflow-hidden rounded-full"
			:class="[colors[props.color].bg]"
		>
			<div
				class="rounded-full progress-bar"
				:class="[
					colors[props.color].fg,
					{ 'progress-bar--animated': animated },
					{ 'progress-bar--waiting': waiting },
					{ 'progress-bar--gradient-border': gradientBorder },
					{ 'progress-bar--striped': striped },
				]"
				:style="barStyle"
			></div>
		</div>
	</div>
</template>
<style scoped>
.progress-bar--animated {
	transition: width 0.2s ease-in-out;
}

.progress-bar--waiting {
	animation: progress-bar-waiting 1s linear infinite;
	position: relative;
}

@keyframes progress-bar-waiting {
	0% {
		left: -50%;
		width: 20%;
	}
	50% {
		width: 60%;
	}
	100% {
		left: 100%;
		width: 20%;
	}
}

.progress-bar--gradient-border {
	position: relative;

	&::after {
		content: '';
		position: absolute;
		inset: 0;
		background: linear-gradient(to bottom, rgba(255, 255, 255, 0.3), transparent);
		border-radius: inherit;
		mask:
			linear-gradient(#fff 0 0) content-box,
			linear-gradient(#fff 0 0);
		mask-composite: xor;
		padding: 2px;
		pointer-events: none;
	}
}

.progress-bar--striped {
	background-attachment: scroll;
	background-position: 0 0;
	background-size: 9.38px 9.38px;
	background-image: linear-gradient(
		135deg,
		var(--_progress-color) 11.54%,
		transparent 11.54%,
		transparent 50%,
		var(--_progress-color) 50%,
		var(--_progress-color) 61.54%,
		transparent 61.54%,
		transparent 100%
	);
}
</style>
