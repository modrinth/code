import type { Labrinth } from '../types'

export interface ProjectFlagModule {
	name: string
	script: string
	created_by: number | null
	created_at: string
	updated_by: number | null
	updated_at: string
}

export type ListProjectFlagModulesParams = {
	limit?: number
	offset?: number
}

export type SaveProjectFlagModuleRequest = Pick<ProjectFlagModule, 'name' | 'script'>

export type ProjectFlagContextField =
	| 'title'
	| 'summary'
	| 'description'
	| 'links'
	| 'slug'
	| 'license'
	| 'categories'
	| 'additional_categories'
	| 'gallery_titles'
	| 'gallery_descriptions'
	| 'version_names'
	| 'version_numbers'
	| 'version_changelogs'
	| 'filenames'
	| 'server_addresses'
	| 'disclosures'

export interface ProjectFlagDecisionQuestion {
	question: string
	include_context: ProjectFlagContextField[]
}

export interface ProjectFlagRuleParams {
	expression: string
	scan_files_for: Record<string, string>
	decision_questions: Record<string, ProjectFlagDecisionQuestion>
}

export interface ProjectFlagRule {
	id: string
	name: string
	created_by: number | null
	created_at: string
	updated_by: number | null
	updated_at: string
	params: ProjectFlagRuleParams
	/** Disabled rules are excluded from the next run and deployment. */
	enabled: boolean
	deployment_status: 'current' | 'outdated' | 'not_deployed'
}

export type ListProjectFlagRulesParams = {
	limit?: number
	offset?: number
}

export interface CreateProjectFlagRuleRequest {
	name: string
	params: Omit<ProjectFlagRuleParams, 'scan_files_for' | 'decision_questions'> & {
		scan_files_for?: Record<string, string>
		decision_questions?: Record<string, ProjectFlagDecisionQuestion>
	}
	/** Defaults to `true` on create; omitting it on update keeps the current value. */
	enabled?: boolean
}

export interface EvalProjectFlagRuleRequest {
	project_ids: string[]
	params: CreateProjectFlagRuleRequest['params']
	/** Identity attributed to evaluated flags, when testing a saved rule. */
	rule?: ProjectFlagRuleRef
}

export type ProjectFlagRuleSchemaResponse = Record<string, ProjectFlagValue>

export interface ProjectFlagEvaluation {
	flags: ProjectFlag[]
	log: string[]
}

export interface ProjectFlagEvaluationResult extends ProjectFlagEvaluation {
	project_id: string
	error: string | null
	/** Why AI answers may be missing, if the AI scan failed or did not finish in time. */
	ai_scan_error: string | null
}

/**
 * How a flag affects a project's automatic review outcome, from highest to lowest precedence.
 * A project receives the outcome of its highest-precedence flag.
 */
export type FlagOutcome =
	| 'manual_review_always'
	| 'reject'
	| 'manual_review_high'
	| 'withhold'
	| 'manual_review_low'

/** A comparison recorded by an older tuning run. */
export type Check = {
	param: string
	op: '>' | '>=' | '<' | '<=' | '==' | '!='
	value: number | boolean | string | null
	threshold: number | boolean | string
	passed: boolean
}

export type FlagComparison = {
	name: string
	project_value: Check['value']
	op: Check['op']
	rule_value: Check['threshold']
}

export type FlagCondition = FlagComparison | { all: FlagCondition[] } | { any: FlagCondition[] }

export type LegacyFlagCondition =
	| Check
	| { kind: 'all' | 'any'; conditions: LegacyFlagCondition[]; passed: boolean }

type SuggestedIssue = { issue_id: string; issue_toggle_ids?: string[] }

/** An issue this flag is meant to detect. A review matches when it has `issue_id` and, if `toggle_ids` is non-empty, any one of them. */
export type DetectedIssue = { issue_id: string; toggle_ids: string[] }

/** A review panel a flag is shown in, with a button that reveals it. */
export type ProjectFlagLocation = { review_panel_key: string }

export interface ProjectFlagRuleRef {
	id: string
	name: string
}

export interface ProjectFlag {
	key: string
	/** Rule that produced this flag, when known. */
	rule?: ProjectFlagRuleRef
	flag_outcome: FlagOutcome
	/**
	 * @deprecated used when not all flag outcomes were recorded in a run, and the project was not withheld or rejected.
	 */
	draft_flag_outcome?: FlagOutcome
	reason: string | null
	retain_when_resolved: boolean
	name?: string
	/** One location, or a list when the flag belongs in several review panels. */
	location?: ProjectFlagLocation | ProjectFlagLocation[]
	suggest_issue?: SuggestedIssue
	/**
	 * Issues this flag is meant to detect, for measuring precision and recall against review issues. Analysis
	 * only: it never applies or preselects issues. Empty when the flag doesn't target an issue directly; missing
	 * on flags from older rule versions.
	 */
	detects_issues?: DetectedIssue[]
	/**
	 * Raw evidence for moderators and evaluation, such as confidences, paths or matches. Rules set it
	 * freely: usually an object, but older rule versions set a plain number or text.
	 */
	evidence?: ProjectFlagValue
	flag_when?: FlagCondition | LegacyFlagCondition
	would_flag?: boolean
	/** Flat AND conditions in runs recorded before flag_when was added. */
	checks?: Check[]
	/** Candidate result in runs recorded before would_flag was added. */
	passed?: boolean
	/** Thread issues applied when this flag withholds or rejects the project. */
	apply_issues?: Labrinth.Threads.v3.NewThreadIssue[]
	[field: string]:
		| ProjectFlagValue
		| Labrinth.Threads.v3.NewThreadIssue[]
		| ProjectFlagRuleRef
		| undefined
}

