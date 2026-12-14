-- Aligns migrations with production. Each step checks the catalog first so it
-- takes no table lock where production already matches.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_constraint WHERE conname = 'loaders_loader_key' AND conrelid = 'public.loaders'::regclass) THEN
        ALTER TABLE loaders DROP CONSTRAINT loaders_loader_key;
    END IF;

    IF EXISTS (SELECT 1 FROM information_schema.columns WHERE table_schema = 'public' AND table_name = 'versions' AND column_name = 'author_id' AND column_default IS NOT NULL) THEN
        ALTER TABLE versions ALTER COLUMN author_id DROP DEFAULT;
    END IF;

    -- Used by moderation tooling outside this repository.
    IF to_regclass('public.mods_project_types') IS NULL THEN
        CREATE VIEW mods_project_types AS
         WITH config AS (
                 SELECT ARRAY['server'::text, 'datapack'::text, 'plugin'::text, 'resourcepack'::text, 'shader'::text, 'other'::text, 'modpack'::text, 'mod'::text] AS priority
                )
         SELECT m.id,
            m.team_id,
            m.name,
            m.summary,
            m.published,
            m.downloads,
            m.icon_url,
            m.updated,
            m.license_url,
            m.slug,
            m.description,
            m.follows,
            m.moderation_message,
            m.moderation_message_body,
            m.approved,
            m.license,
            m.status,
            m.requested_status,
            m.webhook_sent,
            m.color,
            m.queued,
            m.monetization_status,
            m.organization_id,
            m.raw_icon_url,
            m.side_types_migration_review_status,
            m.text_id,
            m.text_id_lower,
            m.components,
            t.primary_type,
            COALESCE(t.all_types, '{}'::text[]) AS all_types
           FROM mods m
             CROSS JOIN config c
             LEFT JOIN LATERAL ( SELECT c.priority[min(array_position(c.priority, pt.name::text))] AS primary_type,
                    array_agg(DISTINCT pt.name::text) FILTER (WHERE pt.name IS NOT NULL) AS all_types
                   FROM versions v
                     LEFT JOIN loaders_versions lv ON v.id = lv.version_id
                     LEFT JOIN loaders_project_types lpt ON lpt.joining_loader_id = lv.loader_id
                     LEFT JOIN project_types pt ON pt.id = lpt.joining_project_type_id
                  WHERE v.mod_id = m.id) t ON true;
    END IF;
END
$$;
