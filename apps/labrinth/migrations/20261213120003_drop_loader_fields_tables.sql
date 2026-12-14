-- Completes 20261013133423_delete_loader_fields, whose body was commented out
-- and run by hand on production.
DO $$
BEGIN
    IF to_regclass('public.minecraft_mod_components_migration') IS NOT NULL THEN
        UPDATE versions v
        SET components = jsonb_set(v.components, '{minecraft_mod}', staged.component)
        FROM minecraft_mod_components_migration staged
        WHERE v.id = staged.version_id;
    END IF;
END
$$;

DROP TABLE IF EXISTS minecraft_mod_components_migration;
DROP TABLE IF EXISTS version_fields;
DROP TABLE IF EXISTS loader_fields_loaders;
DROP TABLE IF EXISTS loader_fields;
DROP TABLE IF EXISTS loader_field_enum_values;
DROP TABLE IF EXISTS loader_field_enums;
DROP TABLE IF EXISTS loaders_project_types_games;
DROP TABLE IF EXISTS games;
