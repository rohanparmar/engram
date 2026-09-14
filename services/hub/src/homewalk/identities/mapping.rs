//! Opt-in native identity effects, distinct from qualification and permission.

use ed25519_dalek::SigningKey;
use engram_core::entity::{MergePolicy, PrivacyScope};
use engram_core::proto::{
    HomewalkCandidateAssessment, HomewalkObservedIdentityDeclaration, HomewalkReviewReceipt,
    PrivacyClass,
};
use engram_core::signature::KeyValidity;
use uuid::Uuid;

use crate::homewalk::admission::{HomewalkAdmissionError as Error, LocalHomewalkContext};
use crate::homewalk::model_bindings::LocalModelBindingContext;

mod canonical;
mod claim_policy;
mod claims;
mod effects;
pub use claim_policy::NativeProposedClaimPolicy;

#[derive(Clone)]
pub(crate) struct ReviewedNativeIdentity {
    pub(crate) declaration_id: Uuid,
    pub(crate) declaration: HomewalkObservedIdentityDeclaration,
    pub(crate) assessment_id: Uuid,
    pub(crate) assessment: HomewalkCandidateAssessment,
    pub(crate) review_id: Uuid,
    pub(crate) review: HomewalkReviewReceipt,
}

pub(crate) struct ReviewedNativeIdentityCorrection {
    pub(crate) original: ReviewedNativeIdentity,
    pub(crate) replacement: ReviewedNativeIdentity,
    pub(crate) original_mapping: engram_core::proto::HomewalkEntityMapping,
}

/// One explicitly configured receiving pair, not a native/Engram equivalence.
#[derive(Eq, PartialEq)]
pub struct NativePrivacyPair {
    native: String,
    engram: PrivacyClass,
}

/// Explicit receiving configuration, not installed policy or source permission.
pub struct NativeMappingPolicy {
    pairs: Vec<NativePrivacyPair>,
    entity_scope: PrivacyScope,
    merge_policy: MergePolicy,
}
impl NativeMappingPolicy {
    /// Keep receiving classifications, Entity privacy scope and the recorded
    /// canonical merge policy distinct. No automatic merge is activated.
    /// # Errors
    /// Rejects empty, excessive or duplicate exact receiving pairs.
    pub fn new(
        pairs: Vec<NativePrivacyPair>,
        entity_scope: PrivacyScope,
        merge_policy: MergePolicy,
    ) -> Result<Self, Error> {
        if pairs.is_empty()
            || pairs.len() > 32
            || pairs
                .iter()
                .enumerate()
                .any(|(i, p)| pairs[..i].contains(p))
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(Self {
            pairs,
            entity_scope,
            merge_policy,
        })
    }
}
impl NativePrivacyPair {
    /// # Errors
    /// Rejects unknown native labels or unspecified Engram privacy.
    pub fn new(native: &str, engram: PrivacyClass) -> Result<Self, Error> {
        if !matches!(
            native,
            "PUBLIC" | "INTERNAL" | "CONFIDENTIAL" | "RESTRICTED"
        ) || engram == PrivacyClass::Unspecified
        {
            return Err(Error::InvalidConfiguration);
        }
        Ok(Self {
            native: native.into(),
            engram,
        })
    }
}

/// Immutable trusted startup composition; never an HTTP installation or permit.
pub struct NativeIdentityMappingOwner {
    context: LocalHomewalkContext,
    signer: Uuid,
    key: Option<SigningKey>,
    validity: KeyValidity,
    model: LocalModelBindingContext,
    receiving: NativeMappingPolicy,
    claims: Option<NativeProposedClaimPolicy>,
}
impl std::fmt::Debug for NativeIdentityMappingOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NativeIdentityMappingOwner([REDACTED])")
    }
}
impl NativeIdentityMappingOwner {
    /// Configure existing trusted identities only; no source policy is installed.
    /// # Errors
    /// Rejects an invalid signer identity or empty/excessive receiving policy.
    pub fn from_trusted_local(
        context: &LocalHomewalkContext,
        signer: Uuid,
        key: SigningKey,
        validity: KeyValidity,
        model: LocalModelBindingContext,
        receiving: NativeMappingPolicy,
    ) -> Result<Self, Error> {
        let mut owner =
            Self::from_trusted_local_read_only(context, signer, validity, model, receiving)?;
        owner.key = Some(key);
        Ok(owner)
    }

    /// Reopen retained mappings without installing any private signing material.
    /// Current scope, signer, validity, model and receiving checks remain required.
    /// # Errors
    /// Rejects an invalid trusted signer identity.
    pub fn from_trusted_local_read_only(
        context: &LocalHomewalkContext,
        signer: Uuid,
        validity: KeyValidity,
        model: LocalModelBindingContext,
        receiving: NativeMappingPolicy,
    ) -> Result<Self, Error> {
        if signer.get_version_num() != 7 || signer.get_variant() != uuid::Variant::RFC4122 {
            return Err(Error::InvalidConfiguration);
        }
        Ok(Self {
            context: context.clone(),
            signer,
            key: None,
            validity,
            model,
            receiving,
            claims: None,
        })
    }

    pub(crate) fn is_read_only(&self) -> bool {
        self.key.is_none()
    }

    pub(crate) fn require_writable(&self) -> Result<(), Error> {
        if self.is_read_only() {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    pub(crate) fn check_scope(&self, context: &LocalHomewalkContext) -> Result<(), Error> {
        if self.context.profile_sha256() != context.profile_sha256() {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    pub(crate) fn check_privacy(&self, native: &str, engram: i32) -> Result<(), Error> {
        if engram != self.context.privacy_class() as i32
            || !self
                .receiving
                .pairs
                .iter()
                .any(|p| p.native == native && p.engram as i32 == engram)
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    pub(crate) async fn recheck(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        policy: &engram_core::source_admission::SourceAdmissionPolicySnapshot,
        assessment: Uuid,
    ) -> Result<(), Error> {
        let now: chrono::DateTime<chrono::Utc> = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        if !self
            .validity
            .valid_at(now.timestamp(), now.timestamp_subsec_nanos())
        {
            return Err(Error::AccessDenied);
        }
        let context = crate::events::SiteEventContext::new(
            self.context.tenant_id(),
            self.context.site_id(),
            self.signer,
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        crate::events::require_current_local_candidate(tx, &context, policy)
            .await
            .map_err(|_| Error::AccessDenied)?;
        tx.query_opt("SELECT 1 FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 AND actor_id=$3 AND actor_type='SERVICE'",
            &[&self.context.tenant_id(), &self.context.site_id(), &self.signer]).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        crate::homewalk::model_bindings::resolve_in_transaction(
            tx,
            &self.model,
            policy,
            assessment,
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        Ok(())
    }
}
