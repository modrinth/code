ALTER TABLE settings
ADD COLUMN friends_requests_collapsed INTEGER NOT NULL DEFAULT FALSE CHECK (friends_requests_collapsed IN (0, 1));
