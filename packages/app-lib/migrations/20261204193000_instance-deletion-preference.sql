ALTER TABLE settings
ADD COLUMN move_deleted_instances_to_trash INTEGER NOT NULL DEFAULT 1;
