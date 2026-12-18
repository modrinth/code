<template>
	<div class="content pt-1">
		<!-- Loading state for initial version load -->
		<div
			v-if="versionsLoading && !versions?.length"
			class="flex items-center justify-center gap-2 py-8"
		>
			<SpinnerIcon class="animate-spin" />
			<span>Loading changelog...</span>
		</div>

		<template v-else>
			<VersionFilterControl
				v-model:search="searchQuery"
				class="mb-4"
				:versions="versions ?? []"
				:game-versions="tags.gameVersions"
				:search-placeholder="
					formatMessage(commonMessages.searchVersionsCountPlaceholder, {
						count: versions?.length || projectV2.versions?.length || 0,
					})
				"
				:page="currentPage"
				:page-count="Math.ceil(filteredVersions.length / PAGE_SIZE)"
				:page-link="(page) => `?page=${page}`"
				@update:query="updateQuery"
				@switch-page="switchPage"
				@hover-filters="(filters) => prefetchFirstPage({ filters })"
			>
				<template #controls>
					<SortMenu
						v-model="sortMode"
						:fields="sortFields"
						@hover="(sort) => prefetchFirstPage({ sort })"
					/>
				</template>
				<template #actions>
					<IconButton
						v-tooltip="refreshLabel"
						type="outlined"
						size="lg"
						:label="refreshLabel"
						:disabled="refreshing"
						@click="runRefresh"
					>
						<RefreshCwIcon :class="{ 'animate-spin': refreshing }" aria-hidden="true" />
					</IconButton>
				</template>
			</VersionFilterControl>
			<EmptyState
				v-if="paginatedVersions?.length === 0"
				:icon="SearchXIcon"
				:heading="formatMessage(commonMessages.noVersionsFoundLabel)"
			/>
			<Motion
				v-else
				ref="changelogCard"
				class="card changelog-wrapper relative shadow-card"
				:initial="false"
				:animate="
					showTimeline
						? { '--rail-width': '1rem', '--rail-gap': '0.8rem', '--rail-opacity': 1 }
						: { '--rail-width': '0rem', '--rail-gap': '0rem', '--rail-opacity': 0 }
				"
				:transition="{ duration: TIMELINE_DURATION, ease: 'easeInOut' }"
				:on-animation-complete="() => (ghostRails = null)"
			>
				<template v-if="paginatedVersions">
					<div v-for="version in paginatedVersions" :key="version.id" class="changelog-item">
						<div
							class="changelog-rail"
							:class="version.version_type"
							:style="ghostRails ? { opacity: 0 } : undefined"
						>
							<div class="changelog-line" :class="{ duplicate: version.duplicate }" />
							<div class="changelog-dot" />
						</div>
						<div class="version-wrapper">
							<div class="version-header">
								<div class="version-header-text">
									<h2 class="name">
										<nuxt-link
											:to="`/${projectV2.project_type}/${
												projectV2.slug ? projectV2.slug : projectV2.id
											}/version/${encodeURI(version.displayUrlEnding ? version.displayUrlEnding : version.id)}`"
										>
											{{ version.name }}
										</nuxt-link>
									</h2>
									<span v-if="version.author">
										by
										<nuxt-link
											class="text-link hover:underline"
											:to="'/user/' + version.author.user.username"
											>{{ version.author.user.username }}</nuxt-link
										>
									</span>
									<span>
										on
										{{ formatDate(version.date_published) }}</span
									>
								</div>
								<ButtonLink
									v-if="getPrimaryFile(version)"
									type="quiet"
									color="brand"
									class="ml-auto"
									:href="createDownloadUrl(version)"
									:download="getPrimaryFile(version)?.filename"
									:title="`Download ${version.name}`"
								>
									<DownloadIcon aria-hidden="true" />
									Download
								</ButtonLink>
							</div>
							<div class="flex items-center gap-1.5 pt-1 text-secondary">
								<DownloadIcon class="size-4" aria-hidden="true" />
								{{ formatCompactNumber(version.downloads) }} downloads
								<BulletDivider aria-hidden="true" />
								{{ version.version_number }}
							</div>
							<MarkdownBody
								v-if="version.changelog && !version.duplicate"
								:markdown="version.changelog"
							/>
						</div>
					</div>
				</template>
				<template v-else>
					<SpinnerIcon class="animate-spin" />
				</template>
				<div v-if="ghostRails" class="changelog-ghost" aria-hidden="true">
					<div v-for="(style, index) in ghostRails" :key="index" :style="style" />
				</div>
			</Motion>
			<Pagination
				:page="currentPage"
				:count="Math.ceil(filteredVersions.length / PAGE_SIZE)"
				class="flex justify-end"
				:link-function="(page) => `?page=${page}`"
				@switch-page="switchPage"
			/>
		</template>
	</div>
</template>
<script setup>
import { DownloadIcon, RefreshCwIcon, SearchXIcon, SpinnerIcon } from '@modrinth/assets'
import {
	BulletDivider,
	ButtonLink,
	commonMessages,
	EmptyState,
	getEnvironmentFilterValue,
	IconButton,
	injectModrinthClient,
	injectProjectPageContext,
	MarkdownBody,
	Pagination,
	SortMenu,
	sortVersions,
	useCompactNumber,
	useFormatDateTime,
	useVersionSort,
	useVIntl,
} from '@modrinth/ui'
import VersionFilterControl from '@modrinth/ui/src/components/version/VersionFilterControl.vue'
import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/vue-query'
import { Motion } from 'motion-v'
import { onMounted, onServerPrefetch, watch } from 'vue'

const { createProjectDownloadUrl, updateVersionsFilterContext } = useCdnDownloadContext()

const formatDate = useFormatDateTime({
	month: 'short',
	day: 'numeric',
	year: 'numeric',
})

const { projectV2, versions, versionsLoading, loadVersions, invalidate, cdnDownloadReason } =
	injectProjectPageContext()

// Load versions on mount (client-side)
onMounted(() => {
	loadVersions()
})

const title = computed(() => `${projectV2.value.title} - Changelog`)
const description = computed(() => {
	const count = projectV2.value?.versions?.length ?? versions.value?.length ?? 0
	return `View the changelog of ${projectV2.value.title}'s ${count} versions.`
})

