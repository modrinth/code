use super::client::*;
use super::content::remote_shared_content;
use super::publish::*;
use super::types::*;
use super::*;
use std::collections::BTreeMap;

const CONFIG_HASH_CONCURRENCY: usize = 16;

struct SharedContentSnapshot {
    version_ids: Vec<String>,
    external_files: BTreeSet<ExternalFileKey>,
    configuration: ContentSetConfiguration,
}

pub(super) async fn shared_instance_update_diffs(
    metadata: &crate::state::InstanceMetadata,
    version: &InstanceVersionResponse,
    config_files: &[ExternalFileResponse],
    state: &State,
) -> crate::Result<Vec<SharedInstanceUpdateDiff>> {
    let before_configuration = local_configuration(metadata);
    let after_configuration = remote_configuration(version);
    let is_owner = metadata
        .shared_instance
        .as_ref()
        .is_some_and(|attachment| !attachment.role.is_member());
    let (version_ids, external_files) =
        current_shared_content(metadata, is_owner, state).await?;
    let before = SharedContentSnapshot {
        version_ids,
        external_files,
        configuration: before_configuration,
    };
    let (version_ids, external_files) =
        remote_shared_content(version, state).await?;
    let after = SharedContentSnapshot {
        version_ids,
        external_files,
        configuration: after_configuration,
    };

    let mut diffs = shared_content_diffs(
        &before,
        &after,
        &HashSet::new(),
        &HashSet::new(),
        &BTreeSet::new(),
        CommonExternalFilePolicy::AssumeUpdated,
        state,
    )
    .await?;
    let config_file_names =
        changed_config_files(&metadata.instance.id, config_files, state)
            .await?;
    if !config_file_names.is_empty() {
        diffs.push(SharedInstanceUpdateDiff {
            type_: SharedInstanceUpdateDiffType::ConfigFilesUpdated,
            project_id: None,
            project_name: None,
            file_name: None,
            current_version_name: None,
            new_version_name: None,
            config_file_count: Some(config_file_names.len()),
            config_file_names,
            disabled: false,
        });
    }
    Ok(diffs)
}

/// Shared config files that differ from the instance's copy on disk. Files the
/// server sent without a hash, or that cannot be checked, count as changed.
async fn changed_config_files(
    instance_id: &str,
    config_files: &[ExternalFileResponse],
    state: &State,
) -> crate::Result<Vec<String>> {
    use futures::StreamExt;

    let config_files = config_files
        .iter()
        .filter(|file| file.file_type == CONFIG_FILE_TYPE)
        .collect::<Vec<_>>();
    if config_files.is_empty() {
        return Ok(Vec::new());
    }
    let writer =
        crate::api::instance::InstanceFileWriter::new(state, instance_id)
            .await?;
    let checks = config_files
        .into_iter()
        .map(|file| changed_config_file_name(&writer, state, file))
        .collect::<Vec<_>>();
    let mut changed = futures::stream::iter(checks)
        .buffer_unordered(CONFIG_HASH_CONCURRENCY)
        .filter_map(std::future::ready)
        .collect::<Vec<_>>()
        .await;
    changed.sort();
    Ok(changed)
}

async fn changed_config_file_name(
    writer: &crate::api::instance::InstanceFileWriter,
    state: &State,
    file: &ExternalFileResponse,
) -> Option<String> {
    let Some(file_size) =
        file.file_size.and_then(|size| u64::try_from(size).ok())
    else {
        return Some(file.file_name.clone());
    };
    let is_current = crate::install::instance_has_shared_file(
        writer,
        state,
        &file.file_name,
        file_size,
        file.sha1.as_deref(),
    )
    .await
    .unwrap_or(false);
    (!is_current).then(|| file.file_name.clone())
}

