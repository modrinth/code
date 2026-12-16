<script setup lang="ts">
import type { ServerSetupModalHandle } from '@modrinth/ui'
import {
	BrowseInstallHeader,
	browseMessages,
	BrowsePageLayout,
	defineMessages,
	formatProjectTypeSentence,
	ServerInstallSetupModal,
	ToolbarTabs,
	useStickyObserver,
	useVIntl,
} from '@modrinth/ui'
import { useElementSize } from '@vueuse/core'
import { computed, ref } from 'vue'

import AdPlaceholder from '~/components/ui/AdPlaceholder.vue'
import SiteBrowseSidebar from '~/components/ui/discover/SiteBrowseSidebar.vue'
import { useDiscoverBrowse } from '~/composables/use-discover-browse'
import { useServerInstallContentPrefetch } from '~/composables/use-server-install-content'

definePageMeta({
	key: 'discover-type-index',
})

const { formatMessage } = useVIntl()

const messages = defineMessages({
	seoTitle: {
		id: 'discover.seo.title',
		defaultMessage: 'Search {projectType}',
	},
	seoTitleWithQuery: {
		id: 'discover.seo.title-with-query',
		defaultMessage: 'Search {projectType} | {query}',
	},
	seoDescription: {
		id: 'discover.seo.description',
		defaultMessage:
			'Search and browse thousands of Minecraft {projectType} on Modrinth with instant, accurate search results. Our filters help you quickly find the best Minecraft {projectType}.',
	},
})

const prefetchServerInstallContent = useServerInstallContentPrefetch()
const cosmetics = useCosmetics()
const flags = useFeatureFlags()
const auth = await useAuth()
const route = useRoute()
const filtersMenuOpen = ref(false)
const setupModal = ref<ServerSetupModalHandle | null>(null)
await prefetchServerInstallContent()
const { view, projectType, projectTypeLinks, isServerContext, serverId, serverInstall, target } =
	useDiscoverBrowse({ setupModal, filtersMenuOpen })
const projectTypeTabs = computed(() =>
	projectTypeLinks.value.map((link) => ({ value: link.type, label: link.label, to: link.href })),
)

await view.ready()

const projectTypeLabel = computed(() =>
	formatProjectTypeSentence(formatMessage, projectType.value, 2),
)
const ogTitle = computed(() =>
	view.query.value
		? formatMessage(messages.seoTitleWithQuery, {
				projectType: projectTypeLabel.value,
				query: view.query.value,
			})
		: formatMessage(messages.seoTitle, { projectType: projectTypeLabel.value }),
)
const description = computed(() =>
	formatMessage(messages.seoDescription, { projectType: projectTypeLabel.value }),
)

useSeoMeta({
	description,
	ogTitle,
	ogDescription: description,
})

const stickyInstallHeaderRef = ref<HTMLElement | null>(null)
const { isStuck: isInstallHeaderStuck } = useStickyObserver(
	stickyInstallHeaderRef,
	'DiscoverInstallHeader',
)
const { height: installHeaderHeight } = useElementSize(stickyInstallHeaderRef, undefined, {
	box: 'border-box',
})
const sidebarReservedHeight = ref(0)
</script>
<template>
	<Teleport v-if="flags.searchBackground" to="#absolute-background-teleport">
		<div class="search-background"></div>
	</Teleport>

	<div
		v-if="target"
		ref="stickyInstallHeaderRef"
		class="sticky top-0 z-20 -mx-6 border-0 border-divider bg-surface-1 px-6 pt-4"
		:class="[isInstallHeaderStuck ? 'border-t' : '']"
	>
		<BrowseInstallHeader
			:target="target"
			:selection="serverInstall.selection"
			divider
			bottom-padding
		/>
		<div
			aria-hidden="true"
			class="pointer-events-none absolute inset-x-0 top-full h-6 bg-gradient-to-b from-surface-1 to-transparent transition-opacity duration-200 motion-reduce:transition-none"
			:class="isInstallHeaderStuck ? 'opacity-100' : 'opacity-0'"
		/>
	</div>

	<ToolbarTabs
		v-if="isServerContext"
		:model-value="String(route.params.type)"
		:tabs="projectTypeTabs"
		:label="formatMessage(browseMessages.projectTypes)"
		replace
		class="mt-1 w-fit max-w-full"
	/>

	<BrowsePageLayout
		:stacked="!isServerContext"
		:sidebar-side="cosmetics.rightSearchLayout ? 'right' : 'left'"
		class="lg:gap-x-6"
		:class="{
			'mt-6 sm:mt-0': !target,
			'min-[1060px]:[--ad-slot-height:280px] min-[1060px]:[--ad-slot-width:336px] min-[1060px]:[--browse-sidebar-width:21rem]':
				flags.largeAdSlot && !auth.user && !target,
		}"
		:style="{ '--browse-sidebar-top': `${installHeaderHeight}px` }"
	>
		<template #sidebar>
			<SiteBrowseSidebar
				v-model:menu-open="filtersMenuOpen"
				v-model:reserved-height="sidebarReservedHeight"
				:locked-by="target?.name"
			>
				<template #prepend>
					<AdPlaceholder v-if="!auth.user && !target" />
				</template>
			</SiteBrowseSidebar>
		</template>
		<template #after>
			<div
				aria-hidden="true"
				class="hidden shrink-0 lg:block"
				:style="{ height: `${sidebarReservedHeight}px` }"
			/>
		</template>
	</BrowsePageLayout>

	<ServerInstallSetupModal v-if="serverId" ref="setupModal" :server-install="serverInstall" />
</template>
<style scoped>
.search-background {
	width: 100%;
	height: 20rem;
	background-image: url('https://minecraft.wiki/images/Tiny_Takeover_Key_Art.png?025dc');
	background-size: cover;
	background-position: 50% 25%;
	pointer-events: none;
	mask-image: linear-gradient(to bottom, black, transparent);
	opacity: 0.25;
}
</style>
