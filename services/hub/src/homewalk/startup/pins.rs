//! Exact bounded startup reads. Private source values never enter diagnostics.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest as _, Sha256};
use tokio::sync::Semaphore;

use super::Error;

static READS: Semaphore = Semaphore::const_new(3);

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pin {
    pub path: PathBuf,
    pub sha256: String,
}

impl Pin {
    pub async fn read(&self, maximum: usize, private: bool) -> Result<Vec<u8>, Error> {
        path(&self.path)?;
        let digest = digest(&self.sha256)?;
        let path = self.path.clone();
        tokio::time::timeout(Duration::from_secs(2), async {
            let permit = READS.acquire().await.map_err(|_| Error)?;
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut options = std::fs::OpenOptions::new();
                options.read(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt as _;
                    options.custom_flags(
                        (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK)
                            .bits()
                            .cast_signed(),
                    );
                }
                let file = options.open(path).map_err(|_| Error)?;
                let metadata = file.metadata().map_err(|_| Error)?;
                if !metadata.is_file() || metadata.len() == 0 || metadata.len() > maximum as u64 {
                    return Err(Error);
                }
                #[cfg(unix)]
                if private {
                    use std::os::unix::fs::MetadataExt as _;
                    if metadata.mode() & 0o077 != 0 {
                        return Err(Error);
                    }
                }
                #[cfg(not(unix))]
                if private {
                    return Err(Error);
                }
                let mut bytes = Vec::new();
                file.take(maximum as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|_| Error)?;
                if bytes.is_empty()
                    || bytes.len() > maximum
                    || <[u8; 32]>::from(Sha256::digest(&bytes)) != digest
                {
                    return Err(Error);
                }
                Ok(bytes)
            })
            .await
            .map_err(|_| Error)?
        })
        .await
        .map_err(|_| Error)?
    }
}

pub(super) fn path(path: &Path) -> Result<(), Error> {
    let text = path.to_str().ok_or(Error)?;
    if !path.is_absolute() || text.len() > 4096 || text.contains(['\0', '\r', '\n']) {
        return Err(Error);
    }
    Ok(())
}

pub(super) fn digest(text: &str) -> Result<[u8; 32], Error> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error);
    }
    let mut value = [0; 32];
    for (byte, pair) in value.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).map_err(|_| Error)?, 16)
            .map_err(|_| Error)?;
    }
    Ok(value)
}
