pub mod admin;
pub mod analytics_event;
pub mod attribution;
pub mod billing;
pub mod blocked_users;
pub mod campaign;
pub mod delphi;
pub mod external_notifications;
pub mod flows;
pub mod gdpr;
pub mod globals;
pub mod gotenberg;
pub mod medal;
pub mod moderation;
pub mod mural;
pub mod pats;
pub mod privacy;
pub mod search;
pub mod server_ping;
pub mod session;
pub mod statuses;
pub mod tokens;

pub use super::ApiError;
use super::SecurityAddon;
use super::v3::oauth_clients;
use crate::util::cors::default_cors;
use actix_web::web;

pub fn config(cfg: &mut web::ServiceConfig) {
    cfg.service(
        web::scope("/_internal")
            .wrap(default_cors())
            .configure(admin::config)
            .configure(blocked_users::config)
            .configure(privacy::config)
            .configure(session::config)
            .configure(flows::config)
            .configure(pats::config)
            .configure(tokens::config)
            .configure(oauth_clients::config)
            .service(
                web::scope("/analytics-event")
                    .configure(analytics_event::config),
            )
            .service(web::scope("/moderation").configure(moderation::config))
            .service(web::scope("/campaign").configure(campaign::config))
            .service(web::scope("/search-management").configure(search::config))
            .service(web::scope("/globals").configure(globals::config))
            .service(web::scope("/server-ping").configure(server_ping::config))
            .service(web::scope("/attribution").configure(attribution::config))
            .configure(billing::config)
            .configure(delphi::config)
            .configure(external_notifications::config)
            .configure(gdpr::config)
            .configure(gotenberg::config)
            .configure(medal::config)
            .configure(mural::config)
            .configure(statuses::config),
    );
}

