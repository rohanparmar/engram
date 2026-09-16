//! Whole retained native originals, preserving DOCUMENT roles and MCAP members.

use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use engram_core::event::{
    SchemaAdmission, EVIDENCE_OBJECT_EVENT_TYPE, EVIDENCE_OBJECT_SCHEMA_VERSION,
    EVIDENCE_OBJECT_TYPE_URL,
};
use engram_core::homewalk_admission::source_schema_registrations;
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, EvidenceReference, HomewalkNativeDocument,
    HomewalkNativeDocumentRole, HomewalkNativeMemberBinding, HomewalkSourceSelection,
    PrivacyClass as WirePrivacy,
};
use engram_evidence::{EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use prost::Message;
use rustix::fd::OwnedFd;
use rustix::fs::{open, openat, Mode, OFlags};
use serde::Deserialize;
use sha2_auth::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation};

const MAX_MANIFEST_BYTES: usize = 1_048_576;
const MAX_ENTRIES: usize = 4_096;
const MAX_DOCUMENT_BYTES: u64 = 268_435_456;
// Pinned Homewalk package-seal/package-verification schemas, not an operator override.
const MAX_NATIVE_ARCHIVE_BYTES: u64 = 67_108_864;

/// Stable value-free failure; source bytes, IDs, paths and credentials are hidden.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeDocumentReadError {
    InvalidConfiguration,
    ScopeMismatch,
    PolicyDenied,
    InvalidReference,
    NotFound,
    ContentChanged,
    ResourceLimit,
    SourceUnavailable,
    StorageUnavailable,
}

impl Display for NativeDocumentReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidConfiguration => "invalid native document reader configuration",
            Self::ScopeMismatch => "native document scope mismatch",
            Self::PolicyDenied => "native document access denied",
            Self::InvalidReference => "invalid native document reference",
            Self::NotFound => "native document unavailable",
            Self::ContentChanged => "native document content changed",
            Self::ResourceLimit => "native document resource limit",
            Self::SourceUnavailable => "native document source unavailable",
            Self::StorageUnavailable => "native document storage unavailable",
        })
    }
}
impl std::error::Error for NativeDocumentReadError {}
type Error = NativeDocumentReadError;

/// Private server-installed root/manifest composition. No submitted URL is used.
pub(crate) struct LocalNativeDocumentReader<Policy> {
    context: EvidenceAccessContext,
    root: Arc<OwnedFd>,
    entries: HashMap<EvidenceId, LocalLocator>,
    maximum_document_bytes: u64,
    maximum_archive_bytes: u64,
    maximum_member_bytes: u64,
    policy: Policy,
}

impl<Policy> LocalNativeDocumentReader<Policy> {
    /// Compose closed operator configuration; this creates no source authority.
    pub(crate) fn from_manifest(
        wire: &[u8],
        context: EvidenceAccessContext,
        root: &Path,
        policy: Policy,
    ) -> Result<Self, Error> {
        Self::from_versioned_manifest(wire, context, root, policy, false)
    }

    /// Selected only by the installed bounded personal owner, never by input alone.
    pub(crate) fn from_personal_bounded_manifest(
        wire: &[u8],
        context: EvidenceAccessContext,
        root: &Path,
        policy: Policy,
    ) -> Result<Self, Error> {
        Self::from_versioned_manifest(wire, context, root, policy, true)
    }

