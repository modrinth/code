import starlight from '@astrojs/starlight'
import { defineConfig } from 'astro/config'
import starlightOpenAPI, { openAPISidebarGroups } from 'starlight-openapi'

// https://astro.build/config
export default defineConfig({
	site: 'https://docs.modrinth.com',
	integrations: [
		starlight({
			title: 'Modrinth Documentation',
			favicon: '/favicon.ico',
			editLink: {
				baseUrl: 'https://github.com/modrinth/code/edit/main/apps/docs/',
			},
			logo: {
				light: './src/assets/light-logo.svg',
				dark: './src/assets/dark-logo.svg',
				replacesTitle: true,
			},
			customCss: [
				'@modrinth/assets/styles/variables.css',
				'@modrinth/assets/styles/inter.css',
				'./src/styles/modrinth.css',
				'./src/styles/navigation.css',
				'./src/styles/content.css',
				'./src/styles/openapi.css',
			],
			components: {
				Header: './src/components/Header.astro',
				Hero: './src/components/Hero.astro',
				MobileMenuFooter: './src/components/MobileMenuFooter.astro',
				PageFrame: './src/components/PageFrame.astro',
				Sidebar: './src/components/Sidebar.astro',
				ThemeProvider: './src/components/ThemeProvider.astro',
				ThemeSelect: './src/components/ThemeSelect.astro',
				TwoColumnContent: './src/components/TwoColumnContent.astro',
			},
			plugins: [
				// Generate the OpenAPI documentation pages.
				starlightOpenAPI([
					{
						base: 'api',
						label: 'Modrinth API',
						schema: './public/openapi.yaml',
					},
				]),
			],
			sidebar: [
				{
					label: 'Contributing to Modrinth',
					items: [
						'contributing/getting-started',
						{
							label: 'Project setup',
							items: [
								'contributing/knossos',
								'contributing/theseus',
								'contributing/labrinth',
								'contributing/minecraft-meta',
								'contributing/minotaur',
								'contributing/docs',
							],
						},
						'contributing/frontend-work',
					],
				},
				{
					label: 'Guides',
					autogenerate: { directory: 'guide' },
				},
				// Add the generated sidebar group to the sidebar.
				...openAPISidebarGroups,
			],
		}),
	],
})
