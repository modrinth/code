<script setup lang="ts">
import { ExternalIcon } from '@modrinth/assets'
import { ButtonLink, defineMessages, NewsArticleCard, useVIntl } from '@modrinth/ui'
import { useQuery } from '@tanstack/vue-query'
import { watch } from 'vue'

import { newsArticlesQueryOptions } from './queries'

const { formatMessage } = useVIntl()
const messages = defineMessages({
	news: {
		id: 'app.news.title',
		defaultMessage: 'News',
	},
	viewAllNews: {
		id: 'app.news.view-all',
		defaultMessage: 'View all news',
	},
})

const { data: news, error } = useQuery({
	...newsArticlesQueryOptions(),
	select: (articles) => articles.slice(0, 4),
})

watch(error, (error) => {
	if (error) console.error('Failed to fetch news articles', error)
})
</script>

<template>
	<section v-if="news && news.length > 0" class="px-4 py-2">
		<div class="mb-2 flex h-6 items-center">
			<h3 class="m-0 min-w-0 truncate text-base font-semibold text-contrast">
				{{ formatMessage(messages.news) }}
			</h3>
		</div>
		<div class="flex flex-col gap-4">
			<NewsArticleCard v-for="item in news" :key="item.path" :article="item" />
		</div>
		<div class="mt-4 flex justify-center">
			<ButtonLink type="colored" color="brand" href="https://modrinth.com/news" target="_blank">
				{{ formatMessage(messages.viewAllNews) }}
				<ExternalIcon />
			</ButtonLink>
		</div>
	</section>
</template>
