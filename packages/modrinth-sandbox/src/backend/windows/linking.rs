use std::{
    fs::{self},
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use uuid::Uuid;

use super::appcontainer::strip_verbatim_prefix;

/// Links a target path inside real_root into sandbox_root
/// e.g. if we have $HOME\test, it will be linked to $SANDBOXHOME\test
/// All paths are assumed to be canonical
pub fn try_link_from_real_to_sandbox(
    target: &Path,
    real_root: &Path,
    sandbox_root: &Path,
) -> Result<()> {
    let Some(relative) = relative_to(target, real_root) else {
        return Ok(());
    };
    let Some(name) = relative.file_name() else {
        return Ok(());
    };
    let Some(relative_parent) = relative.parent() else {
        return Ok(());
    };
    if sandbox_root.starts_with(&target) {
        return Ok(()); // This would be an infinite loop
    }
    if !target.is_dir() {
        return Ok(()); // Only directories can be linked
    }

    let link = sandbox_root.join(&relative);
    if link.canonicalize().is_ok_and(|path| path == target) {
        return Ok(()); // Already linked
    }

    // Replace links left by an earlier launch, otherwise we would be modifying
    // the real folder that they point to
    let mut directory = sandbox_root.to_path_buf();
    for component in relative_parent.components() {
        directory.push(component);
        _ = junction::delete(&directory);
        if let Err(err) = fs::create_dir(&directory)
            && err.kind() != ErrorKind::AlreadyExists
        {
            return Err(err).with_context(|| format!("creating {directory:?}"));
        }
    }

    let canonicalized_directory =
        directory.canonicalize().context("canonicalizing parent")?;
    if canonicalized_directory != directory {
        bail!(
            "refusing to link, canonicalized directory {:?} didn't match expected directory {:?}",
            canonicalized_directory,
            directory
        );
    }

    _ = junction::delete(&link);
    match fs::remove_dir(&link) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        // Keep anything that was saved before the folder was granted
        Err(_) => {
            let mut backup_name = name.to_owned();
            backup_name.push(format!("-backup-{}", Uuid::now_v7()));
            fs::rename(&link, link.with_file_name(backup_name))
                .with_context(|| format!("backing up {link:?}"))?;
        }
    }

    dbg!(&target, &link);
    junction::create(&strip_verbatim_prefix(&target), &link)
        .inspect_err(|_| {
            _ = junction::delete(&link);
        })
        .context("creating junction")
}

fn relative_to(path: &Path, base: &Path) -> Option<PathBuf> {
    let path = strip_verbatim_prefix(path);
    let base = strip_verbatim_prefix(base);

    let mut components = path.components();
    for base_component in base.components() {
        let component = components.next()?;
        if component.as_os_str().to_string_lossy().to_lowercase()
            != base_component.as_os_str().to_string_lossy().to_lowercase()
        {
            return None;
        }
    }

    let relative = components.as_path();
    relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
        .then(|| relative.to_path_buf())
}
