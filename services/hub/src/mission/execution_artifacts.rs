//! Private local CAS reads. Native checkpoint arrays remain opaque here.
use super::execution_wire::hex;
use engram_core::demo;
use engram_mission::MissionError;
use prost::Message;
use rustix::fs::{open, openat, renameat_with, unlinkat, AtFlags, Mode, OFlags, RenameFlags};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path};

pub(super) fn observation(
    root: &Path,
    observed: &demo::RobotObservation,
) -> Result<usize, MissionError> {
    let bytes = read(root, "evidence", &observed.evidence_sha256, "pb", 1_048_576)?;
    let mut preimage = observed.clone();
    preimage.evidence_sha256.clear();
    if preimage.encode_to_vec() != bytes {
        return Err(MissionError::AdmissionDenied);
    }
    Ok(bytes.len())
}
pub(super) fn checkpoint(root: &Path, digest: &[u8]) -> Result<usize, MissionError> {
    let bytes = read(root, "checkpoints", digest, "bin", 64 * 1024 * 1024)?;
    if bytes.is_empty() {
        return Err(MissionError::AdmissionDenied);
    }
    // The authenticated adapter binds this opaque native cut to the original
    // execution. Its hidden arrays are never decoded by the operational verifier.
    Ok(bytes.len())
}

fn directory(root: &Path, directory: &str) -> Result<(File, u32), MissionError> {
    if !root.is_absolute() {
        return Err(MissionError::InvalidArgument);
    }
    let denied = |_| MissionError::AdmissionDenied;
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut current = open("/", flags, Mode::empty()).map_err(denied)?;
    for component in root.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                current = openat(&current, name, flags, Mode::empty()).map_err(denied)?;
            }
            _ => return Err(MissionError::AdmissionDenied),
        }
    }
    let root_file: File = current.into();
    let root_metadata = root_file
        .metadata()
        .map_err(|_| MissionError::AdmissionDenied)?;
    if root_metadata.mode() & 0o022 != 0 {
        return Err(MissionError::AdmissionDenied);
    }
    let child: File = openat(&root_file, directory, flags, Mode::empty())
        .map_err(denied)?
        .into();
    let child_metadata = child
        .metadata()
        .map_err(|_| MissionError::AdmissionDenied)?;
    if child_metadata.uid() != root_metadata.uid() || child_metadata.mode() & 0o022 != 0 {
        return Err(MissionError::AdmissionDenied);
    }
    Ok((child, root_metadata.uid()))
}

