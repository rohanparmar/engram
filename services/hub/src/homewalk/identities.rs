//! Durable external identity ownership; canonical identity remains authoritative.

mod evidence;
pub(crate) mod mapping;
pub(crate) use evidence::{
    normalize_identity_evidence_in_transaction, NormalizedEvidenceSelection,
    NormalizedIdentityEvidence,
};
pub use mapping::{NativeIdentityMappingOwner, NativeMappingPolicy, NativePrivacyPair};

#[cfg(test)]
#[path = "identities/evidence_tests.rs"]
mod evidence_tests;
