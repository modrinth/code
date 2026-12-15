//! Major install stages box their futures at entry so callers do not embed
//! the full stage state. Keep large awaited operations behind these boundaries.

#![deny(clippy::large_futures)]

pub(crate) mod control;
pub(crate) mod diagnostics;
pub mod events;
pub mod model;
pub mod recovery;
pub mod runner;
mod shared_instance;
pub mod store;

pub use events::InstallProgressReporter;
pub use model::{
    ContentUpdateSelection, InstallErrorContext, InstallErrorView,
    InstallInstanceIcon, InstallJavaStep, InstallJobEventKind, InstallJobKind,
    InstallJobSnapshot, InstallJobStatus, InstallJobSupportDetails,
    InstallModpackPreview, InstallPhaseDetails, InstallPhaseId,
    InstallPostInstallEdit, InstallProgress, InstallProgressSecondary,
    InstallRequest, SharedInstanceExternalFileData, SharedInstanceInstallData,
    SharedInstanceInstallModpack, SharedInstanceRemovedFile,
};
pub use runner::{
    bulk_update_content, cancel_job, create_instance, create_modpack_instance,
    create_shared_instance, dismiss_job, duplicate_instance, get_job,
    import_instance, install_existing_instance,
    install_pack_to_existing_instance, job_support_details,
    job_support_paste_url, list_jobs, pause_job, resume_job, retry_job,
    set_job_support_paste_url, update_shared_instance,
};
pub(crate) use shared_instance::instance_has_shared_file;
