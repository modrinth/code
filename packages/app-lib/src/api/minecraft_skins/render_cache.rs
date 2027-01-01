use crate::util::io;
use std::fmt;
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use modrinth_skin_rendering::RENDERER_VERSION;
use sha2::{Digest, Sha256};

/// A hash of its fields and [`RENDERER_VERSION`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CacheKey([u8; 32]);

impl CacheKey {
    pub fn builder() -> CacheKeyBuilder {
        let mut builder = CacheKeyBuilder(Sha256::new());
        builder.update(&RENDERER_VERSION.to_le_bytes());
        builder
    }
}

impl fmt::Display for CacheKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

pub struct CacheKeyBuilder(Sha256);

impl CacheKeyBuilder {
    pub fn field(mut self, bytes: impl AsRef<[u8]>) -> Self {
        self.update(bytes.as_ref());
        self
    }

    pub fn finish(self) -> CacheKey {
        CacheKey(self.0.finalize().into())
    }

    fn update(&mut self, bytes: &[u8]) {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }
}

#[derive(Clone, Debug)]
pub struct DirCache {
    directory: PathBuf,
    extension: String,
}

impl DirCache {
    pub fn new(
        directory: impl Into<PathBuf>,
        extension: impl Into<String>,
    ) -> Self {
        Self {
            directory: directory.into(),
            extension: extension.into(),
        }
    }

    pub fn path(&self, key: &CacheKey) -> PathBuf {
        self.directory.join(format!("{key}.{}", self.extension))
    }

    /// Marks a cached file as recently used.
    pub fn lookup(&self, key: &CacheKey) -> Option<PathBuf> {
        let path = self.path(key);

        if !path.is_file() {
            return None;
        }

        if let Ok(file) = File::options().write(true).open(&path) {
            let _ = file.set_modified(SystemTime::now());
        }

        Some(path)
    }

    pub async fn store(
        &self,
        key: &CacheKey,
        image: Vec<u8>,
    ) -> crate::Result<PathBuf> {
        let path = self.path(key);

        io::write_atomic(&path, image).await?;

        Ok(path)
    }

    /// Removes the oldest files until the cache fits within `max_bytes`.
    pub fn prune(&self, max_bytes: u64) -> crate::Result<()> {
        let mut files = Vec::new();

        let entries = match fs::read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(());
            }
            Err(error) => return Err(error.into()),
        };

        for entry in entries {
            let entry = entry?;
            let metadata = entry.metadata()?;

            if metadata.is_file() {
                files.push((
                    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    metadata.len(),
                    entry.path(),
                ));
            }
        }

        let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();

        files.sort();

        for (_, size, path) in files {
            if total <= max_bytes {
                break;
            }

            remove_cached_file(&path)?;
            total -= size;
        }

        Ok(())
    }
}

fn remove_cached_file(path: &Path) -> crate::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(fields: &[&str]) -> CacheKey {
        fields
            .iter()
            .fold(CacheKey::builder(), |builder, field| builder.field(field))
            .finish()
    }

    fn scratch_directory(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "modrinth-skin-render-cache-{name}-{}",
            std::process::id()
        ));

        let _ = fs::remove_dir_all(&directory);

        directory
    }

    #[test]
    fn keys_depend_on_field_boundaries_and_content() {
        assert_eq!(key(&["a", "b"]), key(&["a", "b"]));
        assert_ne!(key(&["ab", "c"]), key(&["a", "bc"]));
        assert_ne!(key(&["a"]), key(&["b"]));
        assert_eq!(key(&["a"]).to_string().len(), 64);
    }

    #[tokio::test]
    async fn stored_images_can_be_looked_up() {
        let directory = scratch_directory("round-trip");
        let cache = DirCache::new(&directory, "png");
        let key = key(&["skin"]);

        assert!(cache.lookup(&key).is_none());

        let path = cache.store(&key, b"image".to_vec()).await.unwrap();

        assert_eq!(cache.lookup(&key), Some(path.clone()));
        assert_eq!(fs::read(path).unwrap(), b"image");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);

        fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn pruning_removes_the_least_recently_used_files_first() {
        let directory = scratch_directory("prune");
        let cache = DirCache::new(&directory, "png");
        let keys = [key(&["old"]), key(&["middle"]), key(&["new"])];

        for (age, key) in keys.iter().enumerate() {
            let path = cache.store(key, vec![0; 10]).await.unwrap();

            let modified = SystemTime::UNIX_EPOCH
                + std::time::Duration::from_secs(1_000 + age as u64);

            File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(modified)
                .unwrap();
        }

        cache.prune(25).unwrap();

        assert!(!cache.path(&keys[0]).exists());
        assert!(cache.path(&keys[1]).exists());
        assert!(cache.path(&keys[2]).exists());

        cache.prune(0).unwrap();

        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);

        DirCache::new(directory.join("missing"), "png")
            .prune(0)
            .unwrap();

        fs::remove_dir_all(directory).unwrap();
    }
}