pub(super) async fn shared_instance_publish_diffs(
    metadata: &crate::state::InstanceMetadata,
    version: &InstanceVersionResponse,
    snapshot: &CurrentPublishSnapshot,
    state: &State,
) -> crate::Result<Vec<SharedInstanceUpdateDiff>> {
    let before_configuration = remote_configuration(version);
    let after_configuration = local_configuration(metadata);
    let (version_ids, external_files) =
        remote_shared_content(version, state).await?;
    let before = SharedContentSnapshot {
        version_ids,
        external_files,
        configuration: before_configuration,
    };
    let after = SharedContentSnapshot {
        version_ids: snapshot
            .effective_version_ids
            .iter()
            .filter(|id| {
                after_configuration.modpack_version_id.as_deref()
                    != Some(id.as_str())
            })
            .cloned()
            .collect(),
        external_files: snapshot
            .external_files
            .iter()
            .map(|file| {
                shared_external_file_key(&file.file_type, &file.file_name)
            })
            .collect::<crate::Result<_>>()?,
        configuration: after_configuration,
    };
    shared_content_diffs(
        &before,
        &after,
        &snapshot.disabled_project_ids,
        &snapshot.disabled_version_ids.iter().cloned().collect(),
        &snapshot.disabled_external_files,
        CommonExternalFilePolicy::AssumeUnchanged,
        state,
    )
    .await
}

fn local_configuration(
    metadata: &crate::state::InstanceMetadata,
) -> ContentSetConfiguration {
    ContentSetConfiguration {
        modpack_version_id: shared_modpack_id(&metadata.link)
            .filter(|id| !id.is_empty()),
        game_version: metadata.applied_content_set.game_version.clone(),
        loader: LoaderReference {
            name: metadata.applied_content_set.loader.as_str().to_string(),
            version: metadata.applied_content_set.loader_version.clone(),
        },
    }
}

fn remote_configuration(
    version: &InstanceVersionResponse,
) -> ContentSetConfiguration {
    ContentSetConfiguration {
        modpack_version_id: version
            .modpack_id
            .clone()
            .filter(|id| !id.is_empty()),
        game_version: version.game_version.clone(),
        loader: LoaderReference {
            name: version.loader.as_str().to_string(),
            version: Some(version.loader_version.clone()),
        },
    }
}

async fn shared_configuration_diffs(
    changes: Vec<ConfigurationDiff>,
    state: &State,
) -> Vec<SharedInstanceUpdateDiff> {
    let mut diffs = Vec::new();
    for change in changes {
        match change {
            ConfigurationDiff::Modpack(Change::Added { after }) => {
                diffs.push(configuration_diff(
                    SharedInstanceUpdateDiffType::ModpackLinked,
                    None,
                    shared_modpack_version_label(Some(&after), state).await,
                ))
            }
            ConfigurationDiff::Modpack(Change::Removed { before }) => diffs
                .push(configuration_diff(
                    SharedInstanceUpdateDiffType::ModpackUnlinked,
                    shared_modpack_version_label(Some(&before), state).await,
                    None,
                )),
            ConfigurationDiff::Modpack(Change::Updated { before, after }) => {
                let current =
                    shared_modpack_version_details(&before, state).await;
                let new = shared_modpack_version_details(&after, state).await;
                let project_name = new
                    .as_ref()
                    .and_then(|details| details.project_name.clone())
                    .or_else(|| {
                        current
                            .as_ref()
                            .and_then(|details| details.project_name.clone())
                    });
                diffs.push(SharedInstanceUpdateDiff {
                    type_: SharedInstanceUpdateDiffType::ModpackUpdated,
                    project_id: None,
                    project_name,
                    file_name: None,
                    current_version_name: current
                        .map(|details| details.version_name),
                    new_version_name: new.map(|details| details.version_name),
                    config_file_count: None,
                    config_file_names: Vec::new(),
                    disabled: false,
                });
            }
            ConfigurationDiff::GameVersion(change) => {
                diffs.push(configuration_diff(
                    SharedInstanceUpdateDiffType::GameVersionUpdated,
                    change.before().cloned(),
                    change.after().cloned(),
                ))
            }
            ConfigurationDiff::Loader(change) => {
                diffs.push(configuration_diff(
                    SharedInstanceUpdateDiffType::LoaderUpdated,
                    change.before().map(shared_loader_label),
                    change.after().map(shared_loader_label),
                ))
            }
        }
    }
    diffs
}

pub(super) fn configuration_diff(
    type_: SharedInstanceUpdateDiffType,
    current_version_name: Option<String>,
    new_version_name: Option<String>,
) -> SharedInstanceUpdateDiff {
    SharedInstanceUpdateDiff {
        type_,
        project_id: None,
        project_name: None,
        file_name: None,
        current_version_name,
        new_version_name,
        config_file_count: None,
        config_file_names: Vec::new(),
        disabled: false,
    }
}

