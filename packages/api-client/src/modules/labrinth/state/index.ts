import { AbstractModule } from '../../../core/abstract-module'
import type { Labrinth } from '../types'

const FEATURED_PROJECTS_COLLECTION_ID = 'YV97U1kk'
const PRIDE_COLLECTION_ID = 'M4c3ITvd'
const HOME_PAGE_PROJECT_COUNT = 60
const HOME_PAGE_CAROUSEL_COUNT = 40
const HOME_PAGE_NOTIF_COUNT = 3

function shuffledSample<T>(items: T[], count: number): T[] {
	const sample = items.slice()
	for (let i = sample.length - 1; i > 0; i--) {
		const j = Math.floor(Math.random() * (i + 1))
		const current = sample[i]
		sample[i] = sample[j]
		sample[j] = current
	}
	return sample.slice(0, count)
}

export class LabrinthStateModule extends AbstractModule {
	public getModuleID(): string {
		return 'labrinth_state'
	}

	private async fetchHomePageProjects(): Promise<Labrinth.Projects.v2.Project[]> {
		const collection = await this.client.labrinth.collections.get(FEATURED_PROJECTS_COLLECTION_ID)
		const ids = shuffledSample(collection.projects ?? [], HOME_PAGE_PROJECT_COUNT)
		if (ids.length === 0) {
			return []
		}
		return this.client.labrinth.projects_v2.getMultiple(ids)
	}

	private async fetchHomePageNotifVersions(
		projects: Labrinth.Projects.v2.Project[],
	): Promise<Labrinth.Versions.v2.Version[]> {
		const versionIds = (Array.isArray(projects) ? projects : [])
			.slice(0, HOME_PAGE_CAROUSEL_COUNT)
			.filter((project) => project.versions?.length > 0)
			.sort((a, b) => Date.parse(b.updated) - Date.parse(a.updated))
			.slice(0, HOME_PAGE_NOTIF_COUNT)
			.map((project) => project.versions[project.versions.length - 1])

		if (versionIds.length === 0) {
			return []
		}

		const versions = await this.client.labrinth.versions_v2.getVersions(versionIds, {
			include_changelog: false,
		})
		const versionsById = new Map(versions.map((version) => [version.id, version]))

		return versionIds.flatMap((id) => {
			const version = versionsById.get(id)
			return version ? [version] : []
		})
	}

	/**
	 * Build the complete generated state by fetching from multiple endpoints
	 *
	 * @returns Promise resolving to the generated state containing categories, loaders, products, etc.
	 *
	 * @example
	 * ```typescript
	 * const state = await client.labrinth.state.build()
	 * console.log(state.products) // Available billing products
	 * ```
	 */
	public async build(): Promise<Labrinth.State.GeneratedState> {
		const errors: unknown[] = []
		// eslint-disable-next-line @typescript-eslint/no-explicit-any
		const handleError = (err: any, defaultValue: any, endpoint: string) => {
			console.error('Error fetching state data:', err)
			errors.push({ endpoint, error: err })
			return defaultValue
		}

		// TODO: as we add new modules, move these raw requests to actual
		// abstractions
		const [
			categories,
			loaders,
			gameVersions,
			donationPlatforms,
			reportTypes,
			homePageProjects,
			homePageSearch,
			prideProjectIds,
			products,
			muralBankDetails,
			iso3166Data,
			payoutMethods,
			globals,
		] = await Promise.all([
			// Tag endpoints
			this.client
				.request<Labrinth.Tags.v2.Category[]>('/tag/category', {
					api: 'labrinth',
					version: 2,
					method: 'GET',
				})
				.catch((err) => handleError(err, [], '/v2/tag/category')),
			this.client
				.request<Labrinth.Tags.v2.Loader[]>('/tag/loader', {
					api: 'labrinth',
					version: 2,
					method: 'GET',
				})
				.catch((err) => handleError(err, [], '/v2/tag/loader')),
			this.client
				.request<Labrinth.Tags.v2.GameVersion[]>('/tag/game_version', {
					api: 'labrinth',
					version: 2,
					method: 'GET',
				})
				.catch((err) => handleError(err, [], '/v2/tag/game_version')),
			this.client
				.request<Labrinth.Tags.v2.DonationPlatform[]>('/tag/donation_platform', {
					api: 'labrinth',
					version: 2,
					method: 'GET',
				})
				.catch((err) => handleError(err, [], '/v2/tag/donation_platform')),
			this.client
				.request<string[]>('/tag/report_type', { api: 'labrinth', version: 2, method: 'GET' })
				.catch((err) => handleError(err, [], '/v2/tag/report_type')),

			// Homepage data
			this.fetchHomePageProjects().catch((err) =>
				handleError(err, [], `/v3/collection/${FEATURED_PROJECTS_COLLECTION_ID}`),
			),
			this.client
				.request<Labrinth.Search.v2.SearchResults>('/search', {
					api: 'labrinth',
					version: 2,
					method: 'GET',
					params: { limit: '3', query: 'create', index: 'relevance' },
				})
				.catch((err) => handleError(err, {} as Labrinth.Search.v2.SearchResults, '/v2/search')),
			this.client.labrinth.collections
				.get(PRIDE_COLLECTION_ID)
				.then((collection) => collection.projects ?? [])
				.catch((err) => handleError(err, [], `/v3/collection/${PRIDE_COLLECTION_ID}`)),

			// Internal billing/mural endpoints
			this.client.labrinth.billing_internal
				.getProducts()
				.catch((err) => handleError(err, [], '/_internal/billing/products')),
			this.client
				.request<{ bankDetails: Record<string, { bankNames: string[] }> }>('/mural/bank-details', {
					api: 'labrinth',
					version: 'internal',
					method: 'GET',
				})
				.catch((err) => handleError(err, null, '/_internal/mural/bank-details')),

			// ISO3166 country and subdivision data
			this.client.iso3166.data
				.build()
				.catch((err) => handleError(err, { countries: [], subdivisions: {} }, 'iso3166/data')),

			// Payout methods for tremendous ID mapping
			this.client
				.request<Labrinth.State.PayoutMethodInfo[]>('/payout/methods', {
					api: 'labrinth',
					version: 3,
					method: 'GET',
				})
				.catch((err) => handleError(err, [], '/v3/payout/methods')),

			// Global configuration
			this.client
				.request<{ tax_compliance_thresholds: Record<string, number> }>('/globals', {
					api: 'labrinth',
					version: 'internal',
					method: 'GET',
				})
				.catch((err) => handleError(err, null, '/_internal/globals')),
		])

		const homePageNotifs = await this.fetchHomePageNotifVersions(homePageProjects).catch((err) =>
			handleError(err, [] as Labrinth.Versions.v2.Version[], '/v2/versions'),
		)

		const tremendousIdMap = Object.fromEntries(
			(payoutMethods as Labrinth.State.PayoutMethodInfo[])
				.filter((m) => m.type === 'tremendous')
				.map((m) => [m.id, { name: m.name, image_url: m.image_logo_url }]),
		)

		return {
			categories,
			loaders,
			gameVersions,
			donationPlatforms,
			reportTypes,
			homePageProjects,
			homePageSearch,
			homePageNotifs,
			prideProjectIds,
			products,
			// Always emit a value: `undefined` is dropped by JSON.stringify, and consumers
			// import these keys by name from the generated state.
			muralBankDetails: muralBankDetails?.bankDetails ?? {},
			tremendousIdMap,
			countries: iso3166Data.countries,
			subdivisions: iso3166Data.subdivisions,
			taxComplianceThresholds: globals?.tax_compliance_thresholds ?? {},
			errors,
		}
	}
}
