//! Actual native-source owner; current checks are never detachable permits.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use engram_core::homewalk_native_material::NativeMaterialLimits;
use engram_core::homewalk_profiles::WorldMemoryProfile;

use super::{CapabilitySecret, HomewalkAdmissionError as Error, HomewalkAdmissionStore, LocalHomewalkContext};
use crate::evidence::native_documents::LocalNativeDocumentReader;
use crate::evidence::{EvidenceAccessContext, EvidenceAccessPolicy};
use crate::homewalk::consent::CurrentConsentJournal;
use crate::homewalk::native_installation::NativeVerifierInstallation;

/// Immutable trusted startup composition and separately credentialed consent
/// receiver. No HTTP installation, hot rotation, native execution or authority.
pub struct NativeImportOwner {
    context: EvidenceAccessContext,
    reader: LocalNativeDocumentReader<Box<dyn EvidenceAccessPolicy + Send + Sync>>,
    installation: Arc<NativeVerifierInstallation>,
    consent: CurrentConsentJournal,
    limits: NativeMaterialLimits,
}

impl fmt::Debug for NativeImportOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeImportOwner([REDACTED])")
    }
}

impl NativeImportOwner {
    /// Install the existing whole-DOCUMENT reader for one exact operator scope.
    /// Quiesce the owner before replacement; construction grants no source use.
    ///
    /// # Errors
    /// Rejects invalid trusted local source configuration or zero budgets.
    pub fn from_local_sources(
        context: &LocalHomewalkContext,
        document_manifest: &[u8],
        root: &Path,
        policy: impl EvidenceAccessPolicy + Send + Sync + 'static,
        installation: NativeVerifierInstallation,
        consent: CurrentConsentJournal,
        limits: NativeMaterialLimits,
    ) -> Result<Self, Error> {
        if limits.max_input_bytes == 0 || limits.max_document_bytes == 0 || limits.max_corpus_bytes == 0 {
            return Err(Error::InvalidConfiguration);
        }
        let context = EvidenceAccessContext::new(
            *context.tenant_id().as_bytes(),
            *context.site_id().as_bytes(),
            *context.operator_actor_id().as_bytes(),
            context.purpose(),
        ).map_err(|_| Error::InvalidConfiguration)?;
        let policy: Box<dyn EvidenceAccessPolicy + Send + Sync> = Box::new(policy);
        let reader = LocalNativeDocumentReader::from_manifest(document_manifest, context.clone(), root, policy)
            .map_err(|_| Error::InvalidConfiguration)?;
        Ok(Self { context, reader, installation: Arc::new(installation), consent, limits })
    }
}

impl HomewalkAdmissionStore<'_> {
    /// Reconcile the existing exact v2 request and permanent import keys.
    /// Development checkpoint: the native owner is deliberately unavailable
    /// until current-consent and actual-byte verification are composed.
    ///
    /// # Errors
    /// This initial test seam denies every attempt; no receipt/effect is written.
    pub async fn reconcile_native_import(
        &mut self,
        _secret: &CapabilitySecret,
        _key: &str,
        _wire: &[u8],
        _profile: &WorldMemoryProfile,
        _owner: &mut NativeImportOwner,
    ) -> Result<Vec<u8>, Error> {
        Err(Error::AccessDenied)
    }
}