    fn from_versioned_manifest(
        wire: &[u8],
        context: EvidenceAccessContext,
        root: &Path,
        policy: Policy,
        bounded_personal: bool,
    ) -> Result<Self, Error> {
        if wire.len() > MAX_MANIFEST_BYTES || !root.is_absolute() {
            return Err(Error::InvalidConfiguration);
        }
        let manifest: Manifest =
            serde_json::from_slice(wire).map_err(|_| Error::InvalidConfiguration)?;
        let (profile, maximum, archive, member) = if bounded_personal {
            (
                "engram.local-native-documents/v2",
                1_073_741_824,
                1_073_741_824,
                536_870_912,
            )
        } else {
            (
                "engram.local-native-documents/v1",
                MAX_DOCUMENT_BYTES,
                MAX_NATIVE_ARCHIVE_BYTES,
                MAX_DOCUMENT_BYTES,
            )
        };
        if manifest.profile != profile
            || manifest.maximum_document_bytes == 0
            || manifest.maximum_document_bytes > maximum
            || manifest.entries.is_empty()
            || manifest.entries.len() > MAX_ENTRIES
            || uuid(&manifest.tenant_id)?.as_bytes() != context.tenant_id()
            || uuid(&manifest.site_id)?.as_bytes() != context.site_id()
            || uuid(&manifest.actor_id)?.as_bytes() != context.actor_id()
            || manifest.purpose != context.purpose()
        {
            return Err(Error::InvalidConfiguration);
        }
        let mut entries = HashMap::with_capacity(manifest.entries.len());
        for entry in manifest.entries {
            let evidence = EvidenceId::new(*uuid(&entry.evidence_id)?.as_bytes());
            let locator = LocalLocator::new(&manifest.root_id, &entry.relative_path)
                .map_err(|_| Error::InvalidConfiguration)?;
            if entries.insert(evidence, locator).is_some() {
                return Err(Error::InvalidConfiguration);
            }
        }
        let root = open(
            root,
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW,
            Mode::empty(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        Ok(Self {
            context,
            root: Arc::new(root),
            entries,
            maximum_document_bytes: manifest.maximum_document_bytes,
            maximum_archive_bytes: archive,
            maximum_member_bytes: member,
            policy,
        })
    }
}

/// Bytes re-opened against current evidence policy, not a native proof or permit.
pub(crate) struct VerifiedNativeDocumentBytes {
    object: VerifiedObjectBytes,
    role: HomewalkNativeDocumentRole,
}

struct VerifiedObjectBytes {
    bytes: Vec<u8>,
    sha256: [u8; 32],
    source: HomewalkSourceSelection,
    mcap: bool,
}

/// Reopened ancillary DOCUMENT original, never a selected manifest role.
pub(crate) struct VerifiedNativeAncillaryBytes(VerifiedObjectBytes);
impl VerifiedNativeAncillaryBytes {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0.bytes
    }
}

impl fmt::Debug for VerifiedNativeDocumentBytes {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("VerifiedNativeDocumentBytes([REDACTED])")
    }
}

impl VerifiedNativeDocumentBytes {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.object.bytes
    }
    pub(crate) const fn sha256(&self) -> &[u8; 32] {
        &self.object.sha256
    }
    pub(crate) fn byte_count(&self) -> u64 {
        self.object.bytes.len() as u64
    }
    pub(crate) const fn role(&self) -> HomewalkNativeDocumentRole {
        self.role
    }
    pub(crate) const fn source(&self) -> &HomewalkSourceSelection {
        &self.object.source
    }
}

/// Original manifest member identity, deliberately not a native document role.
pub(crate) struct VerifiedNativeMemberBytes {
    object: VerifiedObjectBytes,
    manifest_artifact_id: String,
}

impl fmt::Debug for VerifiedNativeMemberBytes {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("VerifiedNativeMemberBytes([REDACTED])")
    }
}

impl VerifiedNativeMemberBytes {
    pub(crate) const fn is_mcap(&self) -> bool {
        self.object.mcap
    }
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.object.bytes
    }
    pub(crate) const fn sha256(&self) -> &[u8; 32] {
        &self.object.sha256
    }
    pub(crate) fn byte_count(&self) -> u64 {
        self.object.bytes.len() as u64
    }
    pub(crate) const fn source(&self) -> &HomewalkSourceSelection {
        &self.object.source
    }
    pub(crate) fn manifest_artifact_id(&self) -> &str {
        &self.manifest_artifact_id
    }
}

