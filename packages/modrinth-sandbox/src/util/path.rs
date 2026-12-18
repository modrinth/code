use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow};

pub fn resolve_path(path: &Path) -> Result<PathBuf> {
    let path = path
        .canonicalize()
        .with_context(|| anyhow!("executable file {path:?} doesn't exist"))?;

    debug_assert!(path.is_absolute());

    #[cfg(windows)]
    {
        // Try to remove the \\?\ verbatim path prefix since it can break some applications
        let encoded_bytes = path.as_os_str().as_encoded_bytes();
        if let Some(rest) = encoded_bytes.strip_prefix(b"\\\\?\\") {
            return Ok(PathBuf::from(unsafe {
                std::ffi::OsStr::from_encoded_bytes_unchecked(rest)
            }));
        }
    }

    Ok(path)
}

#[cfg(unix)]
pub fn resolve_and_process_link(
    path: &Path,
    process_link: &mut dyn FnMut(&Path, &Path),
) -> std::io::Result<PathBuf> {
    const MAX_HOPS: u8 = 40;

    fn push_components(
        path: &Path,
        components: &mut Vec<OsString>,
    ) -> std::io::Result<()> {
        for component in path.components().rev() {
            match component {
                std::path::Component::Prefix(_) => {
                    return Err(std::io::ErrorKind::InvalidFilename.into());
                }
                std::path::Component::RootDir
                | std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    components.push(OsStr::new("..").to_os_string());
                }
                std::path::Component::Normal(os_str) => {
                    components.push(os_str.to_os_string());
                }
            }
        }
        Ok(())
    }

    let mut components = Vec::new();
    push_components(&std::path::absolute(path)?, &mut components)?;

    let mut resolved = PathBuf::from("/");
    let mut hops = 0;

    while let Some(component) = components.pop() {
        if component == ".." {
            resolved.pop();
            continue;
        }
        resolved.push(component);

        if let Ok(link) = std::fs::read_link(&resolved) {
            hops += 1;
            if hops > MAX_HOPS {
                return Err(std::io::ErrorKind::TooManyLinks.into());
            }
            (process_link)(&resolved, &link);
            if link.is_absolute() {
                resolved = PathBuf::from("/");
            } else {
                resolved.pop();
            }
            push_components(&link, &mut components)?;
        }
    }

    Ok(resolved)
}

#[cfg(windows)]
pub fn to_wide(value: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.as_ref().encode_wide().chain([0]).collect()
}
