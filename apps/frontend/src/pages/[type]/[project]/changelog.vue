<template>
	<div class="content">
		<!-- Loading state for initial version load -->
		<div
			v-if="versionsLoading && !versions?.length"
			class="flex items-center justify-center gap-2 py-8"
		>
			<SpinnerIcon class="animate-spin" />
			<span>Loading changelog...</span>
		</div>

		<template v-else>
			<div class="mb-3 flex">
				<VersionFilterControl
					:versions="versions ?? []"
					:game-versions="tags.gameVersions"
					@update:query="updateQuery"
				/>
				<Pagination
					:page="currentPage"
					:count="Math.ceil(filteredVersions.length / 20)"
					class="ml-auto mt-auto"
					:link-function="(page) => `?page=${page}`"
					@switch-page="switchPage"
				/>
			</div>
			<div class="card changelog-wrapper shadow-card">
				<template v-if="paginatedVersions && !isLoadingVersions">
					<div v-for="version in paginatedVersions" :key="version.id" class="changelog-item">
						<div
							:class="`changelog-bar ${version.version_type} ${version.duplicate ? 'duplicate' : ''}`"
						/>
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
							<div
								v-if="version.changelog && !version.duplicate"
								class="markdown-body"
								v-html="renderHighlightedString(version.changelog)"
							/>
						</div>
					</div>
				</template>
				<template v-else>
					<SpinnerIcon class="animate-spin" />
				</template>
			</div>
			<Pagination
				:page="currentPage"
				:count="Math.ceil(filteredVersions.length / 20)"
				class="flex justify-end"
				:link-function="(page) => `?page=${page}`"
				@switch-page="switchPage"
			/>
		</template>
	</div>
</template>
<script setup>
import { DownloadIcon, SpinnerIcon } from '@modrinth/assets'
import {
	ButtonLink,
	getEnvironmentFilterValue,
	injectModrinthClient,
	injectProjectPageContext,
	Pagination,
	useFormatDateTime,
} from '@modrinth/ui'
import VersionFilterControl from '@modrinth/ui/src/components/version/VersionFilterControl.vue'
import { renderHighlightedString } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { onMounted, watch } from 'vue'

const { createProjectDownloadUrl, updateVersionsFilterContext } = useCdnDownloadContext()

const formatDate = useFormatDateTime({
	month: 'short',
	day: 'numeric',
	year: 'numeric',
})

const { projectV2, versions, versionsLoading, loadVersions, cdnDownloadReason } =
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
const filteredVersions = computed(() => {
	if (!versions.value) return []

	const selectedGameVersions = getArrayOrString(route.query.g) ?? []
	const selectedLoaders = getArrayOrString(route.query.l) ?? []
	const selectedVersionTypes = getArrayOrString(route.query.c) ?? []
	const selectedEnvironments = getArrayOrString(route.query.e) ?? []

	return versions.value.filter(
		(projectVersion) =>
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
})

const { labrinth } = injectModrinthClient()

const paginatedVersionIds = computed(() => {
	const page = currentPage.value
	const paginated = filteredVersions.value.slice((page - 1) * 20, page * 20)
	return paginated.map((v) => v.id)
})

const { data: fetchedVersions, isLoading: isLoadingVersions } = useQuery({
	queryKey: computed(() => ['versions', { ids: paginatedVersionIds.value.toSorted() }]),
	queryFn: async () => {
		const ids = paginatedVersionIds.value
		if (ids.length === 0) return []
		const versions = await labrinth.versions_v3.getVersions(toRaw(ids))
		versions.sort((a, b) => ids.indexOf(a.id) - ids.indexOf(b.id))
		return versions
	},
	enabled: computed(() => paginatedVersionIds.value.length > 0),
})

const paginatedVersions = computed(() => {
	if (!fetchedVersions.value) return null

	const page = currentPage.value
	const paginated = filteredVersions.value.slice((page - 1) * 20, page * 20)
	const versions = fetchedVersions.value

	return paginated.map((version, index) => {
		const fullVersion = versions.find((v) => v.id === version.id)
		if (fullVersion)
			return {
				...version,
				duplicate:
					!!fullVersion.changelog &&
					versions.slice(index + 1).some((v) => v.changelog === fullVersion.changelog),
				changelog: fullVersion.changelog,
			}
		else return version
	})
})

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

.changelog-item {
	display: block;
	margin-bottom: 1rem;
	position: relative;
	padding-left: 1.8rem;

	&:last-child {
		.changelog-bar.duplicate {
			height: 100%;
			background: transparent;
		}
	}

	.changelog-bar {
		--color: var(--color-green);

		&.alpha {
			--color: var(--color-red);
		}

		&.release {
			--color: var(--color-green);
		}

		&.beta {
			--color: var(--color-orange);
		}

		left: 0;
		top: 0.5rem;
		width: 0.2rem;
		min-width: 0.2rem;
		position: absolute;
		margin: 0 0.4rem;
		border-radius: var(--size-rounded-max);
		min-height: 100%;
		background-color: var(--color);

		&:before {
			content: '';
			width: 1rem;
			height: 1rem;
			position: absolute;
			top: 0;
			left: -0.4rem;
			border-radius: var(--size-rounded-max);
			background-color: var(--color);
		}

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

		&.duplicate {
			height: calc(100% + 1.5rem);
		}
	}

	.markdown-body {
		margin: 0.5rem 0.5rem 0 0;
	}

	.version-header {
		display: flex;
		align-items: center;
		margin-top: 0.2rem;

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
