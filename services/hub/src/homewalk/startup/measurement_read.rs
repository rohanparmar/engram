//! Exact trusted configuration for the existing measurement owner; never authority.
use std::path::{Path, PathBuf};

use engram_core::proto::{
    ArtifactVersion, HomewalkArtifactKind, HomewalkArtifactReference, HomewalkHashProfile,
};
use serde::Deserialize;
use uuid::Uuid;

use super::{pins, Error};
use crate::homewalk::admission::{
    LocalHomewalkContext, MeasurementProfile, RetainedMeasurementArtifact,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Configuration {
    contract_version: String,
    source_profile_sha256: String,
    service_actor_ids: Vec<String>,
    clock: ArtifactPin,
    frame: ArtifactPin,
    quality: ArtifactPin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactPin {
    path: PathBuf,
    sha256: String,
    reference: Reference,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    kind: String,
    hash_profile: String,
    artifact: ArtifactIdentity,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactIdentity {
    name: String,
    version: String,
    content_hash: String,
}

impl ArtifactPin {
    async fn read(self) -> Result<(HomewalkArtifactReference, Vec<u8>), Error> {
        let reference = HomewalkArtifactReference {
            kind: HomewalkArtifactKind::from_str_name(&self.reference.kind).ok_or(Error)? as i32,
            hash_profile: HomewalkHashProfile::from_str_name(&self.reference.hash_profile)
                .ok_or(Error)? as i32,
            artifact: Some(ArtifactVersion {
                name: self.reference.artifact.name,
                version: self.reference.artifact.version,
                content_hash: pins::digest(&self.reference.artifact.content_hash)?.to_vec(),
            }),
        };
        let bytes = pins::Pin {
            path: self.path,
            sha256: self.sha256,
        }
        .read(16_384, false)
        .await?;
        Ok((reference, bytes))
    }
}

pub(super) async fn load(
    path: &Path,
    sha256: &str,
    context: &LocalHomewalkContext,
) -> Result<MeasurementProfile, Error> {
    let bytes = pins::Pin {
        path: path.into(),
        sha256: sha256.into(),
    }
    .read(65_536, false)
    .await?;
    let config: Configuration = serde_json::from_slice(&bytes).map_err(|_| Error)?;
    if config.contract_version != "engram.local-native-measurement-reader/v1"
        || pins::digest(&config.source_profile_sha256)? != *context.profile_sha256()
    {
        return Err(Error);
    }
    let actors = config
        .service_actor_ids
        .iter()
        .map(|text| {
            let actor = Uuid::parse_str(text).map_err(|_| Error)?;
            if actor.to_string() != *text {
                return Err(Error);
            }
            Ok(actor)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (clock_reference, clock) = config.clock.read().await?;
    let (frame_reference, frame) = config.frame.read().await?;
    let (quality_reference, quality) = config.quality.read().await?;
    MeasurementProfile::from_retained(
        RetainedMeasurementArtifact {
            reference: &clock_reference,
            bytes: &clock,
        },
        RetainedMeasurementArtifact {
            reference: &frame_reference,
            bytes: &frame,
        },
        RetainedMeasurementArtifact {
            reference: &quality_reference,
            bytes: &quality,
        },
        &actors,
    )
    .map_err(|_| Error)
}