useSeoMeta({
	title,
	description,
	ogTitle: title,
	ogDescription: description,
})

const router = useNativeRouter()
const route = useNativeRoute()
const tags = useGeneratedState()

const currentPage = ref(Number(route.query.page ?? 1))
const searchQuery = ref(typeof route.query.q === 'string' ? route.query.q : '')

watch(searchQuery, (query) => {
	updateQuery({ q: query.trim() ? query : undefined, page: undefined })
})

const PAGE_SIZE = 20

function getRouteFilters() {
	return {
		gameVersion: getArrayOrString(route.query.g) ?? [],
		platform: getArrayOrString(route.query.l) ?? [],
		channel: getArrayOrString(route.query.c) ?? [],
		environment: getArrayOrString(route.query.e) ?? [],
	}
}

function filterVersions(filters) {
	if (!versions.value) return []

	const query = searchQuery.value.trim().toLowerCase()
	const selectedGameVersions = filters.gameVersion ?? []
	const selectedLoaders = filters.platform ?? []
	const selectedVersionTypes = filters.channel ?? []
	const selectedEnvironments = filters.environment ?? []

	return versions.value.filter(
		(projectVersion) =>
			(!query ||
				projectVersion.version_number?.toLowerCase().includes(query) ||
				projectVersion.name?.toLowerCase().includes(query)) &&
			(selectedGameVersions.length === 0 ||
				selectedGameVersions.some((gameVersion) =>
					getVersionGameVersions(projectVersion).includes(gameVersion),
				)) &&
			(selectedLoaders.length === 0 ||
				selectedLoaders.some((loader) => getVersionLoaders(projectVersion).includes(loader))) &&
			(selectedVersionTypes.length === 0 ||
				selectedVersionTypes.includes(projectVersion.version_type)) &&
			(selectedEnvironments.length === 0 ||
				selectedEnvironments.includes(getEnvironmentFilterValue(projectVersion.environment) ?? '')),
	)
}