impl<Policy: EvidenceAccessPolicy> LocalNativeDocumentReader<Policy> {
    /// Reopen an independently admitted whole DOCUMENT using the same current
    /// source/policy checks, without inventing a native document/member role.
    pub(crate) async fn read_ancillary_in_transaction(
        &self,
        transaction: &Transaction<'_>,
        context: &EvidenceAccessContext,
        source: &HomewalkSourceSelection,
        digest: &[u8],
        size: u64,
        exact_source_event_wire: &[u8],
    ) -> Result<VerifiedNativeAncillaryBytes, Error> {
        let selected =
            WholeObject::decode(Some(source), digest, size, exact_source_event_wire, false)?;
        self.read_object(
            transaction,
            context,
            selected,
            exact_source_event_wire,
            MAX_DOCUMENT_BYTES,
        )
        .await
        .map(VerifiedNativeAncillaryBytes)
    }

    /// Recheck the exact original source, canonical object and current local
    /// policy without reopening media. The effects owner calls this after any
    /// intervening work and again after writes, inside the same transaction.
    pub(crate) async fn recheck_in_transaction(
        &self,
        transaction: &Transaction<'_>,
        context: &EvidenceAccessContext,
        source: &HomewalkSourceSelection,
        digest: &[u8],
        size: u64,
        exact_source_event_wire: &[u8],
    ) -> Result<(), Error> {
        if context != &self.context {
            return Err(Error::ScopeMismatch);
        }
        let selected =
            WholeObject::decode(Some(source), digest, size, exact_source_event_wire, true)?;
        let locator = self
            .entries
            .get(&selected.evidence_id)
            .ok_or(Error::PolicyDenied)?;
        self.authorize(&selected, locator)?;
        require_retained(transaction, context, &selected, exact_source_event_wire).await?;
        self.authorize(&selected, locator)
    }

    /// Reopen complete DOCUMENT bytes in the caller's READ COMMITTED transaction.
    /// Current signed-source admission belongs to the retained-source owner;
    /// this read checks its exact original Event plus authoritative `EvidenceObject`.
    pub(crate) async fn read_in_transaction(
        &self,
        transaction: &Transaction<'_>,
        context: &EvidenceAccessContext,
        document: &HomewalkNativeDocument,
        exact_source_event_wire: &[u8],
    ) -> Result<VerifiedNativeDocumentBytes, Error> {
        let role = HomewalkNativeDocumentRole::try_from(document.role)
            .map_err(|_| Error::InvalidReference)?;
        if role == HomewalkNativeDocumentRole::Unspecified {
            return Err(Error::InvalidReference);
        }
        let maximum = if role == HomewalkNativeDocumentRole::Archive {
            self.maximum_archive_bytes
        } else {
            MAX_DOCUMENT_BYTES
        };
        if document.byte_count > maximum {
            return Err(Error::ResourceLimit);
        }
        let selected = WholeObject::decode(
            document.source.as_ref(),
            &document.exact_sha256,
            document.byte_count,
            exact_source_event_wire,
            false,
        )?;
        let object = self
            .read_object(
                transaction,
                context,
                selected,
                exact_source_event_wire,
                maximum,
            )
            .await?;
        Ok(VerifiedNativeDocumentBytes { object, role })
    }

    /// Reopen a native member without relabeling it as one of the ten documents.
    pub(crate) async fn read_member_in_transaction(
        &self,
        transaction: &Transaction<'_>,
        context: &EvidenceAccessContext,
        member: &HomewalkNativeMemberBinding,
        exact_source_event_wire: &[u8],
    ) -> Result<VerifiedNativeMemberBytes, Error> {
        let artifact_id = &member.manifest_artifact_id;
        if artifact_id.is_empty()
            || artifact_id.len() > 256
            || artifact_id.chars().any(char::is_control)
        {
            return Err(Error::InvalidReference);
        }
        let selected = WholeObject::decode(
            member.source.as_ref(),
            &member.exact_sha256,
            member.byte_count,
            exact_source_event_wire,
            true,
        )?;
        let object = self
            .read_object(
                transaction,
                context,
                selected,
                exact_source_event_wire,
                self.maximum_member_bytes,
            )
            .await?;
        Ok(VerifiedNativeMemberBytes {
            object,
            manifest_artifact_id: artifact_id.clone(),
        })
    }

