//! Standalone synthetic defaults; not imported by the composed native-owner test.

use engram_core::event::evidence_object_schema_registration;
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_hub::homewalk::consent::{ConsentUseRequest, CurrentConsentJournal};
use serde_json::Value;
use uuid::Uuid;

pub const PROFILE_WIRE: &[u8] =
    include_bytes!("../../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json");

pub fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent.json"
    ))
    .unwrap()
}
pub fn profile() -> Value {
    serde_json::from_slice(PROFILE_WIRE).unwrap()
}

pub fn request(vectors: &Value, purpose: &str, revision: u64) -> ConsentUseRequest {
    let p = profile();
    let body: Value = serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let (actor, key) = if revision == 1 {
        (p["receiver_actor_id"].as_str().unwrap(), "manifest_sha256")
    } else {
        (
            p["enrollment_key"]["actor_id"].as_str().unwrap(),
            "second_manifest_sha256",
        )
    };
    ConsentUseRequest::new(
        Uuid::parse_str(actor).unwrap(),
        purpose,
        body["native_session_id"].as_str().unwrap(),
        revision,
        super::setup::unhex(vectors[key].as_str().unwrap())
            .try_into()
            .unwrap(),
        [u8::try_from(revision).unwrap(); 32],
    )
    .unwrap()
}

pub async fn receiver() -> CurrentConsentJournal {
    let vectors = fixture();
    receiver_from(PROFILE_WIRE, &vectors).await
}

pub async fn receiver_from(profile_wire: &[u8], vectors: &Value) -> CurrentConsentJournal {
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&super::setup::source_policy(profile_wire, vectors))
            .unwrap()
            .into_boxed_slice(),
    )
    .unwrap();
    super::setup::receiver_with_policy(profile_wire, vectors, policy).await
}

pub async fn admit_source(
    profile_wire: &[u8],
    vectors: &Value,
    source: &Value,
    signer: &str,
    actor: &str,
) {
    let p: Value = serde_json::from_slice(profile_wire).unwrap();
    let id = |key: &str| Uuid::parse_str(p[key].as_str().unwrap()).unwrap();
    let registrations = [evidence_object_schema_registration()];
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&super::setup::source_policy(profile_wire, vectors))
            .unwrap()
            .into_boxed_slice(),
    )
    .unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        SiteEventContext::new(
            id("tenant_id"),
            id("site_id"),
            id("receiver_actor_id"),
            p["source_purpose"].as_str().unwrap(),
        )
        .unwrap(),
        &registrations,
        policy,
    )
    .await
    .unwrap();
    let exact = super::setup::signed_source(&p, vectors, source, signer, actor);
    let receipt = ledger
        .append_local_candidate_batch(&[&exact])
        .await
        .unwrap();
    assert!(
        matches!(
            receipt.results[0].disposition,
            EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
        ),
        "{:?}",
        receipt.results[0].disposition
    );
}
