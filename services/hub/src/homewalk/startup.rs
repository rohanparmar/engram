//! Explicit immutable local receiving composition. Construction grants no use.

mod access;
mod database;
mod identity;
mod identity_read;
mod identity_writer;
mod measurement_read;
pub mod operator;
mod pins;
mod wire;

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use engram_core::homewalk_profiles::WorldMemoryProfile;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use tokio::sync::Mutex;

use super::admission::{
    Aa9SourceAdmissionStore, AppSourceAdmissionStore, HomewalkAdmissionStore,
    HumanTeachingAdmissionStore, ImageCorrectionAdmissionStore, ImageIdentityAdmissionStore,
    ImageTeachingAdmissionStore, LocalHomewalkContext, MeasurementProfile, NativeImportOwner,
};
use super::consent::{CurrentConsentJournal, InstalledConsentAuthority};
use super::native_installation::{
    NativeHmacSecret, NativeVerifierInstallation, RetainedNativeArtifact,
};
use super::native_profile::NativeProfile;

/// Value-free startup failure; source paths, credentials and values are private.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalReceivingStartupError;
use self::LocalReceivingStartupError as Error;

impl fmt::Display for LocalReceivingStartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("local Homewalk receiving configuration is unavailable or invalid")
    }
}
impl std::error::Error for LocalReceivingStartupError {}

/// Optional owners loaded once before listeners, never a current-use permit.
pub struct LocalReceivingStartup {
    native: Option<(WorldMemoryProfile, NativeImportOwner)>,
    human: Option<HumanTeachingAdmissionStore>,
    image: Option<ImageTeachingAdmissionStore>,
    image_correction: Option<ImageCorrectionAdmissionStore>,
    image_identity: Option<ImageIdentityAdmissionStore>,
    image_history: bool,
    image_scope: Option<engram_core::entity::PrivacyScope>,
    aa9: Option<Aa9SourceAdmissionStore>,
    app: Option<AppSourceAdmissionStore>,
    app_2271d48: Option<AppSourceAdmissionStore>,
    personal: Option<(NativeProfile, AppSourceAdmissionStore)>,
}

impl LocalReceivingStartup {
    /// Explicit large-source catalog limits from the validated bounded installation.
    /// Other installations preserve the caller's existing catalog configuration.
    /// This is a resource policy, never current evidence access or qualification.
    #[must_use]
    pub fn bounded_source_index_limits(&self) -> Option<engram_mcap_adapter::IndexLimits> {
        self.native
            .as_ref()
            .and_then(|(_, owner)| owner.bounded_source_index_limits())
    }

    /// Install an explicitly pinned existing SERVICE signer for reviewed mappings.
    /// Construction never registers actors, keys, models, policy or consent.
    /// Current canonical owner checks remain mandatory on every mutation.
    ///
    /// # Errors
    /// Refuses absent native receiving, invalid pins or unavailable private key material.
    pub async fn with_native_identity_writer(
        mut self,
        path: &Path,
        sha256: &str,
        context: &LocalHomewalkContext,
    ) -> Result<Self, LocalReceivingStartupError> {
        let (profile, owner) = self.native.take().ok_or(Error)?;
        let mapping = tokio::time::timeout(
            Duration::from_secs(15),
            identity_writer::load(path, sha256, context),
        )
        .await
        .map_err(|_| Error)??;
        self.native = Some((profile, owner.with_reviewed_mappings(mapping)));
        Ok(self)
    }

    /// Reopen pinned measurement limits for trusted startup, never qualification or promotion.
    /// This reads only the descriptor and original artifact files; no database is opened.
    ///
    /// # Errors
    /// Denies invalid scope, pins, artifact references, limits or SERVICE allowlists.
    pub async fn read_measurement_profile(
        path: &Path,
        sha256: &str,
        context: &LocalHomewalkContext,
    ) -> Result<MeasurementProfile, LocalReceivingStartupError> {
        measurement_read::load(path, sha256, context).await
    }

    /// Read an exact bounded source profile using the receiving file verifier.
    ///
    /// # Errors
    /// Denies changed, malformed, oversized or non-regular source files.
    pub async fn read_source_profile(
        path: &Path,
        sha256: &str,
    ) -> Result<LocalHomewalkContext, LocalReceivingStartupError> {
        let bytes = pins::Pin {
            path: path.into(),
            sha256: sha256.into(),
        }
        .read(65_536, false)
        .await?;
        LocalHomewalkContext::decode_profile(&bytes).map_err(|_| Error)
    }

