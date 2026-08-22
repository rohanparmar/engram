//! One immutable localhost source-policy snapshot shared by the MVP seeders.

use ed25519_dalek::SigningKey;
use engram_core::event::{
    CORRECTION_EVENT_TYPE, EVIDENCE_OBJECT_EVENT_TYPE, MODEL_PROPOSAL_RUN_EVENT_TYPE,
};
use engram_core::source_admission::{SourceAdmissionPolicyError, SourceAdmissionPolicySnapshot};
use std::fmt::Write as _;

const TENANT_ID: &str = "01920000-0000-7000-8000-000000000001";
const SITE_ID: &str = "01920000-0000-7000-8000-000000000101";
const PRIMARY_ACTOR_ID: &str = "01920000-0000-7000-8000-000000000201";
const MODEL_ACTOR_ID: &str = "019c8f20-0000-7000-8000-000000000040";
const VLM_ROBOT_ID: &str = PRIMARY_ACTOR_ID;
const OWNERSHIP_EVENT_TYPE: &str = "engram.prototype.ownership_transfer";
const PRIMARY_PUBLIC_KEY: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

pub fn demo_source_policy() -> Result<SourceAdmissionPolicySnapshot, SourceAdmissionPolicyError> {
    let model_public_key = encode_hex(
        &SigningKey::from_bytes(&[0x2a; 32])
            .verifying_key()
            .to_bytes(),
    );
    let vlm_source_public_key = encode_hex(
        &SigningKey::from_bytes(&[0x3b; 32])
            .verifying_key()
            .to_bytes(),
    );
    let active_primary_key = serde_json::json!({
        "public_key": PRIMARY_PUBLIC_KEY,
        "not_before": {"seconds": 1_700_000_000, "nanos": 0},
        "not_after": {"seconds": 1_900_000_000, "nanos": 0},
        "lifecycle": "ACTIVE",
    });
    let policy = serde_json::json!({
        "profile": "engram.event-source-admission/draft-m1-002-v1",
        "status": "draft-candidate-not-approved",
        "policy_epoch": 1,
        "integrity_profile": "engram.event-integrity/draft-m1-002-v1",
        "integrity_profile_sha256": "b69f10334dea3e9535108e45cce48ba57d35a1e9a0588039f05eb6ec374e066d",
        "effective_at": {"seconds": 1_800_000_000, "nanos": 0},
        "sources": [
            {
                "tenant_id": uuid_simple(TENANT_ID),
                "site_id": uuid_simple(SITE_ID),
                "source_actor_id": uuid_simple(PRIMARY_ACTOR_ID),
                "allowed_event_types": [CORRECTION_EVENT_TYPE, OWNERSHIP_EVENT_TYPE],
                "keys": [active_primary_key.clone()],
            },
            {
                "tenant_id": uuid_simple(TENANT_ID),
                "site_id": uuid_simple(SITE_ID),
                "source_actor_id": uuid_simple(PRIMARY_ACTOR_ID),
                "robot_id": uuid_simple(VLM_ROBOT_ID),
                "allowed_event_types": [EVIDENCE_OBJECT_EVENT_TYPE],
                "keys": [{
                    "public_key": vlm_source_public_key,
                    "not_before": {"seconds": 1_700_000_000, "nanos": 0},
                    "not_after": {"seconds": 1_900_000_000, "nanos": 0},
                    "lifecycle": "ACTIVE",
                }],
            },
            {
                "tenant_id": uuid_simple(TENANT_ID),
                "site_id": uuid_simple(SITE_ID),
                "source_actor_id": uuid_simple(MODEL_ACTOR_ID),
                "allowed_event_types": [MODEL_PROPOSAL_RUN_EVENT_TYPE],
                "keys": [{
                    "public_key": model_public_key,
                    "not_before": {"seconds": 1_700_000_000, "nanos": 0},
                    "not_after": {"seconds": 1_900_000_000, "nanos": 0},
                    "lifecycle": "ACTIVE",
                }],
            },
        ],
    });
    SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&policy)
            .expect("fixed demo policy serializes")
            .into_boxed_slice(),
    )
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    encoded
}

fn uuid_simple(value: &str) -> String {
    value
        .chars()
        .filter(|character| *character != '-')
        .collect()
}
