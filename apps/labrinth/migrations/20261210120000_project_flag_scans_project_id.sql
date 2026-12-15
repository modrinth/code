-- Cached scans had no project attribution, so existing rows cannot be
-- backfilled; the cache is repopulated by upcoming scans.
DELETE FROM project_flag_scans;

ALTER TABLE project_flag_scans
    ADD COLUMN project_id BIGINT NOT NULL,
    DROP CONSTRAINT project_flag_scans_pkey,
    ADD PRIMARY KEY (scan_kind, input_hash, model_version, project_id);

CREATE INDEX project_flag_scans_project_id_idx
    ON project_flag_scans (project_id);

ALTER TABLE threads_issues ALTER COLUMN created_by DROP NOT NULL;

CREATE INDEX project_flags_key
    ON project_flags ((what->>'key'));

ALTER TABLE project_flag_modules
    ADD COLUMN created_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    ADD COLUMN updated_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    ADD COLUMN updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP;
