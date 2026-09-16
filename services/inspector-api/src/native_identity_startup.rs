//! Explicit local native-identity read composition; never issues capabilities.
use std::path::Path;
use std::sync::Arc;

use engram_core::claim::{ClaimScope, PrivacyClass, ScopeDimensions, ScopeId};
use engram_core::entity::{ScopeValue, SiteId};
use engram_core::homewalk_admission::source_schema_registrations;
use engram_hub::homewalk::admission::{CapabilitySecret, HomewalkAdmissionStore};
use engram_hub::homewalk::startup::LocalReceivingStartup;
use uuid::Uuid;

use crate::inspector::InstalledWorldReadOwner;
use crate::inspector::PostgresInspectorData;
use crate::ownership::OwnershipStore;

const SUBJECT: &str = "ENGRAM_INSPECTOR_NATIVE_READ_SUBJECT";
const SECRET: &str = "ENGRAM_INSPECTOR_NATIVE_READ_SECRET";
const READ_FILE: &str = "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_FILE";
const READ_SHA: &str = "ENGRAM_INSPECTOR_NATIVE_IDENTITY_PROFILE_SHA256";
const MEASUREMENT_FILE: &str = "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_FILE";
const MEASUREMENT_SHA: &str = "ENGRAM_INSPECTOR_NATIVE_MEASUREMENT_PROFILE_SHA256";
pub(crate) const EVIDENCE_CAPABILITY: &str = "ENGRAM_LOCAL_NATIVE_EVIDENCE_CAPABILITY";
const NATIVE_SETTINGS: [&str; 7] = [
    EVIDENCE_CAPABILITY,
    SUBJECT,
    SECRET,
    READ_FILE,
    READ_SHA,
    MEASUREMENT_FILE,
    MEASUREMENT_SHA,
];
const ERROR: &str = "native identity read configuration is unavailable or invalid";

pub(crate) fn configured() -> bool {
    NATIVE_SETTINGS
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

pub(crate) fn unavailable() -> String {
    ERROR.to_owned()
}

pub(crate) async fn load(
    ownership: Arc<OwnershipStore>,
) -> Result<Option<PostgresInspectorData>, String> {
    load_from(ownership, |name| {
        // Invalid Unicode is present but invalid, never an absent opt-in.
        std::env::var_os(name).map(|value| value.into_string().unwrap_or_default())
    })
    .await
}

// Startup-only input seam: the binary supplies its environment once, never HTTP data.
pub(crate) async fn load_from(
    ownership: Arc<OwnershipStore>,
    read: impl Fn(&str) -> Option<String>,
) -> Result<Option<PostgresInspectorData>, String> {
    if NATIVE_SETTINGS.iter().all(|name| read(name).is_none()) {
        return Ok(None);
    }
    tokio::time::timeout(
        std::time::Duration::from_secs(30),
        Box::pin(load_configured(ownership, &read)),
    )
    .await
    .map_err(|_| unavailable())?
    .map(Some)
}

fn digest(text: &str) -> Result<[u8; 32], String> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(unavailable());
    }
    let mut output = [0; 32];
    for (byte, pair) in output.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).map_err(|_| unavailable())?, 16)
            .map_err(|_| unavailable())?;
    }
    Ok(output)
}

