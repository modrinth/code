use crate::ErrorKind;
use crate::api::pack::install_from::CreatePackLocation;
use crate::event::InstancePayloadType;
use crate::event::emit::emit_instance;
use crate::install::InstallPostInstallEdit;
use crate::install::runner::linked_version;
use crate::state::{
    CacheBehaviour, CachedEntry, ContentSourceKind, InstanceLink,
    InstanceMetadata, ProjectType, State,
};
use crate::util::fetch;
use anyhow::bail;
use modrinth_content_management::{
    ContentType, ResolutionPreferences, ResolveContentPlan,
};
use std::path::Path;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct InstallProjectWithDependenciesRequest {
    pub project_id: String,
    pub version_id: Option<String>,
    pub content_type: ContentType,
    #[serde(default)]
    pub selected: ResolutionPreferences,
}

#[tracing::instrument]
pub async fn update_project(
    instance_id: &str,
    project_path: &str,
    skip_send_event: Option<bool>,
) -> crate::Result<String> {
    let state = State::get().await?;
    ensure_shared_instance_can_modify_project(
        instance_id,
        project_path,
        &state,
    )
    .await?;
    ensure_project_not_frozen(instance_id, project_path, &state).await?;
    let path = crate::state::instances::commands::update_project(
        instance_id,
        project_path,
        &state,
    )
    .await?;
    if super::synced_packs::is_pack_path(project_path)
        || super::synced_packs::is_pack_path(&path)
    {
        super::synced_packs::reconcile_after_content_change(instance_id).await;
    }
    if !skip_send_event.unwrap_or(false) {
        emit_instance(instance_id, InstancePayloadType::Edited).await?;
    }

    Ok(path)
}

#[tracing::instrument]
pub async fn add_project_from_version(
    instance_id: &str,
    version_id: &str,
    reason: fetch::DownloadReason,
    dependent_on_version_id: Option<String>,
) -> crate::Result<String> {
    let state = State::get().await?;
    ensure_instance_content_unlocked(instance_id, &state).await?;
    let project_path =
        crate::state::instances::commands::add_project_from_version(
            instance_id,
            version_id,
            reason,
            dependent_on_version_id,
            crate::state::ContentSourceKind::Local,
            &state,
        )
        .await?;
    super::synced_packs::sync_new_pack(instance_id, &project_path).await;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(project_path)
}

#[tracing::instrument]
pub async fn install_project_with_dependencies(
    instance_id: &str,
    request: InstallProjectWithDependenciesRequest,
) -> crate::Result<ResolveContentPlan> {
    let state = State::get().await?;
    let metadata = super::get::get(instance_id)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    ensure_metadata_content_unlocked(&metadata)?;
    let plan = crate::state::instances::commands::resolve_install_plan(
        instance_id,
        crate::state::instances::commands::InstanceInstallProjectRequest {
            project_id: request.project_id,
            version_id: request.version_id,
            content_type: request.content_type,
            selected: request.selected,
        },
        &state,
    )
    .await?;

    let instance_id = metadata.instance.id;
    let project_ids = plan_project_ids(&plan);
    let install_plan = plan.clone();
    tokio::spawn(async move {
        let result = async {
			let paths = crate::state::instances::commands::install_resolved_content_plan(
				&instance_id,
				&install_plan,
				&state,
			).await?;
			for path in paths {
				super::synced_packs::sync_new_pack(&instance_id, &path).await;
			}
			Ok::<(), crate::Error>(())
		}.await;
        match result {
            Ok(()) => {
                if let Err(error) = emit_instance(
                    &instance_id,
                    InstancePayloadType::ContentInstallFinished {
                        project_ids: project_ids.clone(),
                    },
                )
                .await
                {
                    tracing::error!(
                        "Failed to emit content install finished event: {error}"
                    );
                }
                if let Err(error) =
                    emit_instance(&instance_id, InstancePayloadType::Edited)
                        .await
                {
                    tracing::error!(
                        "Failed to emit instance edited event after content install: {error}"
                    );
                }
            }
            Err(error) => {
                if let Err(emit_error) = emit_instance(
                    &instance_id,
                    InstancePayloadType::ContentInstallFailed {
                        project_ids,
                        message: error.to_string(),
                    },
                )
                .await
                {
                    tracing::error!(
                        "Failed to emit content install failed event: {emit_error}"
                    );
                }
            }
        }
    });

    Ok(plan)
}

