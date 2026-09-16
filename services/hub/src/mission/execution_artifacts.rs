//! Private local CAS reads. Native checkpoint arrays remain opaque here.
use super::execution_wire::hex;
use engram_core::demo;
use engram_mission::MissionError;
use prost::Message;
use rustix::fs::{open, openat, Mode, OFlags};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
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

fn read(
    root: &Path,
    directory: &str,
    digest: &[u8],
    extension: &str,
    maximum: u64,
) -> Result<Vec<u8>, MissionError> {
    let denied = |_| MissionError::AdmissionDenied;
    if !root.is_absolute() || digest.len() != 32 {
        return Err(MissionError::InvalidArgument);
    }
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
        || metadata.uid() != root_metadata.uid()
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