fn read(
    root: &Path,
    subdirectory: &str,
    digest: &[u8],
    extension: &str,
    maximum: u64,
) -> Result<Vec<u8>, MissionError> {
    let denied = |_| MissionError::AdmissionDenied;
    if !root.is_absolute() || digest.len() != 32 {
        return Err(MissionError::InvalidArgument);
    }
    let (child, owner_uid) = directory(root, subdirectory)?;
    let file: File = openat(
        &child,
        format!("{}.{}", hex(digest), extension),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(denied)?
    .into();
    let metadata = file.metadata().map_err(|_| MissionError::AdmissionDenied)?;
    if !metadata.is_file()
        || metadata.uid() != owner_uid
        || metadata.mode() & 0o022 != 0
        || metadata.nlink() != 1
        || metadata.len() > maximum
    {
        return Err(MissionError::AdmissionDenied);
    }
    let mut bytes = Vec::new();
    file.take(maximum + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| MissionError::AdmissionDenied)?;
    if bytes.len() as u64 > maximum || Sha256::digest(&bytes).as_slice() != digest {
        return Err(MissionError::AdmissionDenied);
    }
    Ok(bytes)
}

pub(super) fn verify_index(
    root: &Path,
    result: &demo::VerificationResult,
) -> Result<(), MissionError> {
    let bytes = result.encode_to_vec();
    if read(root, "evidence", &Sha256::digest(&bytes), "pb", 1_048_576)? != bytes {
        return Err(MissionError::AdmissionDenied);
    }
    Ok(())
}

/// Persist the existing typed `VerificationResult` as a complete public index.
/// Individual signed observations and their canonical segment links stay intact.
pub(super) fn verification_index(
    root: &Path,
    result: &demo::VerificationResult,
) -> Result<([u8; 32], usize), MissionError> {
    let bytes = result.encode_to_vec();
    if bytes.len() > 1_048_576 || result.observation_ids.len() > 512 {
        return Err(MissionError::InvalidArgument);
    }
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let (child, _) = directory(root, "evidence")?;
    publish_index(&child, &format!("{}.pb", hex(&digest)), |file| {
        file.write_all(&bytes)
    })?;
    verify_index(root, result)?;
    Ok((digest, bytes.len()))
}

fn publish_index(
    child: &File,
    name: &str,
    write: impl FnOnce(&mut File) -> std::io::Result<()>,
) -> Result<(), MissionError> {
    // A failed or interrupted write can leave only a private temporary name.
    // NOREPLACE publishes the complete inode atomically without a hard-link
    // interval that would violate the immutable CAS reader's link-count gate.
    let temporary = format!(".verification-{}.tmp", uuid::Uuid::now_v7());
    let publication = (|| {
        let mut file: File = openat(
            child,
            &temporary,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::from_bits_truncate(0o600),
        )
        .map_err(|_| MissionError::AdmissionDenied)?
        .into();
        write(&mut file)
            .and_then(|()| file.sync_all())
            .map_err(|_| MissionError::AdmissionDenied)?;
        match renameat_with(child, &temporary, child, name, RenameFlags::NOREPLACE) {
            Ok(()) | Err(rustix::io::Errno::EXIST) => Ok(()),
            Err(_) => Err(MissionError::AdmissionDenied),
        }
    })();
    // Only this invocation's unguessable, exclusively created temporary name.
    // On a crash it is harmless and never an admissible digest address.
    let _ = unlinkat(child, &temporary, AtFlags::empty());
    publication?;
    child.sync_all().map_err(|_| MissionError::AdmissionDenied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn interrupted_index_write_never_publishes_partial_final_and_retry_succeeds() {
        let root =
            std::env::temp_dir().join(format!("engram-index-interrupt-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        let child = File::open(&root).unwrap();
        let bytes = b"complete immutable evidence index";
        let name = format!("{}.pb", hex(&Sha256::digest(bytes)));
        assert_eq!(
            publish_index(&child, &name, |file| {
                file.write_all(&bytes[..7])?;
                Err(std::io::Error::other("injected interrupted write"))
            }),
            Err(MissionError::AdmissionDenied)
        );
        assert!(
            !root.join(&name).exists(),
            "an interrupted write published its final address"
        );
        publish_index(&child, &name, |file| file.write_all(bytes)).unwrap();
        assert_eq!(std::fs::read(root.join(&name)).unwrap(), bytes);
        assert_eq!(std::fs::metadata(root.join(&name)).unwrap().nlink(), 1);
        // A later writer must not replace the first immutable publication.
        publish_index(&child, &name, |file| file.write_all(b"changed")).unwrap();
        assert_eq!(std::fs::read(root.join(&name)).unwrap(), bytes);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn full_verification_index_reopens_every_entry_and_refuses_tampering_and_links() {
        let root = std::env::temp_dir().join(format!(
            "engram-verification-index-{}",
            uuid::Uuid::now_v7()
        ));
        std::fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
        std::fs::create_dir(root.join("evidence")).unwrap();
        std::fs::set_permissions(
            root.join("evidence"),
            std::fs::Permissions::from_mode(0o700),
        )
        .unwrap();
        let mut result = demo::VerificationResult {
            observation_ids: (0..512)
                .map(|_| uuid::Uuid::now_v7().as_bytes().to_vec())
                .collect(),
            evidence_sha256: vec![vec![7; 32]; 512],
            ..Default::default()
        };
        let (digest, size) = verification_index(&root, &result).unwrap();
        let reopened = read(&root, "evidence", &digest, "pb", 1_048_576).unwrap();
        assert_eq!(reopened.len(), size);
        assert_eq!(
            demo::VerificationResult::decode(reopened.as_slice()).unwrap(),
            result
        );
        assert_eq!(verification_index(&root, &result).unwrap(), (digest, size));
        let file = root.join("evidence").join(format!("{}.pb", hex(&digest)));
        assert!(verify_index(&root, &result).is_ok());
        std::fs::write(&file, b"tampered").unwrap();
        assert!(verify_index(&root, &result).is_err());
        assert!(verification_index(&root, &result).is_err());
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink(root.join("absent"), &file).unwrap();
        assert!(verification_index(&root, &result).is_err());
        result
            .observation_ids
            .push(uuid::Uuid::now_v7().as_bytes().to_vec());
        assert!(verification_index(&root, &result).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
