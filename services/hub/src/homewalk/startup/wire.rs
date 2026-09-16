//! Closed startup-only configuration, not a producer or qualification schema.

use std::path::PathBuf;

use crate::homewalk::native_profile::NativeProfile;
use engram_core::homewalk_native_archive::NativeArchiveLimits;
use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::homewalk_native_tree::NativeTreeLimits;
use engram_core::proto::ArtifactVersion;
use serde::Deserialize;

use super::{
    access::Entry,
    pins::{digest, Pin},
    Error,
};

#[allow(
    clippy::struct_excessive_bools,
    reason = "independent explicit admission flags and version-specific native installation availability"
)]
pub(super) struct Receiving {
    pub allow_aa9_native: bool,
    pub allow_app_native: bool,
    pub allow_app_2271d48_native: bool,
    pub human_teaching_assertions: bool,
    pub aa9_source_verification: bool,
    pub app_source_verification: bool,
    pub app_2271d48_source_verification: bool,
    pub native_import: Option<ConfiguredNative>,
    pub personal_source_verification: bool,
    pub image_teaching: Option<ImageTeaching>,
    pub image_history: bool,
    pub image_identity: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ReceivingVersion {
    Original(OriginalReceiving),
    Aa9(Aa9Receiving),
    App(AppReceiving),
    App2271d48(App2271d48Receiving),
    ImageTeaching(ImageTeachingReceiving),
    Personal(PersonalReceiving),
    PersonalHistory(PersonalHistoryReceiving),
    PersonalIdentity(PersonalIdentityReceiving),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginalReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    native_import: Option<Native>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Aa9Receiving {
    contract_version: String,
    human_teaching_assertions: bool,
    aa9_source_verification: bool,
    native_import: Option<Native>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    aa9_source_verification: bool,
    app_source_verification: bool,
    native_import: Option<Native>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent explicit admission opt-ins are required by the closed receiving/v4 contract"
)]
struct App2271d48Receiving {
    contract_version: String,
    human_teaching_assertions: bool,
    aa9_source_verification: bool,
    app_source_verification: bool,
    app_2271d48_source_verification: bool,
    native_import: Option<Native>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ImageTeaching {
    pub entity_privacy_scope: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "closed v5 retains four independent source flags plus explicit image configuration"
)]
struct ImageTeachingReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    aa9_source_verification: bool,
    app_source_verification: bool,
    app_2271d48_source_verification: bool,
    image_teaching: ImageTeaching,
    native_import: Native,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    personal_source_verification: bool,
    image_teaching: ImageTeaching,
    native_import: PersonalNative,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalHistoryReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    personal_source_verification: bool,
    image_teaching: ImageTeaching,
    native_import: PersonalNative,
    image_history_contract: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalIdentityReceiving {
    contract_version: String,
    human_teaching_assertions: bool,
    personal_source_verification: bool,
    image_teaching: ImageTeaching,
    native_import: PersonalNative,
    image_history_contract: String,
    image_identity_contract: String,
}

pub(super) enum ConfiguredNative {
    Participant(Native),
    Personal {
        config: PersonalNative,
        profile: NativeProfile,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PersonalNative {
    pub document_manifest: Pin,
    pub document_root: PathBuf,
    pub evidence_access: Vec<Entry>,
    pub world_profile: Pin,
    pub installation: PersonalInstallation,
    pub limits: Limits,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PersonalInstallation {
    pub descriptor: Artifact,
    pub verifier: Artifact,
    pub export_policy: Artifact,
    pub personal_policy: Artifact,
    pub maximum_artifact_bytes: u64,
}

impl<'de> Deserialize<'de> for Receiving {
    #[allow(
        clippy::too_many_lines,
        reason = "keep each closed version's explicit opt-ins visible without shared permissive defaults"
    )]
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match ReceivingVersion::deserialize(deserializer)? {
            ReceivingVersion::Original(value)
                if value.contract_version == "engram.local-homewalk-receiving/v1" =>
            {
                Ok(Self {
                    allow_aa9_native: false,
                    allow_app_native: false,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: false,
                    app_source_verification: false,
                    app_2271d48_source_verification: false,
                    native_import: value.native_import.map(ConfiguredNative::Participant),
                    personal_source_verification: false,
                    image_teaching: None,
                    image_history: false,
                    image_identity: false,
                })
            }
            ReceivingVersion::Aa9(value)
                if value.contract_version == "engram.local-homewalk-receiving/v2" =>
            {
                Ok(Self {
                    allow_aa9_native: true,
                    allow_app_native: false,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: value.aa9_source_verification,
                    app_source_verification: false,
                    app_2271d48_source_verification: false,
                    native_import: value.native_import.map(ConfiguredNative::Participant),
                    personal_source_verification: false,
                    image_teaching: None,
                    image_history: false,
                    image_identity: false,
                })
            }
            ReceivingVersion::App(value)
                if value.contract_version == "engram.local-homewalk-receiving/v3" =>
            {
                Ok(Self {
                    allow_aa9_native: true,
                    allow_app_native: true,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: value.aa9_source_verification,
                    app_source_verification: value.app_source_verification,
                    app_2271d48_source_verification: false,
                    native_import: value.native_import.map(ConfiguredNative::Participant),
                    personal_source_verification: false,
                    image_teaching: None,
                    image_history: false,
                    image_identity: false,
                })
            }
            ReceivingVersion::App2271d48(value)
                if value.contract_version == "engram.local-homewalk-receiving/v4" =>
            {
                Ok(Self {
                    allow_aa9_native: true,
                    allow_app_native: true,
                    allow_app_2271d48_native: true,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: value.aa9_source_verification,
                    app_source_verification: value.app_source_verification,
                    app_2271d48_source_verification: value.app_2271d48_source_verification,
                    native_import: value.native_import.map(ConfiguredNative::Participant),
                    personal_source_verification: false,
                    image_teaching: None,
                    image_history: false,
                    image_identity: false,
                })
            }
            ReceivingVersion::ImageTeaching(value)
                if value.contract_version == "engram.local-homewalk-receiving/v5" =>
            {
                Ok(Self {
                    allow_aa9_native: true,
                    allow_app_native: true,
                    allow_app_2271d48_native: true,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: value.aa9_source_verification,
                    app_source_verification: value.app_source_verification,
                    app_2271d48_source_verification: value.app_2271d48_source_verification,
                    image_teaching: Some(value.image_teaching),
                    image_history: false,
                    image_identity: false,
                    native_import: Some(ConfiguredNative::Participant(value.native_import)),
                    personal_source_verification: false,
                })
            }
            ReceivingVersion::Personal(value)
                if value.contract_version == "engram.local-homewalk-receiving/v6" =>
            {
                Ok(Self {
                    allow_aa9_native: false,
                    allow_app_native: false,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: false,
                    app_source_verification: false,
                    app_2271d48_source_verification: false,
                    personal_source_verification: value.personal_source_verification,
                    native_import: Some(ConfiguredNative::Personal {
                        config: value.native_import,
                        profile: NativeProfile::Personal3def75f,
                    }),
                    image_teaching: Some(value.image_teaching),
                    image_history: false,
                    image_identity: false,
                })
            }
            ReceivingVersion::PersonalHistory(value)
                if matches!(
                    value.contract_version.as_str(),
                    "engram.local-homewalk-receiving/v7"
                        | "engram.local-homewalk-receiving/v8"
                        | "engram.local-homewalk-receiving/v9"
                ) && value.image_history_contract
                    == "engram.homewalk-image-teaching-history/v1" =>
            {
                let profile = match value.contract_version.as_str() {
                    "engram.local-homewalk-receiving/v9" => NativeProfile::PersonalBounded22ba9d8,
                    "engram.local-homewalk-receiving/v8" => NativeProfile::PersonalB830c82,
                    _ => NativeProfile::Personal3def75f,
                };
                Ok(Self {
                    allow_aa9_native: false,
                    allow_app_native: false,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: false,
                    app_source_verification: false,
                    app_2271d48_source_verification: false,
                    personal_source_verification: value.personal_source_verification,
                    native_import: Some(ConfiguredNative::Personal {
                        config: value.native_import,
                        profile,
                    }),
                    image_teaching: Some(value.image_teaching),
                    image_history: true,
                    image_identity: false,
                })
            }
            ReceivingVersion::PersonalIdentity(value)
                if value.contract_version == "engram.local-homewalk-receiving/v10"
                    && value.image_history_contract
                        == "engram.homewalk-image-teaching-history/v1"
                    && value.image_identity_contract
                        == "engram.homewalk-human-image-identity/v1" =>
            {
                Ok(Self {
                    allow_aa9_native: false,
                    allow_app_native: false,
                    allow_app_2271d48_native: false,
                    human_teaching_assertions: value.human_teaching_assertions,
                    aa9_source_verification: false,
                    app_source_verification: false,
                    app_2271d48_source_verification: false,
                    personal_source_verification: value.personal_source_verification,
                    native_import: Some(ConfiguredNative::Personal {
                        config: value.native_import,
                        profile: NativeProfile::PersonalBounded22ba9d8,
                    }),
                    image_teaching: Some(value.image_teaching),
                    image_history: true,
                    image_identity: true,
                })
            }
            _ => Err(serde::de::Error::custom(
                "unsupported local receiving profile",
            )),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Native {
    pub document_manifest: Pin,
    pub document_root: PathBuf,
    pub evidence_access: Vec<Entry>,
    pub world_profile: Pin,
    pub installation: Installation,
    pub consent_authority: Pin,
    pub receiver_connection: Pin,
    pub limits: Limits,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Installation {
    pub descriptor: Artifact,
    pub verifier: Artifact,
    pub export_policy: Artifact,
    pub hmac_secret: Option<Pin>,
    pub maximum_artifact_bytes: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Artifact {
    pub path: PathBuf,
    pub sha256: String,
    pub name: String,
    pub version: String,
}

impl Artifact {
    pub async fn read(&self, maximum: usize) -> Result<(ArtifactVersion, Vec<u8>), Error> {
        let reference = ArtifactVersion {
            name: self.name.clone(),
            version: self.version.clone(),
            content_hash: digest(&self.sha256)?.to_vec(),
        };
        let bytes = Pin {
            path: self.path.clone(),
            sha256: self.sha256.clone(),
        }
        .read(maximum, false)
        .await?;
        Ok((reference, bytes))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limits {
    max_input_bytes: u64,
    max_document_bytes: u64,
    max_corpus_bytes: u64,
    archive: Archive,
    tree: Tree,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    #[serde(rename = "max_archive_bytes")]
    bytes: u64,
    #[serde(rename = "max_decoded_bytes")]
    decoded_bytes: u64,
    #[serde(rename = "max_members")]
    members: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tree {
    #[serde(rename = "max_document_bytes")]
    document_bytes: u64,
    #[serde(rename = "max_json_nodes")]
    json_nodes: u64,
    #[serde(rename = "max_json_depth")]
    json_depth: u64,
    #[serde(rename = "max_leaves")]
    leaves: u64,
    #[serde(rename = "max_tree_nodes")]
    nodes: u64,
    #[serde(rename = "max_parent_digests")]
    parent_digests: u64,
    #[serde(rename = "max_member_bytes")]
    member_bytes: u64,
    #[serde(rename = "max_selected_bytes")]
    selected_bytes: u64,
    #[serde(rename = "max_leaf_bytes")]
    leaf_bytes: u64,
}

pub(super) fn bounded(value: u64, maximum: u64) -> Result<usize, Error> {
    if value == 0 || value > maximum {
        return Err(Error);
    }
    usize::try_from(value).map_err(|_| Error)
}

impl Limits {
    pub fn checked(&self) -> Result<NativeMaterialLimits, Error> {
        self.checked_with_corpus(
            bounded(self.max_corpus_bytes, 67_108_864)?,
            NativeProfile::Fceb11b,
        )
    }
    pub fn checked_personal(&self, profile: NativeProfile) -> Result<NativeMaterialLimits, Error> {
        if self.max_corpus_bytes != 0 || !profile.is_personal() {
            return Err(Error);
        }
        self.checked_with_corpus(0, profile)
    }
    fn checked_with_corpus(
        &self,
        corpus: usize,
        profile: NativeProfile,
    ) -> Result<NativeMaterialLimits, Error> {
        let bounded_personal = profile == NativeProfile::PersonalBounded22ba9d8;
        let input_bytes = if bounded_personal {
            2_147_483_648
        } else {
            1_073_741_824
        };
        let archive_bytes = profile.archive_byte_limit() as u64;
        let parent_digests = if bounded_personal { 1_000_000 } else { 1024 };
        Ok(NativeMaterialLimits {
            max_input_bytes: bounded(self.max_input_bytes, input_bytes)?,
            max_document_bytes: bounded(self.max_document_bytes, 268_435_456)?,
            max_corpus_bytes: corpus,
            archive: NativeArchiveLimits {
                max_archive_bytes: bounded(self.archive.bytes, archive_bytes)?,
                max_decoded_bytes: bounded(self.archive.decoded_bytes, archive_bytes)?,
                max_members: bounded(self.archive.members, 65_536)?,
            },
            tree: NativeTreeLimits {
                max_document_bytes: bounded(self.tree.document_bytes, 268_435_456)?,
                max_json_nodes: bounded(self.tree.json_nodes, 4_000_000)?,
                max_json_depth: bounded(self.tree.json_depth, 64)?,
                max_leaves: bounded(self.tree.leaves, 1_000_000)?,
                max_tree_nodes: bounded(self.tree.nodes, 2_000_001)?,
                max_parent_digests: bounded(self.tree.parent_digests, parent_digests)?,
                max_member_bytes: bounded(self.tree.member_bytes, 1_073_741_824)? as u64,
                max_selected_bytes: bounded(self.tree.selected_bytes, input_bytes)? as u64,
                max_leaf_bytes: bounded(self.tree.leaf_bytes, 1_073_741_824)? as u64,
            },
        })
    }
}
