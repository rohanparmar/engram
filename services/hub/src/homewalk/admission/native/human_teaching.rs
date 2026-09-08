//! Consume a separate retained HUMAN source; never confer Review authority.

use engram_core::homewalk_profiles::WorldMemoryProfile;
use uuid::Uuid;

use super::{CapabilitySecret, Error, HomewalkAdmissionStore, NativeImportOwner};
use crate::claims::ClaimAppendReceipt;

#[cfg(test)]
#[path = "human_teaching_vectors.rs"]
mod vectors;

impl HomewalkAdmissionStore<'_> {
    /// Consume an existing native import and an independently admitted assertion.
    /// The assertion is not part of the original import key or receipt.
    ///
    /// # Errors
    /// Refuses until exact source binding and current owner checks are available.
    pub async fn append_native_human_teaching_claim(
        &mut self,
        _secret: &CapabilitySecret,
        _import_id: Uuid,
        _assertion_event_id: Uuid,
        _profile: &WorldMemoryProfile,
        _owner: &mut NativeImportOwner,
    ) -> Result<ClaimAppendReceipt, Error> {
        Err(Error::AccessDenied)
    }
}
