<template>
	<div v-if="report" class="report">
		<div v-if="report.item_type === 'project'" class="item-info">
			<nuxt-link
				v-if="report.project"
				:to="`/${$getProjectTypeForUrl(report.project.project_type, report.project.loaders)}/${
					report.project.slug
				}`"
				class="iconified-stacked-link"
			>
				<Avatar :src="report.project.icon_url" size="xs" no-shadow :raised="raised" />
				<div class="stacked">
					<span class="title">{{ report.project.title }}</span>
					<span>{{
						formatProjectType(
							getProjectTypeForUrl(report.project.project_type, report.project.loaders),
						)
					}}</span>
				</div>
			</nuxt-link>
		</div>
		<div v-else-if="report.item_type === 'user'" class="item-info">
			<nuxt-link
				v-if="report.user"
				:to="`/user/${report.user.username}`"
				class="iconified-stacked-link"
			>
				<Avatar :src="report.user.avatar_url" circle size="xs" no-shadow :raised="raised" />
				<div class="stacked">
					<span class="title">{{ report.user.username }}</span>
					<span>User</span>
				</div>
			</nuxt-link>
			<div v-else class="item-info">
				<Avatar size="xs" no-shadow :raised="raised">
					<UnknownIcon />
				</Avatar>
				<span>Reported user not found: <CopyCode :text="report.item_id" /> </span>
			</div>
		</div>
		<div v-else-if="report.item_type === 'version'" class="item-info">
			<template v-if="report.version && report.project">
				<nuxt-link
					:to="`/project/${report.project.slug}/version/${report.version.id}`"
					class="iconified-link"
				>
					<Avatar size="xs" no-shadow :raised="raised">
						<VersionIcon />
					</Avatar>
					<span class="title">{{ report.version.name }}</span>
				</nuxt-link>
				of
				<nuxt-link :to="`/project/${report.project.slug}`" class="iconified-stacked-link">
					<Avatar :src="report.project.icon_url" size="xs" no-shadow :raised="raised" />
					<div class="stacked">
						<span class="title">{{ report.project.title }}</span>
						<span>{{
							formatProjectType(
								getProjectTypeForUrl(report.project.project_type, report.project.loaders),
							)
						}}</span>
					</div>
				</nuxt-link>
			</template>
		</div>
		<div v-else-if="report.item_type === 'shared-instance'" class="item-info">
			<Avatar
				v-if="report.shared_instance"
				:src="report.shared_instance.icon"
				size="xs"
				no-shadow
				:raised="raised"
				pad-transparent-corners
			/>
			<Avatar v-else size="xs" no-shadow :raised="raised">
				<BoxesIcon />
			</Avatar>
			<div class="stacked">
				<span class="title">{{ report.shared_instance?.name ?? 'Shared instance' }}</span>
				<span>
					Version {{ report.shared_instance_version_id ?? 'unknown' }} ·
					<CopyCode :text="report.item_id" />
				</span>
			</div>
		</div>
		<div v-else class="item-info">
			<Avatar size="xs" no-shadow :raised="raised">
				<UnknownIcon />
			</Avatar>
			<span>Unknown report type: {{ report.item_type }}</span>
		</div>
		<div class="report-type">
			<Badge v-if="report.closed" type="closed" />
			<Badge
				:type="
					formatMessage(messages.reportedFor, {
						type: formatReportType(formatMessage, report.report_type),
					})
				"
				color="orange"
			/>
		</div>
		<div v-if="showMessage" class="markdown-body" v-html="renderHighlightedString(report.body)" />
		<ThreadSummary
			v-if="thread"
			:thread="thread"
			class="thread-summary !bg-surface-2"
			:link="`/${moderation ? 'moderation' : 'dashboard'}/report/${report.id}`"
			:auth="auth"
		/>
		<div v-if="report.reporterUser" class="reporter-info">
			<ReportIcon class="size-[1em] shrink-0" />
			Reported by
			<span v-if="auth.user.id === report.reporterUser.id">you</span>
			<nuxt-link v-else :to="`/user/${report.reporterUser.username}`" class="iconified-link">
				<Avatar
					:src="report.reporterUser.avatar_url"
					circle
					size="xxs"
					no-shadow
					:raised="raised"
				/>
				<span>{{ report.reporterUser.username }}</span>
			</nuxt-link>
			<span>&nbsp;</span>
			<span v-tooltip="formatDateTime(report.created)">{{
				formatRelativeTime(report.created)
			}}</span>
			<CopyCode v-if="flags.developerMode" :text="report.id" class="report-id" />
		</div>
	</div>
</template>

<script setup>
import { BoxesIcon, ReportIcon, UnknownIcon, VersionIcon } from '@modrinth/assets'
import {
	Avatar,
	Badge,
	CopyCode,
	defineMessages,
	formatReportType,
	useFormatDateTime,
	useRelativeTime,
	useVIntl,
} from '@modrinth/ui'
import { formatProjectType, renderHighlightedString } from '@modrinth/utils'

import ThreadSummary from '~/components/ui/thread/ThreadSummary.vue'
import { getProjectTypeForUrl } from '~/helpers/projects.js'

const { formatMessage } = useVIntl()
const formatRelativeTime = useRelativeTime()
const formatDateTime = useFormatDateTime({
	timeStyle: 'short',
	dateStyle: 'long',
})

defineProps({
	report: {
		type: Object,
		required: true,
	},
	raised: {
		type: Boolean,
		default: false,
	},
	thread: {
		type: Object,
		default: null,
	},
	showMessage: {
		type: Boolean,
		default: true,
	},
	moderation: {
		type: Boolean,
		default: false,
	},
	auth: {
		type: Object,
		required: true,
	},
})

const flags = useFeatureFlags()

const messages = defineMessages({
	reportedFor: {
		id: 'report.reported-for',
		defaultMessage: 'Reported for {type}',
	},
})
</script>

<style scoped>
a.iconified-stacked-link {
	display: contents;

	.space {
		opacity: 0;
	}

	.title {
		font-weight: bold;
	}

	.stacked {
		display: inline-flex;
		flex-direction: column;
	}

	&:focus-visible .title,
	&:hover .title {
		text-decoration: underline;
		filter: var(--hover-filter);
	}

	&:active .title {
		filter: var(--active-filter);
	}
}

.report {
	display: flex;
	flex-direction: column;
	gap: var(--spacing-card-sm);
	flex-wrap: wrap;

	.report-type {
		grid-area: type;
		display: flex;
		flex-direction: row;
		gap: var(--spacing-card-sm);
		margin-top: var(--spacing-card-xs);
	}

	.item-info {
		display: flex;
		align-items: center;
		gap: var(--spacing-card-xs);
		color: var(--color-contrast);
		grid-area: title;

		img,
		.avatar {
			margin-right: var(--spacing-card-xs);
		}
	}

	.markdown-body {
		grid-area: body;
		max-width: 100%;
	}

	.reporter-info {
		grid-area: reporter;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--spacing-card-xs);
		color: var(--color-text-secondary);

		img {
			margin-right: var(--spacing-card-xs);
		}

		a {
			display: inline-flex;
			align-items: center;
			gap: var(--spacing-card-xs);
		}
	}

	.action {
		grid-area: action;
	}

	.thread-summary {
		grid-area: summary;
	}

	&:not(:last-child) {
		margin-bottom: var(--spacing-card-md);
	}

	.report-id {
		margin-left: var(--spacing-card-sm);
	}
}
</style>
