use std::path::Path;

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
use anyhow::Context;
use base64::{Engine, prelude::BASE64_STANDARD};
use sqlx::SqlitePool;

use crate::util::io;

pub(super) const FILE_NAME: &str = ".modrinth-trash-recovery";
const KEY_NAME: &str = "instance_trash_recovery_key";
const FORMAT: &[u8] = b"modrinth-instance-trash-v1";
const NONCE_SIZE: usize = 12;

pub(super) async fn write(
    folder: &Path,
    snapshot: &[u8],
    pool: &SqlitePool,
) -> crate::Result<[u8; NONCE_SIZE]> {
    let cipher = match cipher(pool).await? {
        Some(cipher) => cipher,
        None => {
            let key = BASE64_STANDARD.encode(rand::random::<[u8; 32]>());
            sqlx::query!(
                "INSERT OR IGNORE INTO app_metadata (key, value) VALUES (?, ?)",
                KEY_NAME,
                key,
            )
            .execute(pool)
            .await?;
            cipher(pool)
                .await?
                .context("missing instance recovery key")?
        }
    };
    let nonce = rand::random::<[u8; NONCE_SIZE]>();
    let sealed = cipher
        .encrypt(
            &Nonce::from(nonce),
            Payload {
                msg: snapshot,
                aad: FORMAT,
            },
        )
        .map_err(|_| {
            anyhow::anyhow!("could not encrypt instance recovery data")
        })?;
    let mut record = nonce.to_vec();
    record.extend(sealed);
    io::write(folder.join(FILE_NAME), record).await?;
    Ok(nonce)
}

pub(super) async fn read(
    folder: &Path,
    pool: &SqlitePool,
) -> crate::Result<(Vec<u8>, [u8; NONCE_SIZE])> {
    let record = io::read_no_follow(folder, Path::new(FILE_NAME)).await?;
    let (nonce, sealed) = record
        .split_first_chunk::<NONCE_SIZE>()
        .context("invalid instance recovery data")?;
    let cipher = cipher(pool)
        .await?
        .context("missing instance recovery key")?;
    let data = cipher
        .decrypt(
            &Nonce::from(*nonce),
            Payload {
                msg: sealed,
                aad: FORMAT,
            },
        )
        .map_err(|_| {
            anyhow::anyhow!("could not authenticate instance recovery data")
        })?;
    Ok((data, *nonce))
}

pub(super) async fn discard(folder: &Path, nonce: &[u8]) -> crate::Result<()> {
    let record = match io::read_no_follow(folder, Path::new(FILE_NAME)).await {
        Ok(record) => record,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    if record.get(..NONCE_SIZE) == Some(nonce) {
        match tokio::fs::remove_file(folder.join(FILE_NAME)).await {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            result => result?,
        }
    }
    Ok(())
}

async fn cipher(pool: &SqlitePool) -> crate::Result<Option<Aes256Gcm>> {
    let key = sqlx::query_scalar!(
        "SELECT value FROM app_metadata WHERE key = ?",
        KEY_NAME,
    )
    .fetch_optional(pool)
    .await?;
    let Some(key) = key else {
        return Ok(None);
    };
    let key = BASE64_STANDARD
        .decode(key)
        .context("invalid instance recovery key")?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| anyhow::anyhow!("invalid instance recovery key"))?;
    Ok(Some(cipher))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_modified_recovery_data() -> crate::Result<()> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await?;
        sqlx::migrate!().run(&pool).await?;
        let folder = tempfile::tempdir()?;
        let snapshot = b"example launch setting";
        let nonce = write(folder.path(), snapshot, &pool).await?;
        assert_eq!(
            read(folder.path(), &pool).await?,
            (snapshot.to_vec(), nonce)
        );

        let file = folder.path().join(FILE_NAME);
        let mut record = io::read(&file).await?;
        record[NONCE_SIZE] ^= 1;
        io::write(file, record).await?;
        assert!(read(folder.path(), &pool).await.is_err());
        Ok(())
    }
}
