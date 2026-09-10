//! All-or-none catalog-backed dependency normalization in the caller transaction.

use std::collections::BTreeSet;

use engram_core::homewalk_ingest::decode_import_verification;
use engram_core::proto::HomewalkSourceSelection;
use engram_validators::homewalk_demo::Reason;
use tokio_postgres::Transaction;

use super::super::{
    imports::ImportEvidenceVerifier, review::RetainedReviews, HomewalkAdmissionError as Error,
    LocalHomewalkContext,
};
use crate::evidence::{EvidenceAccessContext, EvidenceCatalogError};
use crate::homewalk::identities::{
    normalize_identity_evidence_in_transaction, NormalizedIdentityEvidence,
};

/// Exact retained message dependency, not a count of independent observations.
#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
pub struct EvidenceDependencyRoot {
    content_sha256: [u8; 32],
    channel_id: u16,
    message_order: u64,
    log_time_ns: u64,
}

impl EvidenceDependencyRoot {
    #[must_use]
    pub const fn content_sha256(&self) -> &[u8; 32] {
        &self.content_sha256
    }
    #[must_use]
    pub const fn channel_id(&self) -> u16 {
        self.channel_id
    }
    #[must_use]
    pub const fn message_order(&self) -> u64 {
        self.message_order
    }
    #[must_use]
    pub const fn log_time_ns(&self) -> u64 {
        self.log_time_ns
    }
}

pub(crate) struct QualifiedEvidence {
    pub(crate) normalized: Option<NormalizedIdentityEvidence>,
    pub(crate) reason: Reason,
}

impl QualifiedEvidence {
    pub(crate) fn roots(
        &self,
        selections: &[HomewalkSourceSelection],
    ) -> Vec<EvidenceDependencyRoot> {
        let mut roots = BTreeSet::new();
        if let Some(normalized) = &self.normalized {
            for selection in selections {
                if let Some(entry) = normalized.get(selection) {
                    for message in entry.resolved().messages() {
                        roots.insert(EvidenceDependencyRoot {
                            content_sha256: *entry.resolved().content().as_bytes(),
                            channel_id: message.channel_id().get(),
                            message_order: message.message_order(),
                            log_time_ns: message.log_time_ns(),
                        });
                    }
                }
            }
        }
        roots.into_iter().collect()
    }
}

pub(crate) async fn normalize(
    tx: &Transaction<'_>,
    context: &LocalHomewalkContext,
    retained: &RetainedReviews,
    verifier: Option<&dyn ImportEvidenceVerifier>,
) -> Result<QualifiedEvidence, Error> {
    let Some(verifier) = verifier else {
        return Ok(QualifiedEvidence {
            normalized: None,
            reason: Reason::SourceEvidenceUnavailable,
        });
    };
    let access = EvidenceAccessContext::new(
        *context.tenant_id().as_bytes(),
        *context.site_id().as_bytes(),
        *context.operator_actor_id().as_bytes(),
        context.purpose(),
    )
    .map_err(|_| Error::AccessDenied)?;
    tx.batch_execute("SAVEPOINT engram_homewalk_qualification_evidence")
        .await
        .map_err(|_| Error::Database)?;
    let result = normalize_identity_evidence_in_transaction(
        tx,
        &access,
        retained.exact_sources(),
        verifier,
        retained.correlation().source_selections(),
    )
    .await;
    let result = result.and_then(|normalized| {
        if native_member_bytes_match(retained, &normalized)? {
            Ok(normalized)
        } else {
            Err(EvidenceCatalogError::ContentChanged)
        }
    });
    let output = match result {
        Ok(normalized) => Ok(QualifiedEvidence {
            normalized: Some(normalized),
            reason: Reason::SourceEvidenceVerified,
        }),
        Err(error) => {
            // A later missing selector cannot commit earlier canonical Segment writes.
            tx.batch_execute("ROLLBACK TO SAVEPOINT engram_homewalk_qualification_evidence")
                .await
                .map_err(|_| Error::Database)?;
            match error {
                EvidenceCatalogError::PolicyDenied
                | EvidenceCatalogError::InvalidCapability
                | EvidenceCatalogError::InvalidContext
                | EvidenceCatalogError::ScopeMismatch => Err(Error::AccessDenied),
                EvidenceCatalogError::StorageUnavailable => Err(Error::Database),
                EvidenceCatalogError::InvalidReference => Err(Error::InvalidEnvelope),
                EvidenceCatalogError::ContentChanged
                | EvidenceCatalogError::Corrupt
                | EvidenceCatalogError::CatalogConflict => Ok(QualifiedEvidence {
                    normalized: None,
                    reason: Reason::SourceEvidenceCorrupt,
                }),
                EvidenceCatalogError::SelectionAmbiguous => Ok(QualifiedEvidence {
                    normalized: None,
                    reason: Reason::SourceDerivationUnavailable,
                }),
                _ => Ok(QualifiedEvidence {
                    normalized: None,
                    reason: Reason::SourceEvidenceUnavailable,
                }),
            }
        }
    };
    tx.batch_execute("RELEASE SAVEPOINT engram_homewalk_qualification_evidence")
        .await
        .map_err(|_| Error::Database)?;
    output
}

pub(crate) fn native_member_bytes_match(
    retained: &RetainedReviews,
    normalized: &NormalizedIdentityEvidence,
) -> Result<bool, EvidenceCatalogError> {
    let native = retained
        .events()
        .get(&retained.request().request().source_verification_event_id)
        .and_then(|event| event.payload.as_ref())
        .ok_or(EvidenceCatalogError::Corrupt)?;
    let native = decode_import_verification(&native.value, retained.request())
        .map_err(|_| EvidenceCatalogError::Corrupt)?;
    for selection in retained.correlation().source_selections() {
        let entry = normalized
            .get(selection)
            .ok_or(EvidenceCatalogError::Corrupt)?;
        let member = native
            .members
            .iter()
            .find(|member| member.source.as_ref() == Some(selection))
            .ok_or(EvidenceCatalogError::Corrupt)?;
        if member.exact_sha256 != entry.resolved().content().as_bytes()
            || member.byte_count != entry.resolved().file_bytes()
        {
            return Ok(false);
        }
    }
    Ok(true)
}
