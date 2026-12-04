CREATE TABLE pending_instance_removals (
    instance_id TEXT PRIMARY KEY NOT NULL REFERENCES instances(id) ON DELETE CASCADE,
    trash_nonce BLOB
);