    async fn read_object(
        &self,
        transaction: &Transaction<'_>,
        context: &EvidenceAccessContext,
        selected: WholeObject,
        exact_source_event_wire: &[u8],
        maximum: u64,
    ) -> Result<VerifiedObjectBytes, Error> {
        if context != &self.context {
            return Err(Error::ScopeMismatch);
        }
        let size = selected.object.byte_size;
        if size == 0 || size > self.maximum_document_bytes.min(maximum) {
            return Err(Error::ResourceLimit);
        }
        let locator = self
            .entries
            .get(&selected.evidence_id)
            .ok_or(Error::PolicyDenied)?;
        self.authorize(&selected, locator)?;
        require_retained(transaction, context, &selected, exact_source_event_wire).await?;
        let root = self.root.clone();
        let relative = locator.relative_path().to_owned();
        let expected = selected.sha256;
        let bytes =
            tokio::task::spawn_blocking(move || read_exact_file(&root, &relative, size, expected))
                .await
                .map_err(|_| Error::SourceUnavailable)??;
        // The retained-source owner separately rechecks current admission before
        // its effect; these checks prevent this reader returning revoked bytes.
        self.authorize(&selected, locator)?;
        require_retained(transaction, context, &selected, exact_source_event_wire).await?;
        Ok(VerifiedObjectBytes {
            bytes,
            sha256: expected,
            source: selected.source,
            mcap: selected.object.kind == EvidenceKind::Mcap as i32,
        })
    }

    fn authorize(&self, selected: &WholeObject, locator: &LocalLocator) -> Result<(), Error> {
        let operation = EvidenceOperation::OpenEventReference;
        if !self
            .policy
            .authorize_catalog_lookup(&self.context, operation, selected.evidence_id)
            || !self.policy.authorize(
                &self.context,
                operation,
                selected.evidence_id,
                selected.privacy,
            )
            || !self.policy.authorize_source(
                &self.context,
                operation,
                selected.evidence_id,
                &StableLocator::Local(locator.clone()),
            )
        {
            return Err(Error::PolicyDenied);
        }
        Ok(())
    }
}

struct WholeObject {
    event: EventEnvelope,
    object: EvidenceObject,
    evidence_id: EvidenceId,
    source: HomewalkSourceSelection,
    sha256: [u8; 32],
    privacy: PrivacyClass,
}