    /// Read an exact bounded policy without installing or modifying it.
    ///
    /// # Errors
    /// Denies changed, malformed, oversized or non-regular source files.
    pub async fn read_source_policy(
        path: &Path,
        sha256: &str,
    ) -> Result<SourceAdmissionPolicySnapshot, LocalReceivingStartupError> {
        let bytes = pins::Pin {
            path: path.into(),
            sha256: sha256.into(),
        }
        .read(1_048_576, false)
        .await?;
        SourceAdmissionPolicySnapshot::compile(bytes.into_boxed_slice()).map_err(|_| Error)
    }

    /// Attach separately pinned identity-read and existing-index dependencies.
    /// This installs no signing key, model, index, grant or writable mapping owner.
    ///
    /// # Errors
    /// Denies absent native installation or invalid/mismatched read configuration.
    pub async fn with_native_identity_read(
        mut self,
        path: &Path,
        sha256: &str,
        context: &LocalHomewalkContext,
        database: &str,
    ) -> Result<
        (
            Self,
            crate::evidence::SiteMcapCatalog<
                crate::evidence::ManifestMcapSource,
                crate::evidence::LocalManifestEvidencePolicy,
            >,
        ),
        LocalReceivingStartupError,
    > {
        let (mapping, catalog) = identity_read::load(path, sha256, context, database).await?;
        let (profile, owner) = self.native.take().ok_or(Error)?;
        self.native = Some((profile, owner.with_reviewed_mappings(mapping)));
        Ok((self, catalog))
    }

    /// Transfer only the installed native owner to a current-read consumer.
    /// This grants no capability and mounts no import or human-teaching route.
    #[must_use]
    pub fn into_native_read_parts(self) -> Option<(WorldMemoryProfile, NativeImportOwner)> {
        self.native
    }
    /// Load only the native owner for an explicitly installed read consumer.
    /// The same closed receiving contract is verified; human-teaching installation
    /// is deliberately omitted even when that receiving option is enabled.
    ///
    /// # Errors
    /// Denies invalid pins, absent native configuration or mismatched database roles.
    pub async fn native_read_from_pinned_file(
        path: &Path,
        sha256: [u8; 32],
        context: &LocalHomewalkContext,
        policy: &SourceAdmissionPolicySnapshot,
        app_database: &str,
    ) -> Result<Self, LocalReceivingStartupError> {
        tokio::time::timeout(
            Duration::from_secs(15),
            Self::load(path, sha256, context, policy, app_database, true),
        )
        .await
        .map_err(|_| Error)?
    }

    /// Load an explicit exact local installation without provisioning authority.
    ///
    /// `context` must already match the running Hub's trusted scope. Native mode
    /// requires separate least-privilege app/receiver logins to one loopback TCP
    /// database. Existing source policy must already exist and match exactly.
    ///
    /// # Errors
    /// Denies malformed/changed files, unbounded setup and missing or broad roles.
    pub async fn from_pinned_file(
        path: &Path,
        sha256: [u8; 32],
        context: &LocalHomewalkContext,
        policy: &SourceAdmissionPolicySnapshot,
        app_database: &str,
    ) -> Result<Self, LocalReceivingStartupError> {
        tokio::time::timeout(
            Duration::from_secs(15),
            Self::load(path, sha256, context, policy, app_database, false),
        )
        .await
        .map_err(|_| Error)?
    }

