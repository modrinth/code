use crate::state::{ProjectType, file_hash_cache_key, file_modified_at_ns};
use crate::util::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ScannedContentFile {
    pub relative_path: String,
    pub file_name: String,
    pub enabled: bool,
    pub size: u64,
    pub hash_cache_key: String,
    pub is_symlink: bool,
    pub has_linked_parent: bool,
}

pub(crate) async fn scan_content_files(
    instances_dir: &Path,
    instance_path: &str,
) -> crate::Result<Vec<ScannedContentFile>> {
    scan_project_folders(instances_dir, instance_path, ProjectType::iterator())
        .await
}

pub(crate) async fn scan_project_folders(
    instances_dir: &Path,
    instance_path: &str,
    types: impl Iterator<Item = ProjectType> + Send + 'static,
) -> crate::Result<Vec<ScannedContentFile>> {
    let instances_dir = instances_dir.to_owned();
    let instance_path = instance_path.to_owned();

    io::read_batch(move |fs| {
        scan_projects(fs, &instances_dir, &instance_path, types)
    })
    .await
}

fn scan_projects(
    fs: &io::ReadIo,
    instances_dir: &Path,
    instance_path: &str,
    types: impl Iterator<Item = ProjectType>,
) -> crate::Result<Vec<ScannedContentFile>> {
    crate::state::content_store::validate_instance_path(instance_path)?;

    let instance_full_path = instances_dir.join(instance_path);
    let instance_dir = io::canonicalize(instance_full_path)?;
    let linked_instance =
        instance_dir != io::canonicalize(instances_dir)?.join(instance_path);

    let mut files = Vec::new();

    for project_type in types {
        let folder = project_type.get_folder();
        let folder_path = instance_dir.join(folder);
        let Some(folder_metadata) =
            fs.symlink_metadata_if_exists(&folder_path)?
        else {
            continue;
        };
        let has_linked_parent =
            linked_instance || folder_metadata.file_type().is_symlink();

        for entry in fs.read_dir(&folder_path)? {
            let path = entry?.path();

            let Some(file_name) =
                path.file_name().and_then(|value| value.to_str())
            else {
                continue;
            };

            if !is_scannable_project_file(project_type, file_name) {
                continue;
            }

            let metadata = fs.metadata(&path)?;
            if !metadata.is_file() {
                continue;
            }
            let is_symlink = fs.symlink_metadata(&path)?.is_symlink();
            let size = metadata.len();
            let modified_at_ns = file_modified_at_ns(&metadata)?;

            let relative_path = format!("{folder}/{file_name}");
            let hash_cache_key = file_hash_cache_key(
                size,
                modified_at_ns,
                &format!("{instance_path}/{relative_path}"),
            );

            files.push(ScannedContentFile {
                has_linked_parent,
                relative_path,
                file_name: file_name.to_string(),
                enabled: !file_name.ends_with(".disabled"),
                size,
                hash_cache_key,
                is_symlink,
            });
        }
    }

    Ok(files)
}

pub(crate) fn project_type_from_relative_path(
    relative_path: &str,
) -> Option<ProjectType> {
    ProjectType::get_from_parent_folder(PathBuf::from(relative_path))
}

fn is_scannable_project_file(
    project_type: ProjectType,
    file_name: &str,
) -> bool {
    let Some(extension) = Path::new(file_name.trim_end_matches(".disabled"))
        .extension()
        .and_then(|ext| ext.to_str())
    else {
        return false;
    };

    match project_type {
        ProjectType::Mod => extension.eq_ignore_ascii_case("jar"),
        ProjectType::DataPack
        | ProjectType::ResourcePack
        | ProjectType::ShaderPack => {
            extension.eq_ignore_ascii_case("zip")
                || extension.eq_ignore_ascii_case("jar")
        }
    }
}