export interface PersistedProjectFlag extends ProjectFlag {
	active: boolean
}

export interface ProjectFlagRunActivity {
	num_scanning: number
	num_workers: number
}

export interface ProjectFlagRunUser {
	id: string
	username: string
}

export interface ProjectFlagDeployment {
	ruleset_id: string
	deployed_by: string | null
	deployed_at: string
}

export interface ProjectFlagRunApply {
	ruleset_id: string
	total_projects: number
}

export interface ProjectFlagRun {
	id: string
	ruleset_id: string | null
	status:
		| 'completed'
		| 'failed'
		| 'canceled'
		| 'terminated'
		| 'timed_out'
		| 'continued_as_new'
		| 'unknown'
		| { running: { num_queued: number } }
	/** Projects originally queued, including projects not yet evaluated. */
	total_projects: number
	/** Completed projects, including failed evaluations and deleted-project skips. */
	num_scanned: number
	/** Successfully evaluated projects with at least one flag. */
	num_flagged: number
	/** Distinct flag violations, including retained flags and partial results from failed evaluations. */
	num_flags: number
	/** Successfully evaluated projects with no flags. */
	num_no_flags: number
	/** Projects with any project or rule error, even if also flagged. */
	num_errors: number
	/** Projects deleted before result persistence. */
	num_skipped: number
	started_by: ProjectFlagRunUser | null
	started_at: string
	completed_at: string | null
	error: string | null
}

export interface ProjectFlagRuleResult {
	flags: ProjectFlag[]
	log: string[]
	error: string | null
}

export interface ProjectFlagRunResult {
	project: {
		id: string
		title: string
		slug: string | null
		icon_url: string | null
	}
	rules: Record<string, ProjectFlagRuleResult & { name: string | null }>
	/** Snapshot evidence; inactive entries are resolved retained violations. */
	effective_flags: PersistedProjectFlag[]
	/** Distinct emitted and retained flag violations, including results with errors. */
	num_flags: number
	proposed_review_outcome: Labrinth.Projects.v3.ReviewOutcome | null
	error: string | null
	evaluated_at: string
}

export interface ProjectFlagRunResults {
	results: ProjectFlagRunResult[]
	/** Matching completed results for projects that still exist, independent of pagination. */
	total: number
	/**
	 * Projects containing each distinct effective flag key, including retained evidence and errors.
	 * Computed by the final activity and frozen in Temporal memo before completion.
	 * Null before memo publication, for historical runs without a summary, or after Temporal retention expires.
	 */
	flag_counts: Record<string, number> | null
	total_flagged: number | null
	total_by_outcome: { approved: number; withheld: number; rejected: number } | null
	total_errors: number | null
}

export interface ProjectFlagRunExportProject {
	id: string
	/** Null when the project has been deleted since the run. */
	title: string | null
	slug: string | null
	icon_url: string | null
}

export interface ProjectFlagRunExportResult extends Omit<ProjectFlagRunResult, 'project'> {
	project: ProjectFlagRunExportProject
	/** True when the project was deleted before its result was persisted; the evaluation data is unavailable. */
	skipped: boolean
}

export interface ProjectFlagRunExport {
	run: ProjectFlagRun
	/** Frozen aggregate summary; null until the run has completed. */
	summary: {
		flag_counts: Record<string, number>
		total_flagged: number
		total_by_outcome: { approved: number; withheld: number; rejected: number }
		total_errors: number
	} | null
	/** Every persisted project scan result, including skipped results for deleted projects. */
	results: ProjectFlagRunExportResult[]
}

export type TechReviewFilter = Labrinth.Moderation.Internal.TechReviewFilter

export type ProjectFlagRunResultSort =
	| 'project_name'
	| 'flag_count'
	| 'submitted'
	| 'created'
	| 'updated'
	| 'project_id'

export type ListProjectFlagRunsParams = ListProjectFlagRulesParams

export interface StartProjectFlagRunRequest {
	/** Project IDs to scan. If empty or omitted, every project in the review queue is scanned. */
	project_ids?: string[]
}

export interface ListProjectFlagRunResultsParams extends ListProjectFlagRulesParams {
	/** Server-side result ordering. Defaults to stable project ID order. */
	sort?: ProjectFlagRunResultSort
	status?: 'flagged' | 'no_flags' | 'approvable' | 'errors'
	/** Public rule ID; selects recorded evaluations and returns only this rule. */
	rule_id?: string
	/** Emitted rule flag key when rule_id is set; otherwise an effective flag key. */
	flag_key?: string
	/** Current canonical project type, derived from version loaders. */
	project_type?: string
	/** Filter by technical review queue membership. Defaults to `including`. */
	tech_review?: Labrinth.Moderation.Internal.TechReviewFilter
}

export type ProjectFlagValue =
	| null
	| boolean
	| number
	| string
	| ProjectFlagValue[]
	| { [key: string]: ProjectFlagValue }