    #[allow(
        clippy::too_many_lines,
        reason = "ordered startup checks for explicitly selected native and admission owners"
    )]
    async fn load(
        path: &Path,
        sha256: [u8; 32],
        context: &LocalHomewalkContext,
        policy: &SourceAdmissionPolicySnapshot,
        app_database: &str,
        native_read_only: bool,
    ) -> Result<Self, Error> {
        use std::fmt::Write as _;
        let digest = sha256
            .iter()
            .fold(String::with_capacity(64), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");
                text
            });
        let exact = pins::Pin {
            path: path.into(),
            sha256: digest,
        }
        .read(1_048_576, true)
        .await?;
        let config: wire::Receiving = serde_json::from_slice(&exact).map_err(|_| Error)?;
        let image_scope = config
            .image_teaching
            .as_ref()
            .map(|image| {
                let values = image
                    .entity_privacy_scope
                    .iter()
                    .map(|v| engram_core::entity::ScopeValue::new(v).map_err(|_| Error))
                    .collect::<Result<Vec<_>, _>>()?;
                engram_core::entity::PrivacyScope::new(values).map_err(|_| Error)
            })
            .transpose()?;
        if (!config.human_teaching_assertions
            && !config.aa9_source_verification
            && !config.app_source_verification
            && !config.app_2271d48_source_verification
            && !config.personal_source_verification
            && config.native_import.is_none())
            || (native_read_only && config.native_import.is_none())
        {
            return Err(Error);
        }
        // This read-only check precedes every append-once store constructor.
        let identity = database::app(
            app_database,
            context,
            policy,
            config.native_import.is_some(),
        )
        .await
        .map_err(|_| Error)?;
        let personal_profile = match &config.native_import {
            Some(wire::ConfiguredNative::Personal { profile, .. }) => Some(*profile),
            _ => None,
        };
        let native = match config.native_import {
            Some(wire::ConfiguredNative::Personal {
                config: native,
                profile,
            }) => Some(personal_native_owner(native, context, profile).await?),
            Some(wire::ConfiguredNative::Participant(native)) => Some(
                native_owner(
                    native,
                    context,
                    &identity,
                    config.allow_aa9_native,
                    config.allow_app_native,
                    config.allow_app_2271d48_native,
                    image_scope
                        .is_some()
                        .then_some(super::native_profile::NativeProfile::App2271d48),
                )
                .await?,
            ),
            None => None,
        };
        let human = if config.human_teaching_assertions && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                HumanTeachingAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let image = if image_scope.is_some() && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                ImageTeachingAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let image_correction = if config.image_history && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                ImageCorrectionAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let image_identity = if config.image_identity && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                ImageIdentityAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let aa9 = if config.aa9_source_verification && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                Aa9SourceAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let app = if config.app_source_verification && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                AppSourceAdmissionStore::open_local_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let app_2271d48 = if config.app_2271d48_source_verification && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            Some(
                AppSourceAdmissionStore::open_local_2271d48_candidate(
                    app_database,
                    context.clone(),
                    policy,
                )
                .await
                .map_err(|_| Error)?,
            )
        } else {
            None
        };
        let personal = if config.personal_source_verification && !native_read_only {
            let policy = SourceAdmissionPolicySnapshot::compile(
                policy.exact_bytes().to_vec().into_boxed_slice(),
            )
            .map_err(|_| Error)?;
            let profile = personal_profile.ok_or(Error)?;
            let owner = match profile {
                NativeProfile::Personal3def75f => {
                    AppSourceAdmissionStore::open_local_personal_candidate(
                        app_database,
                        context.clone(),
                        policy,
                    )
                    .await
                }
                NativeProfile::PersonalB830c82 => {
                    AppSourceAdmissionStore::open_local_personal_b830c82_candidate(
                        app_database,
                        context.clone(),
                        policy,
                    )
                    .await
                }
                NativeProfile::PersonalBounded22ba9d8 => {
                    AppSourceAdmissionStore::open_local_personal_bounded_candidate(
                        app_database,
                        context.clone(),
                        policy,
                    )
                    .await
                }
                _ => return Err(Error),
            }
            .map_err(|_| Error)?;
            Some((profile, owner))
        } else {
            None
        };
        Ok(Self {
            native,
            human,
            image,
            image_correction,
            image_identity,
            image_history: config.image_history,
            image_scope,
            aa9,
            app,
            app_2271d48,
            personal,
        })
    }

    /// Mount already-constructed owners without changing the original routes.
    pub fn into_router(self, store: Arc<Mutex<HomewalkAdmissionStore<'static>>>) -> axum::Router {
        let mut router = match self.native {
            Some((profile, owner)) => match self.image_scope {
                Some(scope) if self.image_identity.is_some() => {
                    crate::http::homewalk::router_with_native_image_identity(
                        store, profile, owner, scope,
                    )
                }
                Some(scope) if self.image_history => {
                    crate::http::homewalk::router_with_native_image_history(
                        store, profile, owner, scope,
                    )
                }
                Some(scope) => crate::http::homewalk::router_with_native_image_teaching(
                    store, profile, owner, scope,
                ),
                None => crate::http::homewalk::router_with_native_import(store, profile, owner),
            },
            None => crate::http::homewalk::router(store),
        };
        if let Some(identity) = self.image_identity {
            router = router.merge(crate::http::homewalk::image_identity_router(Arc::new(
                Mutex::new(identity),
            )));
        }
        if let Some(image) = self.image {
            router = router.merge(crate::http::homewalk::image_teaching_router(Arc::new(
                Mutex::new(image),
            )));
        }
        if let Some(correction) = self.image_correction {
            router = router.merge(crate::http::homewalk::image_correction_router(Arc::new(
                Mutex::new(correction),
            )));
        }
        if let Some(human) = self.human {
            router = router.merge(crate::http::homewalk::human_teaching_router(Arc::new(
                Mutex::new(human),
            )));
        }
        if let Some(aa9) = self.aa9 {
            router = router.merge(crate::http::homewalk::aa9_source_router(Arc::new(
                Mutex::new(aa9),
            )));
        }
        if let Some(app) = self.app {
            router = router.merge(crate::http::homewalk::app_source_router(Arc::new(
                Mutex::new(app),
            )));
        }
        if let Some(app) = self.app_2271d48 {
            router = router.merge(crate::http::homewalk::app_2271d48_source_router(Arc::new(
                Mutex::new(app),
            )));
        }
        if let Some((profile, personal)) = self.personal {
            let mount = match profile {
                NativeProfile::Personal3def75f => crate::http::homewalk::personal_source_router,
                NativeProfile::PersonalB830c82 => {
                    crate::http::homewalk::personal_b830c82_source_router
                }
                NativeProfile::PersonalBounded22ba9d8 => {
                    crate::http::homewalk::personal_bounded_source_router
                }
                _ => unreachable!("startup constructs only closed personal source owners"),
            };
            router = router.merge(mount(Arc::new(Mutex::new(personal))));
        }
        router
    }
}