impl WholeObject {
    fn decode(
        source: Option<&HomewalkSourceSelection>,
        digest: &[u8],
        size: u64,
        wire: &[u8],
        allow_mcap: bool,
    ) -> Result<Self, Error> {
        let source = source.ok_or(Error::InvalidReference)?;
        let ordinal = source.evidence_ref_ordinal.ok_or(Error::InvalidReference)?;
        let event = SchemaAdmission::new(source_schema_registrations())
            .map_err(|_| Error::InvalidReference)?
            .decode(wire)
            .map_err(|_| Error::InvalidReference)?
            .event()
            .clone();
        let reference = event
            .evidence_refs
            .get(ordinal as usize)
            .ok_or(Error::InvalidReference)?;
        if source.event_id != event.event_id
            || event.event_type != EVIDENCE_OBJECT_EVENT_TYPE
            || event.schema_version != EVIDENCE_OBJECT_SCHEMA_VERSION
        {
            return Err(Error::InvalidReference);
        }
        let payload = event.payload.as_ref().ok_or(Error::InvalidReference)?;
        if payload.type_url != EVIDENCE_OBJECT_TYPE_URL {
            return Err(Error::InvalidReference);
        }
        let object = EvidenceObject::decode(payload.value.as_slice())
            .map_err(|_| Error::InvalidReference)?;
        let whole_document = object.kind == EvidenceKind::Document as i32
            && reference
                == &(EvidenceReference {
                    evidence_id: reference.evidence_id.clone(),
                    ..Default::default()
                });
        if !(whole_document || (allow_mcap && object.kind == EvidenceKind::Mcap as i32))
            || object.encrypted
            || !object.key_reference.is_empty()
            || object.evidence_id != reference.evidence_id
            || object.site_id != event.site_id
            || object.source_actor_id != event.source_actor_id
            || object.privacy_class != event.privacy_class
            || object.retention_class != event.retention_class
            || object.byte_size != size
            || object.sha256 != digest
        {
            return Err(Error::InvalidReference);
        }
        let sha256 = digest.try_into().map_err(|_| Error::InvalidReference)?;
        let evidence_id = EvidenceId::new(
            object
                .evidence_id
                .as_slice()
                .try_into()
                .map_err(|_| Error::InvalidReference)?,
        );
        let privacy = match WirePrivacy::try_from(object.privacy_class)
            .map_err(|_| Error::InvalidReference)?
        {
            WirePrivacy::Public => PrivacyClass::Public,
            WirePrivacy::SiteInternal => PrivacyClass::SiteInternal,
            WirePrivacy::Personal => PrivacyClass::Personal,
            WirePrivacy::SensitivePersonal => PrivacyClass::SensitivePersonal,
            WirePrivacy::RestrictedOperational => PrivacyClass::RestrictedOperational,
            WirePrivacy::SafetyCritical => PrivacyClass::SafetyCritical,
            WirePrivacy::Unspecified => return Err(Error::InvalidReference),
        };
        Ok(Self {
            event,
            object,
            evidence_id,
            source: source.clone(),
            sha256,
            privacy,
        })
    }
}

