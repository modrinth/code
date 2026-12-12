<template>
	<TooltipDirective />
	<slot id="main" />
</template>

<script setup lang="ts">
import { TooltipDirective } from '@modrinth/ui'

useFavicon()
</script>

<style>
@import '~/assets/styles/global.css';
</style>