async fn personal_native_owner(
    config: wire::PersonalNative,
    context: &LocalHomewalkContext,
    native_profile: NativeProfile,
) -> Result<(WorldMemoryProfile, NativeImportOwner), Error> {
    let limits = config.limits.checked_personal(native_profile)?;
    pins::path(&config.document_root)?;
    let document_manifest = config.document_manifest.read(1_048_576, false).await?;
    let policy = access::Policy::new(context, config.evidence_access)?;
    let profile = WorldMemoryProfile::decode_exact(config.world_profile.read(65_536, false).await?)
        .map_err(|_| Error)?;
    let maximum = wire::bounded(config.installation.maximum_artifact_bytes, 67_108_864)?;
    let (descriptor_ref, descriptor) = config
        .installation
        .descriptor
        .read(maximum.min(16_384))
        .await?;
    let (verifier_ref, verifier) = config.installation.verifier.read(maximum).await?;
    let (export_ref, export) = config.installation.export_policy.read(maximum).await?;
    let (personal_ref, personal) = config
        .installation
        .personal_policy
        .read(maximum.min(16_384))
        .await?;
    let install = match native_profile {
        NativeProfile::Personal3def75f => NativeVerifierInstallation::from_personal_retained,
        NativeProfile::PersonalB830c82 => {
            NativeVerifierInstallation::from_personal_b830c82_retained
        }
        NativeProfile::PersonalBounded22ba9d8 => {
            NativeVerifierInstallation::from_personal_bounded_retained
        }
        _ => return Err(Error),
    };
    let installation = install(
        RetainedNativeArtifact {
            reference: &descriptor_ref,
            bytes: &descriptor,
        },
        RetainedNativeArtifact {
            reference: &verifier_ref,
            bytes: &verifier,
        },
        RetainedNativeArtifact {
            reference: &export_ref,
            bytes: &export,
        },
        RetainedNativeArtifact {
            reference: &personal_ref,
            bytes: &personal,
        },
        maximum,
    )
    .map_err(|_| Error)?;
    let owner = NativeImportOwner::from_personal_local_sources(
        context,
        &document_manifest,
        &config.document_root,
        policy,
        installation,
        limits,
    )
    .map_err(|_| Error)?;
    Ok((profile, owner))
}

