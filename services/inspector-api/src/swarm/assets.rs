//! Read an already imported, hash-pinned package once; HTTP never reads paths.
//! This indexes accepted package bytes, not a second geometry/rights importer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read as _;
use std::path::Path;

use axum::body::Bytes;
use engram_core::demo::SourceKind;
use rustix::fd::OwnedFd;
use rustix::fs::{open, openat, Mode, OFlags};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::{hex_digest, AssetLimits, PresentationError as Error};

const MANIFEST_LIMIT: u64 = 1_048_576;

pub(super) struct AssetStore {
    pub(super) source_kind: i32,
    pub(super) entries: BTreeMap<String, Asset>,
}

pub(super) struct Asset {
    pub(super) bytes: Bytes,
    pub(super) mime: &'static str,
    pub(super) sha256: String,
}

impl AssetStore {
    pub(super) fn open(
        root: &Path,
        expected: [u8; 32],
        limits: AssetLimits,
    ) -> Result<Self, Error> {
        if limits.max_asset_bytes == 0
            || limits.max_asset_bytes > 128 * 1024 * 1024
            || limits.max_total_bytes < limits.max_asset_bytes
            || limits.max_total_bytes > 256 * 1024 * 1024
        {
            return Err(Error::InvalidArgument);
        }
        let root = root_directory(root)?;
        let manifest = read_file(&root, "scene-package.json", MANIFEST_LIMIT)?;
        if <[u8; 32]>::from(Sha256::digest(&manifest)) != expected {
            return Err(Error::EvidenceUnavailable);
        }
        let index: Manifest =
            serde_json::from_slice(&manifest).map_err(|_| Error::InvalidArgument)?;
        let source_kind = index.validate(limits)?;
        let mut entries = BTreeMap::new();
        for entry in index.assets {
            let bytes = read_file(&root, &entry.path, entry.size_bytes)?;
            if bytes.len() as u64 != entry.size_bytes
                || format!("{:x}", Sha256::digest(&bytes)) != entry.sha256
            {
                return Err(Error::EvidenceUnavailable);
            }
            let mime = mime(&entry)?;
            entries.insert(
                entry.path,
                Asset {
                    bytes,
                    mime,
                    sha256: entry.sha256,
                },
            );
        }
        entries.insert(
            "scene-package.json".into(),
            Asset {
                sha256: format!("{:x}", Sha256::digest(&manifest)),
                bytes: manifest,
                mime: "application/json",
            },
        );
        Ok(Self {
            source_kind,
            entries,
        })
    }
}

pub(super) fn safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 512
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
        })
}

fn directory_flags() -> OFlags {
    OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK
}

pub(super) fn root_directory(path: &Path) -> Result<OwnedFd, Error> {
    let path = path
        .to_str()
        .and_then(|path| path.strip_prefix('/'))
        .ok_or(Error::InvalidArgument)?;
    let mut directory =
        open("/", directory_flags(), Mode::empty()).map_err(|_| Error::EvidenceUnavailable)?;
    for part in path.split('/') {
        if part.is_empty() || matches!(part, "." | "..") {
            return Err(Error::InvalidArgument);
        }
        directory = openat(&directory, part, directory_flags(), Mode::empty())
            .map_err(|_| Error::EvidenceUnavailable)?;
    }
    Ok(directory)
}

pub(super) fn read_file(root: &OwnedFd, path: &str, limit: u64) -> Result<Bytes, Error> {
    if !safe_relative_path(path) {
        return Err(Error::InvalidArgument);
    }
    let mut parts = path.split('/').peekable();
    let mut directory = root.try_clone().map_err(|_| Error::EvidenceUnavailable)?;
    while let Some(part) = parts.next() {
        if parts.peek().is_some() {
            directory = openat(&directory, part, directory_flags(), Mode::empty())
                .map_err(|_| Error::EvidenceUnavailable)?;
        } else {
            let descriptor = openat(
                &directory,
                part,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .map_err(|_| Error::EvidenceUnavailable)?;
            let file = File::from(descriptor);
            let metadata = file.metadata().map_err(|_| Error::EvidenceUnavailable)?;
            if !metadata.is_file() || metadata.len() > limit {
                return Err(Error::EvidenceUnavailable);
            }
            let mut bytes = Vec::new();
            file.take(limit + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Error::EvidenceUnavailable)?;
            if bytes.len() as u64 > limit {
                return Err(Error::EvidenceUnavailable);
            }
            return Ok(bytes.into());
        }
    }
    Err(Error::InvalidArgument)
}

fn mime(entry: &Entry) -> Result<&'static str, Error> {
    let extension = Path::new(&entry.path)
        .extension()
        .and_then(|value| value.to_str());
    match (entry.kind.as_str(), extension) {
        ("SPLAT_RAD", Some("rad")) => Ok("application/octet-stream"),
        ("MESH_GLB", Some("glb")) => Ok("model/gltf-binary"),
        ("LIGHT_PROBES" | "NAVIGATION", Some("json")) => Ok("application/json"),
        ("PHYSICS_RECIPE", Some("xml")) => Ok("application/xml"),
        ("RIGHTS_DOCUMENT", Some("txt" | "md")) => Ok("text/plain; charset=utf-8"),
        _ => Err(Error::InvalidArgument),
    }
}

