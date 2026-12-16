<template>
	<div class="flex flex-col gap-5">
		<section v-for="flag in rule.flags" :key="flag.key" class="flex flex-col gap-2">
			<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
				<h3 class="m-0 flex min-w-0 flex-wrap items-baseline gap-2 text-sm font-medium">
					<span class="text-contrast">{{ flag.name }}</span>
					<code class="font-normal text-secondary">{{ flag.key }}</code>
				</h3>
				<FlagCountChange v-if="rule.flags.length > 1" :counts="flagCounts(flag.key)" />
			</div>
			<ParameterControl
				v-for="parameter in flagParameters(flag)"
				:key="parameter.name"
				:parameter="parameter"
				:value="tuning.thresholdValue(parameter)"
				@preview="tuning.setDraftThreshold(parameter, $event)"
				@commit="tuning.setThreshold(parameter, $event)"
			/>
			<p v-if="!flag.parameters.length" class="m-0 text-sm text-secondary">
				No thresholds. This flag is raised whenever the rule emits it.
			</p>
		</section>
		<Button v-if="changed" class="self-start" @click="tuning.resetThresholds(rule.id)">
			<RotateCounterClockwiseIcon aria-hidden="true" /> Reset this rule
		</Button>
	</div>
</template>

<script setup lang="ts">
import { RotateCounterClockwiseIcon } from '@modrinth/assets'
import { Button } from '@modrinth/ui'

import type { Parameter, TuningFlag, TuningRule } from '../../tuning-parameters'
import FlagCountChange from './flag-count-change.vue'
import ParameterControl from './parameter-control.vue'
import { flagCountKey, type FlagCounts, type RunTuning } from './use-run-tuning'

const props = defineProps<{ tuning: RunTuning; rule: TuningRule }>()

const changed = computed(
	() => Object.keys(props.tuning.thresholds.value[props.rule.id] ?? {}).length > 0,
)

function flagParameters(flag: TuningFlag): Parameter[] {
	return flag.parameters.flatMap((name) => props.rule.parameters.find((p) => p.name === name) ?? [])
}

function flagCounts(flagKey: string): FlagCounts {
	return (
		props.tuning.flagCounts.value.get(flagCountKey(props.rule.id, flagKey)) ?? {
			original: 0,
			tuned: 0,
		}
	)
}
</script>