const filteredVersions = computed(() => filterVersions(getRouteFilters()))

const { sortFields, sortMode, sortedVersions, sortQuery } = useVersionSort(filteredVersions, {
	field: route.query.sort,
	direction: route.query.dir,
})

const TIMELINE_DURATION = 0.25

const showTimeline = computed(
	() =>
		sortMode.value.field === 'published' &&
		sortMode.value.direction === 'desc' &&
		!searchQuery.value.trim(),
)

const { formatCompactNumber } = useCompactNumber()

watch(sortQuery, (query) => {
	updateQuery({ ...query, page: undefined })
})

const { formatMessage } = useVIntl()
const queryClient = useQueryClient()
const refreshing = ref(false)
const refreshLabel = computed(() =>
	formatMessage(refreshing.value ? commonMessages.refreshingLabel : commonMessages.refreshButton),
)

async function runRefresh() {
	if (refreshing.value) return
	refreshing.value = true
	try {
		await Promise.all([invalidate(), queryClient.invalidateQueries({ queryKey: ['versions'] })])
	} finally {
		refreshing.value = false
	}
}

const { labrinth } = injectModrinthClient()

function getPageVersionIds(list, page) {
	return list.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE).map((v) => v.id)
}

function changelogPageQueryOptions(ids) {
	return {
		queryKey: ['versions', { ids: ids.toSorted() }],
		queryFn: async () => {
			if (ids.length === 0) return []
			const versions = await labrinth.versions_v3.getVersions(toRaw(ids))
			versions.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id))
			return versions
		},
	}
}

function prefetchFirstPage({ sort = sortMode.value, filters = getRouteFilters() }) {
	const ids = getPageVersionIds(sortVersions(filterVersions(filters), sort), 1)
	if (ids.length === 0) return
	queryClient.prefetchQuery(changelogPageQueryOptions(ids))
}

const paginatedVersionIds = computed(() =>
	getPageVersionIds(sortedVersions.value, currentPage.value),
)

const { data: fetchedVersions, suspense: suspenseFetchedVersions } = useQuery(
	computed(() => ({
		...changelogPageQueryOptions(paginatedVersionIds.value),
		enabled: paginatedVersionIds.value.length > 0,
		placeholderData: keepPreviousData,
	})),
)

onServerPrefetch(async () => {
	if (paginatedVersionIds.value.length > 0) await suspenseFetchedVersions()
})

const paginatedVersions = computed(() => {
	if (paginatedVersionIds.value.length === 0) return []
	if (!fetchedVersions.value) return null

	const fullVersions = fetchedVersions.value
	const listVersions = new Map((versions.value ?? []).map((version) => [version.id, version]))

	return fullVersions
		.map((fullVersion, index) => {
			const version = listVersions.get(fullVersion.id)
			if (!version) return null
			return {
				...version,
				duplicate:
					!!fullVersion.changelog &&
					fullVersions.slice(index + 1).some((v) => v.changelog === fullVersion.changelog),
				changelog: fullVersion.changelog,
			}
		})
		.filter(Boolean)
})

const changelogCard = ref(null)
const ghostRails = ref(null)
watch(
	showTimeline,
	(show) => {
		ghostRails.value = null
		const card = changelogCard.value?.$el
		if (show || !card) return

		const cardRect = card.getBoundingClientRect()
		ghostRails.value = [
			...card.querySelectorAll('.changelog-item .changelog-dot, .changelog-item .changelog-line'),
		].map((element) => {
			const rect = element.getBoundingClientRect()
			const computed = getComputedStyle(element)
			return {
				top: `${rect.top - cardRect.top - card.clientTop}px`,
				left: `${rect.left - cardRect.left - card.clientLeft}px`,
				width: `${rect.width}px`,
				height: `${rect.height}px`,
				borderRadius: computed.borderRadius,
				backgroundColor: computed.backgroundColor,
				backgroundImage: computed.backgroundImage,
				backgroundSize: computed.backgroundSize,
			}
		})
	},
	{ flush: 'sync' },
)