async fn require_retained(
    transaction: &Transaction<'_>,
    context: &EvidenceAccessContext,
    selected: &WholeObject,
    wire: &[u8],
) -> Result<(), Error> {
    let scope = transaction.query_one("SELECT engram.current_tenant_id(),engram.current_site_id(),engram.current_actor_id(),current_setting('engram.purpose',true),current_setting('transaction_isolation')", &[])
        .await.map_err(|_| Error::StorageUnavailable)?;
    let tenant = Uuid::from_bytes(*context.tenant_id());
    let site = Uuid::from_bytes(*context.site_id());
    if scope.get::<_, Option<Uuid>>(0) != Some(tenant)
        || scope.get::<_, Option<Uuid>>(1) != Some(site)
        || scope.get::<_, Option<Uuid>>(2) != Some(Uuid::from_bytes(*context.actor_id()))
        || scope.get::<_, Option<String>>(3).as_deref() != Some(context.purpose())
        || scope.get::<_, &str>(4) != "read committed"
        || selected.event.tenant_id != context.tenant_id()
        || selected.event.site_id != context.site_id()
    {
        return Err(Error::ScopeMismatch);
    }
    let event_id =
        Uuid::from_slice(&selected.event.event_id).map_err(|_| Error::InvalidReference)?;
    let evidence = Uuid::from_bytes(*selected.evidence_id.as_bytes());
    let row = transaction.query_opt("SELECT a.protobuf,a.schema_receipt,a.purpose_scope,e.event_type,e.schema_version,e.payload,e.source_actor_id,e.content_hash,e.privacy_class::text,e.purpose_scope,
        o.kind::text,o.sha256,o.byte_size::text,o.privacy_class::text,o.source_actor_id,o.purpose_scope,o.encrypted,o.key_reference,o.uri,o.mime_type,o.retention_class::text
        FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id)
        JOIN engram.evidence_objects o ON o.tenant_id=a.tenant_id AND o.site_id=a.site_id AND o.evidence_id=$4
        WHERE a.tenant_id=$1 AND a.site_id=$2 AND a.event_id=$3", &[&tenant,&site,&event_id,&evidence])
        .await.map_err(|_| Error::StorageUnavailable)?.ok_or(Error::NotFound)?;
    let event = &selected.event;
    let object = &selected.object;
    let purposes = vec![context.purpose().to_owned()];
    let privacy = WirePrivacy::try_from(object.privacy_class)
        .map_err(|_| Error::InvalidReference)?
        .as_str_name()
        .trim_start_matches("PRIVACY_CLASS_");
    let retention = engram_core::proto::RetentionClass::try_from(object.retention_class)
        .map_err(|_| Error::InvalidReference)?
        .as_str_name()
        .trim_start_matches("RETENTION_CLASS_");
    if row.get::<_, Vec<u8>>(0) != wire
        || row.get::<_, Vec<String>>(2) != purposes
        || row.get::<_, String>(3) != event.event_type
        || row.get::<_, String>(4) != event.schema_version
        || row.get::<_, Vec<u8>>(5)
            != event
                .payload
                .as_ref()
                .ok_or(Error::InvalidReference)?
                .encode_to_vec()
        || row.get::<_, Uuid>(6).as_bytes().as_slice() != event.source_actor_id
        || row.get::<_, Vec<u8>>(7) != event.content_hash
        || row.get::<_, String>(8) != privacy
        || row.get::<_, Vec<String>>(9) != purposes
        || row.get::<_, String>(10)
            != if object.kind == EvidenceKind::Mcap as i32 {
                "MCAP"
            } else {
                "DOCUMENT"
            }
        || row.get::<_, Vec<u8>>(11) != object.sha256
        || row.get::<_, String>(12).parse::<u64>().ok() != Some(object.byte_size)
        || row.get::<_, String>(13) != privacy
        || row.get::<_, Uuid>(14).as_bytes().as_slice() != object.source_actor_id
        || row.get::<_, Vec<String>>(15) != purposes
        || row.get::<_, bool>(16)
        || row.get::<_, Option<Vec<u8>>>(17).is_some()
        || row.get::<_, String>(18) != object.uri
        || row.get::<_, String>(19) != object.mime_type
        || row.get::<_, String>(20) != retention
    {
        return Err(Error::InvalidReference);
    }
    crate::homewalk::admission::decode_retained_source(wire, &row.get::<_, Vec<u8>>(1))
        .map_err(|_| Error::InvalidReference)?;
    Ok(())
}

fn read_exact_file(
    root: &OwnedFd,
    relative: &str,
    size: u64,
    digest: [u8; 32],
) -> Result<Vec<u8>, Error> {
    let components: Vec<_> = relative.split('/').collect();
    let (name, parents) = components.split_last().ok_or(Error::InvalidReference)?;
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW;
    let mut parent =
        openat(root, ".", flags, Mode::empty()).map_err(|_| Error::SourceUnavailable)?;
    for component in parents {
        parent = openat(&parent, *component, flags, Mode::empty())
            .map_err(|_| Error::SourceUnavailable)?;
    }
    let descriptor = openat(
        &parent,
        *name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| Error::SourceUnavailable)?;
    let file = File::from(descriptor);
    let before = file.metadata().map_err(|_| Error::SourceUnavailable)?;
    if !before.is_file() || before.len() != size {
        return Err(Error::ContentChanged);
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).map_err(|_| Error::ResourceLimit)?);
    file.take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::SourceUnavailable)?;
    if bytes.len() as u64 != size || Sha256::digest(&bytes).as_slice() != digest {
        return Err(Error::ContentChanged);
    }
    Ok(bytes)
}

fn uuid(value: &str) -> Result<Uuid, Error> {
    let id = Uuid::parse_str(value).map_err(|_| Error::InvalidConfiguration)?;
    if id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122 {
        return Err(Error::InvalidConfiguration);
    }
    Ok(id)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    profile: String,
    root_id: String,
    tenant_id: String,
    site_id: String,
    actor_id: String,
    purpose: String,
    maximum_document_bytes: u64,
    entries: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestEntry {
    evidence_id: String,
    relative_path: String,
}