fn plan_project_ids(plan: &ResolveContentPlan) -> Vec<String> {
    let mut project_ids = Vec::with_capacity(plan.dependencies.len() + 1);
    project_ids.push(plan.primary.project_id.clone());
    project_ids.extend(
        plan.dependencies
            .iter()
            .map(|dependency| dependency.project_id.clone()),
    );
    project_ids
}

#[tracing::instrument]
pub async fn switch_project_version_with_dependencies(
    instance_id: &str,
    project_path: &str,
    version_id: &str,
) -> crate::Result<String> {
    let state = State::get().await?;
    ensure_shared_instance_can_modify_project(
        instance_id,
        project_path,
        &state,
    )
    .await?;
    ensure_project_not_frozen(instance_id, project_path, &state).await?;
    let metadata = super::get::get(instance_id)
        .await?
        .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    let path =
        crate::state::instances::commands::switch_project_version_with_dependencies(
            instance_id,
            project_path,
            version_id,
            &state,
        )
        .await?;
    if super::synced_packs::is_pack_path(project_path)
        || super::synced_packs::is_pack_path(&path)
    {
        super::synced_packs::reconcile_after_content_change(instance_id).await;
    }
    emit_instance(&metadata.instance.id, InstancePayloadType::Edited).await?;

    Ok(path)
}

#[tracing::instrument]
pub async fn add_project_from_path(
    instance_id: &str,
    path: &Path,
    project_type: Option<ProjectType>,
) -> crate::Result<String> {
    let state = State::get().await?;
    ensure_instance_content_unlocked(instance_id, &state).await?;
    let project_path =
        crate::state::instances::commands::add_project_from_path(
            instance_id,
            path,
            project_type,
            &state,
        )
        .await?;
    super::synced_packs::sync_new_pack(instance_id, &project_path).await;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(project_path)
}

#[tracing::instrument]
pub async fn is_file_on_modrinth(path: &Path) -> crate::Result<bool> {
    let state = State::get().await?;
    let (_, hash) = fetch::sha1_file_async(path).await?;
    let files = CachedEntry::get_file_many(
        &[&hash],
        Some(CacheBehaviour::Bypass),
        &state.pool,
        &state.api_semaphore,
    )
    .await?;

    Ok(!files.is_empty())
}

#[tracing::instrument]
pub async fn toggle_disable_project(
    instance_id: &str,
    project: &str,
    desired_enabled: Option<bool>,
) -> crate::Result<String> {
    let state = State::get().await?;
    ensure_shared_instance_can_modify_project(instance_id, project, &state)
        .await?;
    let res = crate::state::instances::commands::toggle_disable_project(
        instance_id,
        project,
        desired_enabled,
        &state,
    )
    .await?;
    if super::synced_packs::is_pack_path(project) {
        super::synced_packs::reconcile_after_content_change(instance_id).await;
    }
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(res)
}

#[tracing::instrument]
pub async fn remove_project(
    instance_id: &str,
    project: &str,
) -> crate::Result<()> {
    let state = State::get().await?;
    ensure_shared_instance_can_modify_project(instance_id, project, &state)
        .await?;
    crate::state::instances::commands::remove_project(
        instance_id,
        project,
        &state,
    )
    .await?;
    if super::synced_packs::is_pack_path(project) {
        super::synced_packs::reconcile_after_content_change(instance_id).await;
    }
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(())
}

#[tracing::instrument]
pub async fn set_project_locked(
    instance_id: &str,
    project: &str,
    locked: bool,
) -> crate::Result<()> {
    let state = State::get().await?;
    ensure_shared_instance_can_modify_project(instance_id, project, &state)
        .await?;
    crate::state::instances::commands::set_project_locked(
        instance_id,
        project,
        locked,
        &state,
    )
    .await?;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;

    Ok(())
}