function switchPage(page) {
	currentPage.value = page

	router.replace({
		query: {
			...route.query,
			page: currentPage.value !== 1 ? currentPage.value : undefined,
		},
	})
}

function updateQuery(newQueries) {
	if (newQueries.page) {
		currentPage.value = Number(newQueries.page)
	} else if (newQueries.page === undefined) {
		currentPage.value = 1
	}

	router.replace({
		query: {
			...route.query,
			...newQueries,
		},
	})
}

watch(
	() => [route.query.g, route.query.l],
	() => {
		updateVersionsFilterContext(
			queryAsStringArray(route.query.g),
			queryAsStringArray(route.query.l),
		)
	},
	{ immediate: true },
)

function getPrimaryFile(version) {
	return version.files?.find((x) => x.primary) || version.files?.[0]
}

function createDownloadUrl(version) {
	const file = getPrimaryFile(version)
	if (!file?.url) return undefined

	return createProjectDownloadUrl(file.url, {
		reason: cdnDownloadReason.value,
	})
}

function getVersionGameVersions(version) {
	return Array.isArray(version.game_versions) ? version.game_versions : []
}

function getVersionLoaders(version) {
	return Array.isArray(version.loaders) ? version.loaders : []
}
</script>

<style>
.changelog-wrapper {
	padding-bottom: calc(var(--spacing-card-md) + 0.5rem);
}

.changelog-ghost {
	position: absolute;
	inset: 0;
	pointer-events: none;
	opacity: var(--rail-opacity, 1);

	> div {
		position: absolute;
		translate: calc(var(--rail-width, 1rem) - 1rem) 0;
	}
}

.changelog-item {
	display: flex;
	position: relative;

	.changelog-rail {
		--color: var(--color-green);
		--dot-top: 0.625rem;

		&.alpha {
			--color: var(--color-red);
		}

		&.beta {
			--color: var(--color-orange);
		}

		position: relative;
		flex-shrink: 0;
		width: var(--rail-width, 1rem);
		margin-right: var(--rail-gap, 0.8rem);
		opacity: var(--rail-opacity, 1);
	}

	.changelog-dot,
	.changelog-line {
		translate: calc(var(--rail-width, 1rem) - 1rem) 0;
	}

	.changelog-dot {
		position: absolute;
		top: var(--dot-top);
		left: 0;
		width: 1rem;
		height: 1rem;
		border-radius: var(--size-rounded-max);
		background-color: var(--color);
	}

	.changelog-line {
		position: absolute;
		top: calc(var(--dot-top) + 0.5rem);
		bottom: 0;
		left: 0.4rem;
		width: 0.2rem;
		border-radius: var(--size-rounded-max);
		background-color: var(--color);

		&.duplicate {
			background: linear-gradient(
				to bottom,
				transparent,
				transparent 30%,
				var(--color) 30%,
				var(--color)
			);
			background-size: 100% 10px;
		}
	}

	&:not(:last-child) .changelog-line {
		bottom: calc(-1 * var(--dot-top));
	}

	&:last-child .changelog-line.duplicate {
		background: transparent;
	}

	.version-wrapper {
		min-width: 0;
		flex: 1;
		padding-bottom: 1rem;
	}

	.markdown-body {
		margin: 0.5rem 0.5rem 0 0;
	}

	.version-header {
		display: flex;
		align-items: center;
		min-height: 2.25rem;

		.circle {
			min-width: 0.75rem;
			min-height: 0.75rem;
			border-radius: 50%;
			display: inline-block;
			margin-right: 0.25rem;
		}

		.version-header-text {
			display: flex;
			align-items: baseline;
			flex-wrap: wrap;

			h2 {
				margin: 0;
				font-size: var(--font-size-lg);
			}

			h2,
			span {
				padding-right: 0.25rem;
			}
		}

		.download {
			margin-left: auto;
			display: none;

			@media screen and (min-width: 800px) {
				display: flex;
			}
		}
	}
}
</style>
