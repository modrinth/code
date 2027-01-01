-- Existing rows stay `NULL`, since it is unknown when they were last updated.
ALTER TABLE payout_restrictions
    ADD COLUMN updated_at TIMESTAMPTZ;

ALTER TABLE payout_restrictions
    ALTER COLUMN updated_at SET DEFAULT now();