async fn ensure_shared_instance_can_modify_project(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<()> {
    let metadata = crate::state::instances::commands::get_instance_metadata(
        instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    ensure_metadata_content_unlocked(&metadata)?;
    if !metadata
        .shared_instance
        .is_some_and(|attachment| attachment.role.is_member())
    {
        return Ok(());
    }

    let source_kind =
        crate::state::instances::commands::content_source_kind_for_project_path(
            instance_id,
            project_path,
            state,
        )
        .await?;
    if source_kind.is_some_and(ContentSourceKind::is_shared_instance_managed) {
        bail!(ErrorKind::InputError(
            "shared instance managed content cannot be changed directly"
                .to_string(),
        ));
    }

    Ok(())
}

async fn ensure_project_not_frozen(
    instance_id: &str,
    project_path: &str,
    state: &State,
) -> crate::Result<()> {
    if crate::state::instances::commands::is_project_locked(
        instance_id,
        project_path,
        state,
    )
    .await?
    {
        bail!(ErrorKind::InputError(
            "frozen content cannot change versions; unfreeze it first"
                .to_string(),
        ));
    }

    Ok(())
}

#[tracing::instrument]
pub async fn update_managed_modrinth_version(
    instance_id: &str,
    version_id: &str,
) -> crate::Result<crate::install::InstallJobSnapshot> {
    let state = State::get().await?;
    let metadata = crate::state::instances::commands::get_instance_metadata(
        instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    ensure_metadata_content_unlocked(&metadata)?;

    let (location, post_install_edit) =
        managed_modpack_update(&metadata, version_id)?;
    crate::install::install_pack_to_existing_instance(
        metadata.instance.id,
        location,
        post_install_edit,
    )
    .await
}

fn managed_modpack_update(
    metadata: &InstanceMetadata,
    version_id: &str,
) -> crate::Result<(CreatePackLocation, Option<InstallPostInstallEdit>)> {
    let post_install_edit = match &metadata.link {
        InstanceLink::ServerProjectModpack {
            server_project_id,
            content_project_id,
            ..
        } => Some(InstallPostInstallEdit {
            name: Some(metadata.instance.name.clone()),
            icon_path: Some(metadata.instance.icon_path.clone()),
            link: Some(InstanceLink::ServerProjectModpack {
                server_project_id: server_project_id.clone(),
                content_project_id: content_project_id.clone(),
                content_version_id: version_id.to_string(),
            }),
        }),
        InstanceLink::SharedInstance {
            modpack_project_id, ..
        } => Some(InstallPostInstallEdit {
            link: Some(InstanceLink::SharedInstance {
                modpack_project_id: modpack_project_id.clone(),
                modpack_version_id: Some(version_id.to_string()),
            }),
            ..Default::default()
        }),
        _ => None,
    };
    let (project_id, _) =
        linked_version(metadata, post_install_edit.as_ref(), None)?
            .ok_or_else(|| unmanaged_pack_error(&metadata.instance.id))?;

    Ok((
        CreatePackLocation::FromVersionId {
            project_id: project_id.to_string(),
            version_id: version_id.to_string(),
            title: metadata.instance.name.clone(),
            icon_url: None,
        },
        post_install_edit,
    ))
}

#[tracing::instrument]
pub async fn repair_managed_modrinth(
    instance_id: &str,
) -> crate::Result<crate::install::InstallJobSnapshot> {
    let state = State::get().await?;
    let metadata = crate::state::instances::commands::get_instance_metadata(
        instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    ensure_metadata_content_unlocked(&metadata)?;

    let post_install_edit = match &metadata.link {
        crate::state::InstanceLink::ServerProjectModpack { .. } => {
            Some(crate::install::InstallPostInstallEdit {
                name: Some(metadata.instance.name.clone()),
                icon_path: Some(metadata.instance.icon_path.clone()),
                link: Some(metadata.link.clone()),
            })
        }
        _ => None,
    };

    let (project_id, version_id) = match &metadata.link {
        crate::state::InstanceLink::ModrinthModpack {
            project_id,
            version_id,
        } => (project_id.clone(), version_id.clone()),
        crate::state::InstanceLink::ServerProjectModpack {
            content_project_id,
            content_version_id,
            ..
        } => (content_project_id.clone(), content_version_id.clone()),
        _ => bail!(unmanaged_pack_error(&metadata.instance.id)),
    };

    crate::install::install_pack_to_existing_instance(
        metadata.instance.id,
        crate::api::pack::install_from::CreatePackLocation::FromVersionId {
            project_id,
            version_id,
            title: metadata.instance.name.clone(),
            icon_url: None,
        },
        post_install_edit,
    )
    .await
}

fn unmanaged_pack_error(instance_id: &str) -> ErrorKind {
    ErrorKind::InputError(format!(
        "instance {instance_id} is not a managed Modrinth pack, or has been disconnected"
    ))
}

async fn ensure_instance_content_unlocked(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let metadata = crate::state::instances::commands::get_instance_metadata(
        instance_id,
        &state.pool,
    )
    .await?
    .ok_or(ErrorKind::InputError("unknown instance".to_string()))?;
    ensure_metadata_content_unlocked(&metadata)
}

pub(super) fn ensure_metadata_content_unlocked(
    metadata: &crate::state::InstanceMetadata,
) -> crate::Result<()> {
    if metadata.content_locked {
        bail!(quarantined_content_error());
    }

    ensure_installation_content_unlocked(metadata.instance.install_stage)
}

pub(super) fn ensure_installation_content_unlocked(
    stage: crate::state::InstanceInstallStage,
) -> crate::Result<()> {
    if matches!(
        stage,
        crate::state::InstanceInstallStage::MinecraftInstalling
            | crate::state::InstanceInstallStage::PackInstalling
    ) && crate::install::control::CURRENT_INSTALL
        .try_with(|_| ())
        .is_err()
    {
        bail!(ErrorKind::InputError(
            "content cannot be changed while this instance is installing or updating"
                .to_string(),
        ));
    }
    Ok(())
}

fn quarantined_content_error() -> ErrorKind {
    ErrorKind::InputError(
        "content in quarantined instances cannot be changed".to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::pack::install_from::ensure_shared_pack_target;
    use crate::state::instances::adapters::sqlite::instance_rows;
    use crate::state::{SharedInstanceRole, get_instance};
    use sqlx::SqlitePool;

    async fn shared_pack() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO instances (id, path, applied_content_set_id, install_stage,
                launcher_feature_version, name, created, modified)
             VALUES ('local', 'test', 'set', 'installed', 'none', 'Test', 1, 1);
             INSERT INTO instance_content_sets (id, instance_id, name, source_kind,
                status, game_version, loader, created, modified)
             VALUES ('set', 'local', 'Default', 'shared_instance', 'available',
                '1.21', 'vanilla', 1, 1);
             INSERT INTO instance_links (instance_id, link_kind, modrinth_project_id,
                modrinth_version_id, shared_instance_id, shared_instance_role,
                shared_instance_linked_user_id, shared_instance_restored_from_remote)
             VALUES ('local', 'shared_instance', 'pack', 'v1', 'remote', 'owner', 'user', 1);",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn shared_pack_update_preserves_attachment_and_local_copy() {
        let pool = shared_pack().await;
        for duplicate in [false, true] {
            if duplicate {
                sqlx::query("UPDATE instance_links SET modrinth_version_id = 'v1',
                    shared_instance_id = NULL, shared_instance_role = NULL,
                    shared_instance_linked_user_id = NULL, shared_instance_restored_from_remote = 0")
                    .execute(&pool).await.unwrap();
            }
            let before = get_instance("local", &pool).await.unwrap().unwrap();
            let (location, edit) =
                managed_modpack_update(&before, "v2").unwrap();
            assert!(matches!(location, CreatePackLocation::FromVersionId {
                ref project_id, ref version_id, ..
            } if project_id == "pack" && version_id == "v2"));
            assert_eq!(
                linked_version(&before, edit.as_ref(), Some(&location))
                    .unwrap(),
                Some(("pack", "v1"))
            );
            let link = edit.unwrap().link.unwrap();
            ensure_shared_pack_target(&link, "pack", "v2").unwrap();
            let mut tx = pool.begin().await.unwrap();
            instance_rows::upsert_instance_link("local", &link, &mut tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            let after = get_instance("local", &pool).await.unwrap().unwrap();
            assert!(matches!(after.link, InstanceLink::SharedInstance {
                modpack_project_id: Some(project), modpack_version_id: Some(version),
            } if project == "pack" && version == "v2"));
            if duplicate {
                assert!(after.shared_instance.is_none());
            } else {
                let attachment = after.shared_instance.unwrap();
                assert_eq!(attachment.id, "remote");
                assert_eq!(attachment.role, SharedInstanceRole::Owner);
                assert_eq!(attachment.linked_user_id.as_deref(), Some("user"));
                assert!(attachment.restored_from_remote);
            }
        }
    }

    fn version_source(project: &str, version: &str) -> CreatePackLocation {
        CreatePackLocation::FromVersionId {
            project_id: project.into(),
            version_id: version.into(),
            title: "Test".into(),
            icon_url: None,
        }
    }

    #[tokio::test]
    async fn shared_pack_update_rejects_wrong_resolved_version() {
        let pool = shared_pack().await;
        let metadata = get_instance("local", &pool).await.unwrap().unwrap();
        let (source, edit) = managed_modpack_update(&metadata, "v2").unwrap();
        assert_eq!(
            linked_version(&metadata, edit.as_ref(), Some(&source)).unwrap(),
            Some(("pack", "v1"))
        );
        let target = edit.unwrap().link.unwrap();
        assert!(ensure_shared_pack_target(&target, "other", "v2").is_err());
        assert!(ensure_shared_pack_target(&target, "pack", "v3").is_err());
    }

    #[tokio::test]
    async fn shared_pack_update_rejects_mismatched_sources_before_cleanup() {
        let pool = shared_pack().await;
        let mut metadata = get_instance("local", &pool).await.unwrap().unwrap();
        let (location, edit) = managed_modpack_update(&metadata, "v2").unwrap();
        for source in [
            version_source("other", "v2"),
            version_source("pack", "v3"),
            CreatePackLocation::FromFile {
                path: "other.mrpack".into(),
            },
        ] {
            assert!(
                linked_version(&metadata, edit.as_ref(), Some(&source))
                    .is_err()
            );
        }
        metadata.link = InstanceLink::SharedInstance {
            modpack_project_id: Some("changed-while-queued".into()),
            modpack_version_id: Some("v1".into()),
        };
        assert!(
            linked_version(&metadata, edit.as_ref(), Some(&location)).is_err()
        );
    }

    #[tokio::test]
    async fn shared_pack_update_rejects_members_and_missing_ids() {
        let pool = shared_pack().await;
        let mut metadata = get_instance("local", &pool).await.unwrap().unwrap();
        let (location, edit) = managed_modpack_update(&metadata, "v2").unwrap();
        for role in [Some("member"), None] {
            sqlx::query("UPDATE instance_links SET shared_instance_role = ?")
                .bind(role)
                .execute(&pool)
                .await
                .unwrap();
            let member = get_instance("local", &pool).await.unwrap().unwrap();
            assert!(managed_modpack_update(&member, "v2").is_err());
            assert!(
                linked_version(&member, edit.as_ref(), Some(&location))
                    .is_err()
            );
        }
        assert!(managed_modpack_update(&metadata, "").is_err());
        for (project, version) in [
            (None, Some("v1")),
            (Some("pack"), None),
            (Some(" "), Some("v1")),
            (Some("pack"), Some("")),
        ] {
            metadata.link = InstanceLink::SharedInstance {
                modpack_project_id: project.map(str::to_owned),
                modpack_version_id: version.map(str::to_owned),
            };
            assert!(managed_modpack_update(&metadata, "v2").is_err());
            assert!(
                linked_version(&metadata, edit.as_ref(), Some(&location))
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn members_can_repair_plain_and_server_packs_but_not_change_versions()
    {
        let pool = shared_pack().await;
        let mut metadata = get_instance("local", &pool).await.unwrap().unwrap();
        for link in [
            InstanceLink::ModrinthModpack {
                project_id: "pack".into(),
                version_id: "v1".into(),
            },
            InstanceLink::ServerProjectModpack {
                server_project_id: "server".into(),
                content_project_id: "pack".into(),
                content_version_id: "v1".into(),
            },
        ] {
            metadata.link = link;
            metadata.shared_instance.as_mut().unwrap().role =
                SharedInstanceRole::Owner;
            let (repair, edit) =
                managed_modpack_update(&metadata, "v1").unwrap();
            let (update, change) =
                managed_modpack_update(&metadata, "v2").unwrap();
            metadata.shared_instance.as_mut().unwrap().role =
                SharedInstanceRole::Member;
            assert!(managed_modpack_update(&metadata, "v2").is_err());
            assert!(
                linked_version(&metadata, change.as_ref(), Some(&update))
                    .is_err()
            );
            assert_eq!(
                linked_version(&metadata, edit.as_ref(), Some(&repair))
                    .unwrap(),
                Some(("pack", "v1"))
            );
        }
    }

    #[tokio::test]
    async fn member_repairs_require_the_original_pack_identity() {
        let pool = shared_pack().await;
        let mut metadata = get_instance("local", &pool).await.unwrap().unwrap();
        metadata.shared_instance.as_mut().unwrap().role =
            SharedInstanceRole::Member;
        let plain = InstanceLink::ModrinthModpack {
            project_id: "pack".into(),
            version_id: "v1".into(),
        };
        let server = |server: &str, content: &str, version: &str| {
            InstanceLink::ServerProjectModpack {
                server_project_id: server.into(),
                content_project_id: content.into(),
                content_version_id: version.into(),
            }
        };
        let repair = |metadata: &InstanceMetadata,
                      project: &str,
                      link: Option<InstanceLink>| {
            let edit = link.map(|link| InstallPostInstallEdit {
                link: Some(link),
                ..Default::default()
            });
            linked_version(
                metadata,
                edit.as_ref(),
                Some(&version_source(project, "v1")),
            )
            .map(|version| version.is_some())
        };
        assert!(repair(&metadata, "pack", None).is_err());
        metadata.link = plain.clone();
        assert!(repair(&metadata, "pack", None).unwrap());
        assert!(repair(&metadata, "other", None).is_err());
        assert!(
            repair(&metadata, "pack", Some(server("server", "pack", "v1")))
                .is_err()
        );

        metadata.link = server("server", "pack", "v1");
        assert!(repair(&metadata, "server", None).unwrap());
        assert!(
            repair(&metadata, "pack", Some(metadata.link.clone())).unwrap()
        );
        assert!(repair(&metadata, "other", None).is_err());
        assert!(
            repair(&metadata, "other", Some(metadata.link.clone())).is_err()
        );
        for changed in [
            plain,
            server("other", "pack", "v1"),
            server("server", "other", "v1"),
            server("server", "pack", "v2"),
        ] {
            assert!(repair(&metadata, "pack", Some(changed)).is_err());
        }
    }

    #[tokio::test]
    async fn managed_pack_update_keeps_plain_and_server_links_distinct() {
        let pool = shared_pack().await;
        let mut metadata = get_instance("local", &pool).await.unwrap().unwrap();
        metadata.shared_instance = None;
        metadata.link = InstanceLink::ModrinthModpack {
            project_id: "plain".into(),
            version_id: "v1".into(),
        };
        let (location, edit) = managed_modpack_update(&metadata, "v2").unwrap();
        assert!(matches!(location, CreatePackLocation::FromVersionId {
            project_id, version_id, ..
        } if project_id == "plain" && version_id == "v2"));
        assert!(edit.is_none());
        metadata.link = InstanceLink::ServerProjectModpack {
            server_project_id: "server".into(),
            content_project_id: "content".into(),
            content_version_id: "v1".into(),
        };
        let (location, edit) = managed_modpack_update(&metadata, "v2").unwrap();
        assert!(matches!(location, CreatePackLocation::FromVersionId {
            project_id, version_id, ..
        } if project_id == "content" && version_id == "v2"));
        let edit = edit.unwrap();
        assert_eq!(edit.name.as_deref(), Some("Test"));
        assert_eq!(edit.icon_path, Some(None));
        assert!(
            matches!(edit.link, Some(InstanceLink::ServerProjectModpack {
            server_project_id, content_project_id, content_version_id,
        }) if server_project_id == "server" && content_project_id == "content" && content_version_id == "v2")
        );
    }
}
