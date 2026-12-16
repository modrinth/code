CREATE INDEX project_history_review_outcome_occurred_at_idx
  ON project_history (occurred_at)
  WHERE delta ->> 'kind' = 'change_review_outcome';