#[allow(
    clippy::too_many_lines,
    reason = "keep pinned inputs and fail-closed owner assembly in one ordered startup sequence"
)]
async fn load_configured(
    ownership: Arc<OwnershipStore>,
    read: &impl Fn(&str) -> Option<String>,
) -> Result<PostgresInspectorData, String> {
    let required = |name: &str| {
        read(name)
            .filter(|value| !value.is_empty())
            .ok_or_else(unavailable)
    };
    let measurement_pin = if read(MEASUREMENT_FILE).is_some() || read(MEASUREMENT_SHA).is_some() {
        Some((required(MEASUREMENT_FILE)?, required(MEASUREMENT_SHA)?))
    } else {
        None
    };
    let subject_text = required(SUBJECT)?;
    let subject = Uuid::parse_str(&subject_text).map_err(|_| unavailable())?;
    if subject.to_string() != subject_text
        || subject.get_version_num() != 7
        || subject.get_variant() != uuid::Variant::RFC4122
    {
        return Err(unavailable());
    }
    let secret = CapabilitySecret::from_header(&required(SECRET)?).map_err(|_| unavailable())?;
    let profile_path = required("ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_FILE")?;
    let profile_sha = required("ENGRAM_HUB_LOCAL_HOMEWALK_PROFILE_SHA256")?;
    let policy_path = required("ENGRAM_HUB_LOCAL_SOURCE_POLICY_FILE")?;
    let policy_sha = required("ENGRAM_HUB_LOCAL_SOURCE_POLICY_SHA256")?;
    let receiving_path = required("ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_FILE")?;
    let receiving_sha = digest(&required("ENGRAM_HUB_LOCAL_HOMEWALK_RECEIVING_SHA256")?)?;
    let read_path = required(READ_FILE)?;
    let read_sha = required(READ_SHA)?;
    let database = required("ENGRAM_DATABASE_URL")?;
    if !ownership.matches_database(&database) {
        return Err(unavailable());
    }
    let context =
        LocalReceivingStartup::read_source_profile(Path::new(&profile_path), &profile_sha)
            .await
            .map_err(|_| unavailable())?;
    let installed = ownership.context();
    if context.tenant_id() != installed.tenant_id
        || context.site_id() != installed.site_id
        || context.operator_actor_id() != installed.actor_id
        || context.purpose() != installed.purpose.as_ref()
    {
        return Err(unavailable());
    }
    let measurements = if let Some((path, sha256)) = measurement_pin {
        Some(
            LocalReceivingStartup::read_measurement_profile(Path::new(&path), &sha256, &context)
                .await
                .map_err(|_| unavailable())?,
        )
    } else {
        None
    };
    let policy = LocalReceivingStartup::read_source_policy(Path::new(&policy_path), &policy_sha)
        .await
        .map_err(|_| unavailable())?;
    let scope = ClaimScope::new(
        SiteId::from_bytes(*context.site_id().as_bytes()).map_err(|_| unavailable())?,
        ScopeDimensions::new(
            ScopeId::from_bytes(*context.tenant_id().as_bytes()).map_err(|_| unavailable())?,
            None,
            None,
            None,
            None,
            None,
        ),
        ScopeValue::new(context.purpose()).map_err(|_| unavailable())?,
        None,
        vec![],
        match context.privacy_class() {
            engram_core::proto::PrivacyClass::Public => PrivacyClass::Public,
            engram_core::proto::PrivacyClass::SiteInternal => PrivacyClass::SiteInternal,
            engram_core::proto::PrivacyClass::Personal => PrivacyClass::Personal,
            engram_core::proto::PrivacyClass::SensitivePersonal => PrivacyClass::SensitivePersonal,
            engram_core::proto::PrivacyClass::RestrictedOperational => {
                PrivacyClass::RestrictedOperational
            }
            engram_core::proto::PrivacyClass::SafetyCritical => PrivacyClass::SafetyCritical,
            engram_core::proto::PrivacyClass::Unspecified => return Err(unavailable()),
        },
    )
    .map_err(|_| unavailable())?;
    let receiving = LocalReceivingStartup::native_read_from_pinned_file(
        Path::new(&receiving_path),
        receiving_sha,
        &context,
        &policy,
        &database,
    )
    .await
    .map_err(|_| unavailable())?;
    let (receiving, catalog) = receiving
        .with_native_identity_read(Path::new(&read_path), &read_sha, &context, &database)
        .await
        .map_err(|_| unavailable())?;
    let (profile, native) = receiving.into_native_read_parts().ok_or_else(unavailable)?;
    let store = HomewalkAdmissionStore::open_local_candidate(
        &database,
        context,
        source_schema_registrations(),
        policy,
    )
    .await
    .map_err(|_| unavailable())?;
    let store = store
        .with_mcap_catalog(Arc::new(catalog))
        .map_err(|_| unavailable())?;
    let owner = InstalledWorldReadOwner::new(store, secret, subject, profile, Some(native));
    let owner = match measurements {
        Some(measurements) => owner.with_measurements(measurements),
        None => owner,
    };
    PostgresInspectorData::with_world_owner(ownership, scope, owner).map_err(|_| unavailable())
}
