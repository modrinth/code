DELETE FROM project_flag_run_results;

CREATE TABLE project_flag_runs (
    id             BIGINT      PRIMARY KEY,
    ruleset_id     UUID        NOT NULL REFERENCES project_flag_rulesets(id),
    total_projects BIGINT      NOT NULL,
    project_ids    BIGINT[]    NOT NULL DEFAULT '{}'::bigint[],
    started_by     BIGINT      REFERENCES users(id) ON DELETE SET NULL,
    started_at     TIMESTAMPTZ NOT NULL,
    completed_at   TIMESTAMPTZ,
    flag_counts    JSONB       NOT NULL DEFAULT '{}'::jsonb,
    total_flagged  BIGINT      NOT NULL DEFAULT 0,
    total_approved BIGINT      NOT NULL DEFAULT 0,
    total_withheld BIGINT      NOT NULL DEFAULT 0,
    total_errors   BIGINT      NOT NULL DEFAULT 0
);

ALTER TABLE project_flag_run_results
    DROP COLUMN run_id;

ALTER TABLE project_flag_run_results
    ADD COLUMN run_id BIGINT REFERENCES project_flag_runs(id) ON DELETE CASCADE;

CREATE UNIQUE INDEX project_flag_run_results_run_project
    ON project_flag_run_results (run_id, project_id);

ALTER TABLE project_flags
    DROP COLUMN run_id;

ALTER TABLE project_flags
    ADD COLUMN run_id BIGINT REFERENCES project_flag_runs(id) ON DELETE SET NULL;

CREATE INDEX project_flags_run_id ON project_flags (run_id);

CREATE TABLE project_scheduled_outcomes (
    project_id    BIGINT      PRIMARY KEY REFERENCES mods(id) ON DELETE CASCADE,
    queued        TIMESTAMPTZ,
    outcome       TEXT,
    blocked       BOOLEAN     NOT NULL DEFAULT FALSE,
    scheduled_for TIMESTAMPTZ
);

CREATE INDEX project_scheduled_outcomes_due
    ON project_scheduled_outcomes (scheduled_for)
    WHERE outcome IS NOT NULL AND NOT blocked;
