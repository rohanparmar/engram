//! Durable external identity ownership; canonical identity remains authoritative.

mod evidence;
pub(crate) use evidence::{normalize_identity_evidence_in_transaction, NormalizedIdentityEvidence};

#[cfg(test)]
#[path = "identities/evidence_tests.rs"]
mod evidence_tests;