// Geometry metadata is retained byte-for-byte for the viewer, but interpreted
// only by the existing importer. This reader validates its asset index, not a
// parallel scene geometry schema or a claim of legal rights clearance.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: String,
    asset_schema_version: String,
    #[serde(rename = "scene_id")]
    _scene_id: String,
    source_kind: String,
    units: String,
    up_axis: String,
    assets: Vec<Entry>,
    physics_recipe_path: String,
    #[serde(rename = "view_from_scene")]
    _view_from_scene: serde_json::Value,
    #[serde(rename = "work_zones")]
    _work_zones: serde_json::Value,
    evidence_class: String,
}

impl Manifest {
    fn validate(&self, limits: AssetLimits) -> Result<i32, Error> {
        if self.schema_version != "engram.swarm-demo/scene.v1"
            || self.asset_schema_version != "engram.swarm-demo/asset.v1"
            || self.units != "m"
            || self.up_axis != "Z"
            || self.evidence_class != "PREPARED_SIMULATION_ASSET"
            || self.assets.is_empty()
            || self.assets.len() > 128
        {
            return Err(Error::InvalidArgument);
        }
        let source_kind = match self.source_kind.as_str() {
            "AUTHORED" => SourceKind::Authored,
            "GENERATED" => SourceKind::Generated,
            "MIXED_DECLARED" => SourceKind::MixedDeclared,
            _ => return Err(Error::InvalidArgument),
        }
        .into();
        let mut paths = BTreeSet::from(["scene-package.json".to_owned()]);
        let mut total = 0_u64;
        for entry in &self.assets {
            total = total
                .checked_add(entry.size_bytes)
                .ok_or(Error::InvalidArgument)?;
            if !safe_relative_path(&entry.path)
                || !paths.insert(entry.path.to_ascii_lowercase())
                || !hex_digest(&entry.sha256)
                || entry.size_bytes > limits.max_asset_bytes
                || total > limits.max_total_bytes
                || !matches!(
                    entry.provenance.as_str(),
                    "AUTHORED" | "GENERATED" | "CAPTURED" | "DERIVED"
                )
                || entry.license_note.is_empty()
                || entry.license_note.len() > 1024
                || entry
                    .source_url
                    .as_ref()
                    .is_some_and(|url| !url.starts_with("https://") || url.len() > 2048)
                || entry.rights.status != "PERMITTED"
                || !entry.rights.redistribution_allowed
                || entry.rights.holder.is_empty()
                || entry.rights.holder.len() > 512
                || entry.rights.license_id.is_empty()
                || entry.rights.license_id.len() > 128
                || !self.assets.iter().any(|proof| {
                    proof.path == entry.rights.evidence_path
                        && proof.kind == "RIGHTS_DOCUMENT"
                        && proof.size_bytes > 0
                })
            {
                return Err(Error::InvalidArgument);
            }
            mime(entry)?;
        }
        if !self
            .assets
            .iter()
            .any(|entry| entry.path == self.physics_recipe_path && entry.kind == "PHYSICS_RECIPE")
        {
            return Err(Error::InvalidArgument);
        }
        Ok(source_kind)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    path: String,
    sha256: String,
    size_bytes: u64,
    provenance: String,
    license_note: String,
    kind: String,
    source_url: Option<String>,
    rights: Rights,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rights {
    status: String,
    holder: String,
    license_id: String,
    redistribution_allowed: bool,
    evidence_path: String,
}
