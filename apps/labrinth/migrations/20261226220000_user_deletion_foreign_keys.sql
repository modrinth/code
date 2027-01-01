alter table campaign_donations
	drop constraint campaign_donations_user_id_fkey,
	add constraint campaign_donations_user_id_fkey
		foreign key (user_id) references users(id) on delete set null;

alter table project_attribution_groups
	drop constraint project_attribution_groups_attributed_by_fkey,
	add constraint project_attribution_groups_attributed_by_fkey
		foreign key (attributed_by) references users(id) on delete set null;

alter table moderation_external_licenses
	drop constraint moderation_external_licenses_inserted_by_fkey,
	add constraint moderation_external_licenses_inserted_by_fkey
		foreign key (inserted_by) references users(id) on delete set null,
	drop constraint moderation_external_licenses_updated_by_fkey,
	add constraint moderation_external_licenses_updated_by_fkey
		foreign key (updated_by) references users(id) on delete set null;

alter table moderation_external_files
	drop constraint moderation_external_files_inserted_by_fkey,
	add constraint moderation_external_files_inserted_by_fkey
		foreign key (inserted_by) references users(id) on delete set null,
	drop constraint moderation_external_files_updated_by_fkey,
	add constraint moderation_external_files_updated_by_fkey
		foreign key (updated_by) references users(id) on delete set null;

-- tax records must keep the original user ID after the user is deleted
alter table users_compliance
	drop constraint users_compliance_user_id_fkey;
