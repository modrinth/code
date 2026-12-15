-- Indexes created by hand on production. The existence check comes first because
-- CREATE INDEX IF NOT EXISTS still waits for a ShareLock on the table.
DO $$
DECLARE
    missing record;
BEGIN
    FOR missing IN
        SELECT definition
        FROM (VALUES
            ('charges_parent_charge_id_idx', $ddl$CREATE INDEX charges_parent_charge_id_idx ON public.charges USING btree (parent_charge_id)$ddl$),
            ('charges_subscription_id_idx', $ddl$CREATE INDEX charges_subscription_id_idx ON public.charges USING btree (subscription_id)$ddl$),
            ('charges_user_id_idx', $ddl$CREATE INDEX charges_user_id_idx ON public.charges USING btree (user_id)$ddl$),
            ('collections_mods_mod_id_idx', $ddl$CREATE INDEX collections_mods_mod_id_idx ON public.collections_mods USING btree (mod_id)$ddl$),
            ('collections_user_id_idx', $ddl$CREATE INDEX collections_user_id_idx ON public.collections USING btree (user_id)$ddl$),
            ('dependencies_dependency_id', $ddl$CREATE INDEX dependencies_dependency_id ON public.dependencies USING btree (dependency_id)$ddl$),
            ('dependencies_mod_dependency_id_idx', $ddl$CREATE INDEX dependencies_mod_dependency_id_idx ON public.dependencies USING btree (mod_dependency_id)$ddl$),
            ('idx_files_url', $ddl$CREATE INDEX idx_files_url ON public.files USING btree (url)$ddl$),
            ('idx_hashes_hash', $ddl$CREATE INDEX idx_hashes_hash ON public.hashes USING btree (hash)$ddl$),
            ('idx_paf_basename', $ddl$CREATE INDEX idx_paf_basename ON public.project_attribution_files USING btree (split_part(name, '/'::text, '-1'::integer))$ddl$),
            ('mod_follows_mod_id_idx', $ddl$CREATE INDEX mod_follows_mod_id_idx ON public.mod_follows USING btree (mod_id)$ddl$),
            ('mods_gallery_image_url_idx', $ddl$CREATE INDEX mods_gallery_image_url_idx ON public.mods_gallery USING btree (image_url)$ddl$),
            ('mods_links_joining_mod_id', $ddl$CREATE INDEX mods_links_joining_mod_id ON public.mods_links USING btree (joining_mod_id)$ddl$),
            ('mods_organization_id', $ddl$CREATE INDEX mods_organization_id ON public.mods USING btree (organization_id)$ddl$),
            ('mods_team_id', $ddl$CREATE INDEX mods_team_id ON public.mods USING btree (team_id)$ddl$),
            ('organizations_team_id', $ddl$CREATE INDEX organizations_team_id ON public.organizations USING btree (team_id)$ddl$),
            ('payouts_values_user_id_date_available_idx', $ddl$CREATE INDEX payouts_values_user_id_date_available_idx ON public.payouts_values USING btree (user_id, date_available)$ddl$),
            ('team_members_team_id', $ddl$CREATE INDEX team_members_team_id ON public.team_members USING btree (team_id)$ddl$),
            ('team_members_user_id', $ddl$CREATE INDEX team_members_user_id ON public.team_members USING btree (user_id)$ddl$),
            ('threads_messages_author_id_idx', $ddl$CREATE INDEX threads_messages_author_id_idx ON public.threads_messages USING btree (author_id)$ddl$),
            ('threads_messages_thread_id_idx', $ddl$CREATE INDEX threads_messages_thread_id_idx ON public.threads_messages USING btree (thread_id)$ddl$),
            ('users_github_id_idx', $ddl$CREATE INDEX users_github_id_idx ON public.users USING btree (github_id)$ddl$),
            ('users_lower_username', $ddl$CREATE INDEX users_lower_username ON public.users USING btree (lower((username)::text))$ddl$),
            ('versions_mod_id_date_published', $ddl$CREATE INDEX versions_mod_id_date_published ON public.versions USING btree (mod_id, date_published DESC)$ddl$),
            ('versions_status_idx', $ddl$CREATE INDEX versions_status_idx ON public.versions USING btree (status) WHERE (requested_status IS NOT NULL)$ddl$)
        ) AS indexes (name, definition)
        WHERE to_regclass(format('public.%I', name)) IS NULL
    LOOP
        EXECUTE missing.definition;
    END LOOP;
END
$$;