pub(super) async fn shared_modpack_version_label(
    version_id: Option<&str>,
    state: &State,
) -> Option<String> {
    let version_id = version_id?;
    let details = shared_modpack_version_details(version_id, state).await?;

    Some(match details.project_name {
        Some(project_name) => {
            format!("{project_name} {}", details.version_name)
        }
        None => details.version_name,
    })
}

struct SharedModpackVersionDetails {
    project_name: Option<String>,
    version_name: String,
}

async fn shared_modpack_version_details(
    version_id: &str,
    state: &State,
) -> Option<SharedModpackVersionDetails> {
    let Some(version) = CachedEntry::get_version(
        version_id,
        Some(CacheBehaviour::Bypass),
        &state.pool,
        &state.api_semaphore,
    )
    .await
    .ok()
    .flatten() else {
        return Some(SharedModpackVersionDetails {
            project_name: None,
            version_name: version_id.to_string(),
        });
    };
    let project = CachedEntry::get_project(
        &version.project_id,
        Some(CacheBehaviour::Bypass),
        &state.pool,
        &state.api_semaphore,
    )
    .await
    .ok()
    .flatten();

    Some(SharedModpackVersionDetails {
        project_name: Some(
            project.map(|project| project.title).unwrap_or(version.name),
        ),
        version_name: version.version_number,
    })
}

fn shared_loader_label(loader: &LoaderReference) -> String {
    let loader_name = match loader.name.as_str() {
        "vanilla" => "Vanilla",
        "forge" => "Forge",
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "neoforge" => "NeoForge",
        name => name,
    };
    match loader.version.as_deref() {
        Some(version) => format!("{loader_name} {version}"),
        None => loader_name.to_string(),
    }
}