async fn native_owner(
    config: wire::Native,
    context: &LocalHomewalkContext,
    app: &database::Identity,
    allow_aa9: bool,
    allow_app: bool,
    allow_app_2271d48: bool,
    required_profile: Option<super::native_profile::NativeProfile>,
) -> Result<(WorldMemoryProfile, NativeImportOwner), Error> {
    let limits = config.limits.checked()?;
    pins::path(&config.document_root)?;
    let document_manifest = config.document_manifest.read(1_048_576, false).await?;
    let policy = access::Policy::new(context, config.evidence_access)?;
    let profile = WorldMemoryProfile::decode_exact(config.world_profile.read(65_536, false).await?)
        .map_err(|_| Error)?;
    let installation = installation(
        config.installation,
        context,
        allow_aa9,
        allow_app,
        allow_app_2271d48,
    )
    .await?;
    if required_profile.is_some_and(|profile| installation.native_profile() != profile) {
        return Err(Error);
    }
    let authority_wire = config.consent_authority.read(65_536, false).await?;
    let authority = match installation.native_profile() {
        super::native_profile::NativeProfile::Fceb11b => {
            InstalledConsentAuthority::decode(&authority_wire)
        }
        super::native_profile::NativeProfile::Aa9aad6 => {
            InstalledConsentAuthority::decode_aa9(&authority_wire)
        }
        super::native_profile::NativeProfile::App8f16d1b => {
            InstalledConsentAuthority::decode_app(&authority_wire)
        }
        super::native_profile::NativeProfile::App2271d48 => {
            InstalledConsentAuthority::decode_app_2271d48(&authority_wire)
        }
        NativeProfile::Personal3def75f
        | NativeProfile::PersonalB830c82
        | NativeProfile::PersonalBounded22ba9d8 => return Err(Error),
    }
    .map_err(|_| Error)?;
    // Only project an already canonically checked profile. The independent
    // source_purpose is not the Hub's import-use purpose or a native scope ID.
    let scope: serde_json::Value = serde_json::from_slice(&authority_wire).map_err(|_| Error)?;
    if scope["tenant_id"].as_str() != Some(context.tenant_id().to_string().as_str())
        || scope["site_id"].as_str() != Some(context.site_id().to_string().as_str())
    {
        return Err(Error);
    }
    let receiver_database =
        String::from_utf8(config.receiver_connection.read(8192, true).await?).map_err(|_| Error)?;
    database::receiver(&receiver_database, app).await?;
    let consent = CurrentConsentJournal::open_receiver(&receiver_database, authority)
        .await
        .map_err(|_| Error)?;
    let owner = NativeImportOwner::from_local_sources(
        context,
        &document_manifest,
        &config.document_root,
        policy,
        installation,
        consent,
        limits,
    )
    .map_err(|_| Error)?;
    Ok((profile, owner))
}

async fn installation(
    config: wire::Installation,
    context: &LocalHomewalkContext,
    allow_aa9: bool,
    allow_app: bool,
    allow_app_2271d48: bool,
) -> Result<NativeVerifierInstallation, Error> {
    let maximum = wire::bounded(config.maximum_artifact_bytes, 67_108_864)?;
    let (descriptor_ref, descriptor) = config.descriptor.read(16_384).await?;
    let (verifier_ref, verifier) = config.verifier.read(maximum).await?;
    let (export_ref, export) = config.export_policy.read(maximum).await?;
    let secret = if let Some(pin) = config.hmac_secret {
        Some(NativeHmacSecret::from_bytes(pin.read(128, true).await?).map_err(|_| Error)?)
    } else {
        None
    };
    let scope: serde_json::Value = serde_json::from_slice(&descriptor).map_err(|_| Error)?;
    let constructor = match scope["contract_version"].as_str() {
        Some("engram.homewalk-native-installation/v1") => NativeVerifierInstallation::from_retained,
        Some("engram.homewalk-native-installation/v2") if allow_aa9 => {
            NativeVerifierInstallation::from_aa9_retained
        }
        Some("engram.homewalk-native-installation/v3") if allow_app => {
            NativeVerifierInstallation::from_app_retained
        }
        Some("engram.homewalk-native-installation/v4") if allow_app_2271d48 => {
            NativeVerifierInstallation::from_app_2271d48_retained
        }
        _ => return Err(Error),
    };
    let installation = constructor(
        RetainedNativeArtifact {
            reference: &descriptor_ref,
            bytes: &descriptor,
        },
        RetainedNativeArtifact {
            reference: &verifier_ref,
            bytes: &verifier,
        },
        RetainedNativeArtifact {
            reference: &export_ref,
            bytes: &export,
        },
        secret,
        maximum,
    )
    .map_err(|_| Error)?;
    // Canonical descriptor already rejects unknown/duplicate fields and validates
    // native scope strings. Never convert those native strings into Engram UUIDs.
    if scope["engram_tenant_id"].as_str() != Some(context.tenant_id().to_string().as_str())
        || scope["engram_site_id"].as_str() != Some(context.site_id().to_string().as_str())
        || scope["engram_purpose"].as_str() != Some(context.purpose())
        || scope["producer_namespace"].as_str() != Some(context.producer_namespace())
        || pins::digest(scope["source_profile_sha256"].as_str().ok_or(Error)?)?
            != *context.profile_sha256()
    {
        return Err(Error);
    }
    Ok(installation)
}