#[derive(utoipa::OpenApi)]
#[openapi(
	info(
		title = "Internal API (UNSTABLE)",
		version = "internal",
		description = include_str!("../../api_internal_description.md"),
	),
	paths(
		blocked_users::block_status,
		privacy::invite_privacy_status,
		admin::force_reindex,
		admin::force_reindex_project,
		session::list,
		session::delete,
		session::refresh,
		flows::init,
		flows::auth_callback,
		flows::exchange_login_code,
		flows::create_oauth_account,
		flows::discord_community_link,
		flows::delete_auth_provider,
		flows::validate_create_account_with_password,
		flows::create_account_with_password,
		flows::login_password,
		flows::login_2fa,
		flows::begin_2fa_flow,
		flows::finish_2fa_flow,
		flows::remove_2fa,
		flows::reset_password_begin,
		flows::change_password,
		flows::set_email,
		flows::resend_verify_email,
		flows::verify_email,
		flows::subscribe_newsletter,
		flows::get_newsletter_subscription_status,
		flows::register_passkey_start,
		flows::register_passkey_finish,
		flows::authenticate_passkey_start,
		flows::authenticate_passkey_finish,
		flows::list_passkeys,
		flows::rename_passkey,
		flows::delete_passkey,
		pats::get_pats,
		pats::create_pat,
		pats::edit_pat,
		pats::delete_pat,
		tokens::revoke_self,

        moderation::get_project_auto_approve,
		moderation::project_flag::module::list_modules,
		moderation::project_flag::module::get_module,
		moderation::project_flag::module::create_module,
		moderation::project_flag::module::update_module,
		moderation::project_flag::module::delete_module,
		moderation::project_flag::project::get_project_flags,
				moderation::project_flag::project::get_project_context,
		moderation::project_flag::rule::list_runs,
				moderation::project_flag::rule::get_run_activity,
		moderation::project_flag::rule::list_run_results,
		moderation::project_flag::rule::get_run_json,
		moderation::project_flag::rule::start_run,
		moderation::project_flag::rule::apply_run,
		moderation::project_flag::rule::delete_run,
		moderation::project_flag::rule::eval_rule,
		moderation::project_flag::rule::list_rules,
		moderation::project_flag::rule::get_rule_schema,
		moderation::project_flag::rule::get_rule,
		moderation::project_flag::rule::create_rule,
		moderation::project_flag::rule::update_rule,
		moderation::project_flag::rule::delete_rule,

		moderation::copyright_archives::list,
		moderation::copyright_archives::create,
		moderation::copyright_archives::replace,
		moderation::copyright_archives::delete,

		moderation::get_projects,
		moderation::get_project_ids,
		moderation::get_project_meta,
		moderation::set_project_meta,
		moderation::acquire_lock,
		moderation::override_lock,
		moderation::get_lock_status,
		moderation::release_lock,
		moderation::release_lock_beacon,
		moderation::delete_all_locks,
		moderation::tech_review::get_issue,
		moderation::tech_review::get_report,
		moderation::tech_review::search_projects,
		moderation::tech_review::global::search_global_issue_details,
		moderation::tech_review::global::get_global_issue_detail,
		moderation::tech_review::rules::get_rules,
		moderation::tech_review::rules::test_rule,
		moderation::tech_review::rules::get_rule_affected_details,
		moderation::tech_review::rules::create_rule,
		moderation::tech_review::rules::update_rule,
		moderation::tech_review::rules::delete_rule,
		moderation::tech_review::rules_scan::get_rule_schema,
		moderation::tech_review::rules_scan::get_detail_rule_input,
		moderation::tech_review::rules_scan::scan_rules,
		moderation::tech_review::get_project_report,
		moderation::tech_review::submit_report,
		moderation::tech_review::update_issue_details,
		moderation::tech_review::update_global_issue_details,
		moderation::external_license::search,
		moderation::external_license::lookup,
		moderation::external_license::get_by_sha1,
		moderation::external_license::get_by_sha1_bulk,
		moderation::external_license::add_file,
		moderation::external_license::reassign_file,
		moderation::external_license::update_license,
		admin::user_credentials::force_password_reset,
		admin::user_credentials::reset_2fa,
		moderation::user_restrictions::restrict_user,
		moderation::user_restrictions::unrestrict_user,
		admin::user_lock::lock_user,
		admin::user_lock::unlock_user,
		admin::user_payout_restriction::get_payout_restriction,
		admin::user_payout_restriction::set_payout_restriction,
		admin::user_payout_restriction::delete_payout_restriction,
		admin::user_sessions::revoke_user_sessions,
		admin::pats::lookup_pat,
		admin::pats::revoke_pat,
		campaign::tiltify_webhook,
		campaign::pride_26,
		search::tasks,
		search::tasks_cancel,
		globals::get_globals,
		server_ping::ping_minecraft_java,
		attribution::scan,
		attribution::list,
		attribution::update_group,
		attribution::delete_groups,
		attribution::delete_all_groups,
		attribution::assign,
		attribution::split,
		billing::products,
		billing::subscriptions,
		billing::refund_charge,
		billing::reprocess_charge_tax,
		billing::edit_subscription,
		billing::user_customer,
		billing::charges,
		billing::add_payment_method_flow,
		billing::edit_payment_method,
		billing::remove_payment_method,
		billing::payment_methods,
		billing::active_servers,
		billing::update_subscriptions::update_many,
		billing::initiate_payment,
		billing::stripe_webhook,
		billing::credit,
		delphi::ingest_report,
		delphi::_run,
		delphi::get_file,
		delphi::version,
		delphi::issue_type_schema,
		external_notifications::create,
		external_notifications::create_email_sync,
		external_notifications::remove,
		external_notifications::send_custom_email,
		gdpr::export,
		gotenberg::success_callback,
		gotenberg::error_callback,
		medal::verify,
		medal::redeem,
		mural::get_bank_details,
		statuses::ws_init,
		analytics_event::analytics_event_create,
		analytics_event::analytics_event_edit,
		analytics_event::analytics_event_delete,
	),
	modifiers(&InternalPathModifier, &SecurityAddon)
)]
pub struct ApiDoc;

struct InternalPathModifier;

impl utoipa::Modify for InternalPathModifier {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        super::prefix_openapi_paths(openapi, "/_internal", |path| {
            path.starts_with("/v3/")
        });
    }
}