/// Missing historical versions appear as removals so owners can publish a
/// revision that replaces them, even without their project metadata.
async fn shared_content_diffs(
    before: &SharedContentSnapshot,
    after: &SharedContentSnapshot,
    removed_disabled_project_ids: &HashSet<String>,
    removed_disabled_version_ids: &HashSet<String>,
    removed_disabled_external_files: &BTreeSet<ExternalFileKey>,
    common_external_files: CommonExternalFilePolicy,
    state: &State,
) -> crate::Result<Vec<SharedInstanceUpdateDiff>> {
    let (before_versions, after_versions) = tokio::try_join!(
        shared_versions_by_id(&before.version_ids, state),
        shared_versions_by_id(&after.version_ids, state),
    )?;
    let mut diff = diff_content_sets(
        &ContentSetSnapshot {
            projects: BTreeMap::default(),
            external_files: before.external_files.clone(),
        },
        &ContentSetSnapshot {
            projects: BTreeMap::default(),
            external_files: after.external_files.clone(),
        },
        &ContentSetDiffOptions {
            common_external_files,
        },
    )
    .with_additional(diff_configuration(
        &before.configuration,
        &after.configuration,
    ));
    let project_ids = before_versions
        .values()
        .chain(after_versions.values())
        .map(|version| version.project_id.clone())
        .collect::<BTreeSet<_>>();
    for project_id in project_ids {
        let removed = before_versions
            .values()
            .filter(|version| {
                version.project_id == project_id
                    && !after_versions.contains_key(&version.id)
            })
            .map(|version| version.id.clone())
            .collect::<BTreeSet<_>>();
        let added = after_versions
            .values()
            .filter(|version| {
                version.project_id == project_id
                    && !before_versions.contains_key(&version.id)
            })
            .map(|version| version.id.clone())
            .collect::<BTreeSet<_>>();
        // Only pair an unambiguous replacement; preserve every other version change.
        if removed.len() == 1 && added.len() == 1 {
            diff.content.push(ContentSetDiffEntry::Project {
                project_id,
                change: Change::Updated {
                    before: removed.into_iter().next().unwrap(),
                    after: added.into_iter().next().unwrap(),
                },
            });
        } else {
            for before in removed {
                diff.content.push(ContentSetDiffEntry::Project {
                    project_id: project_id.clone(),
                    change: Change::Removed { before },
                });
            }
            for after in added {
                diff.content.push(ContentSetDiffEntry::Project {
                    project_id: project_id.clone(),
                    change: Change::Added { after },
                });
            }
        }
    }
    let resolved_before_ids = before_versions
        .values()
        .map(|version| version.id.as_str())
        .collect::<HashSet<_>>();
    let missing_before_ids = before
        .version_ids
        .iter()
        .filter(|id| {
            !resolved_before_ids.contains(id.as_str())
                && !after.version_ids.contains(id)
        })
        .collect::<BTreeSet<_>>();
    if !diff.has_changes() && missing_before_ids.is_empty() {
        return Ok(Vec::new());
    }
    let project_ids = diff
        .content
        .iter()
        .filter_map(|entry| match entry {
            ContentSetDiffEntry::Project { project_id, .. } => {
                Some(project_id.clone())
            }
            ContentSetDiffEntry::ExternalFile { .. } => None,
        })
        .collect::<HashSet<_>>();
    let project_names = shared_project_names(&project_ids, state).await?;
    let mut content_diffs = missing_before_ids
        .into_iter()
        .map(|id| SharedInstanceUpdateDiff {
            type_: SharedInstanceUpdateDiffType::Removed,
            project_id: None,
            project_name: Some(id.clone()),
            file_name: None,
            current_version_name: Some(id.clone()),
            new_version_name: None,
            config_file_count: None,
            config_file_names: Vec::new(),
            disabled: false,
        })
        .collect::<Vec<_>>();
    for entry in diff.content {
        match entry {
            ContentSetDiffEntry::Project { project_id, change } => {
                let disabled = change.kind() == ContentSetDiffKind::Removed
                    && (removed_disabled_project_ids.contains(&project_id)
                        || change.before().is_some_and(|id| {
                            removed_disabled_version_ids.contains(id)
                        }));
                content_diffs.push(SharedInstanceUpdateDiff {
                    type_: shared_update_diff_type(change.kind()),
                    project_name: Some(
                        project_names
                            .get(&project_id)
                            .cloned()
                            .unwrap_or_else(|| project_id.clone()),
                    ),
                    current_version_name: change.before().map(|id| {
                        before_versions
                            .get(id)
                            .map(|version| version.version_number.clone())
                            .unwrap_or_else(|| id.clone())
                    }),
                    new_version_name: change.after().map(|id| {
                        after_versions
                            .get(id)
                            .map(|version| version.version_number.clone())
                            .unwrap_or_else(|| id.clone())
                    }),
                    project_id: Some(project_id),
                    file_name: None,
                    config_file_count: None,
                    config_file_names: Vec::new(),
                    disabled,
                });
            }
            ContentSetDiffEntry::ExternalFile { file, kind } => {
                let disabled = kind == ContentSetDiffKind::Removed
                    && removed_disabled_external_files.contains(&file);
                content_diffs.push(SharedInstanceUpdateDiff {
                    type_: shared_update_diff_type(kind),
                    project_id: None,
                    project_name: None,
                    file_name: Some(file.path),
                    current_version_name: None,
                    new_version_name: None,
                    config_file_count: None,
                    config_file_names: Vec::new(),
                    disabled,
                });
            }
        }
    }
    content_diffs.sort_by(|a, b| {
        a.project_name
            .as_deref()
            .or(a.file_name.as_deref())
            .cmp(&b.project_name.as_deref().or(b.file_name.as_deref()))
    });
    let mut diffs = shared_configuration_diffs(diff.additional, state).await;
    diffs.extend(content_diffs);
    Ok(diffs)
}

fn shared_update_diff_type(
    kind: ContentSetDiffKind,
) -> SharedInstanceUpdateDiffType {
    match kind {
        ContentSetDiffKind::Added => SharedInstanceUpdateDiffType::Added,
        ContentSetDiffKind::Removed => SharedInstanceUpdateDiffType::Removed,
        ContentSetDiffKind::Updated => SharedInstanceUpdateDiffType::Updated,
    }
}

pub(super) fn shared_external_file_key(
    file_type: &str,
    path: &str,
) -> crate::Result<ExternalFileKey> {
    Ok(ExternalFileKey {
        content_type: file_type.parse().map_err(
            |error: modrinth_content_management::Error| {
                crate::ErrorKind::InputError(error.to_string())
            },
        )?,
        path: path.to_string(),
    })
}
