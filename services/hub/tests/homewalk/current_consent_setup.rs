use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::SigningKey;
use engram_core::event::{evidence_object_schema_registration, SchemaAdmission};
use engram_core::proto::{
    EventEnvelope, EvidenceKind, EvidenceObject, PrivacyClass, RetentionClass,
};
use engram_core::signature::{sign, KeyValidity, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use engram_hub::events::{EventAppendDisposition, SiteEventContext, SiteEventLedger};
use engram_hub::homewalk::consent::{CurrentConsentJournal, InstalledConsentAuthority};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio_postgres::{Client, NoTls};
use uuid::Uuid;

pub fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent.json"
    ))
    .unwrap()
}
pub fn profile() -> Value {
    serde_json::from_str(include_str!(
        "../../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"
    ))
    .unwrap()
}
pub fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|b| u8::from_str_radix(std::str::from_utf8(b).unwrap(), 16).unwrap())
        .collect()
}
fn uuid(s: &str) -> Uuid {
    Uuid::parse_str(s).unwrap()
}
fn key(vectors: &Value, name: &str) -> SigningKey {
    SigningKey::from_bytes(
        &unhex(vectors["public_test_seeds_hex"][name].as_str().unwrap())
            .try_into()
            .unwrap(),
    )
}
pub async fn connect(name: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(&std::env::var(name).unwrap(), NoTls)
        .await
        .unwrap();
    tokio::spawn(async move {
        connection.await.unwrap();
    });
    client
}

pub fn signed_source(
    p: &Value,
    vectors: &Value,
    source: &Value,
    signer: &str,
    actor: &str,
) -> Vec<u8> {
    let content = STANDARD
        .decode(source["bytes_base64"].as_str().unwrap())
        .unwrap();
    let mut event = EventEnvelope::decode(
        include_bytes!("../../../../tests/fixtures/golden_event.pb").as_slice(),
    )
    .unwrap();
    let registration = evidence_object_schema_registration();
    event.event_id = uuid(source["event_id"].as_str().unwrap())
        .as_bytes()
        .to_vec();
    event.tenant_id = uuid(p["tenant_id"].as_str().unwrap()).as_bytes().to_vec();
    event.site_id = uuid(p["site_id"].as_str().unwrap()).as_bytes().to_vec();
    event.source_actor_id = uuid(actor).as_bytes().to_vec();
    event.robot_id.clear();
    event.robot_boot_id.clear();
    event.source_sequence = None;
    event.evidence_refs.clear();
    event.causal_parent_ids.clear();
    event.content_hash.clear();
    event.signature = None;
    event.privacy_class = PrivacyClass::SensitivePersonal as i32;
    event.retention_class = RetentionClass::AuditRequired as i32;
    event.observed_at = Some(prost_types::Timestamp {
        seconds: 1_767_225_600,
        nanos: 0,
    });
    event.recorded_at = event.observed_at.clone();
    let evidence = EvidenceObject {
        evidence_id: uuid(source["evidence_id"].as_str().unwrap())
            .as_bytes()
            .to_vec(),
        site_id: event.site_id.clone(),
        source_actor_id: event.source_actor_id.clone(),
        kind: EvidenceKind::Document as i32,
        uri: format!(
            "fixture-consent:{}",
            source["evidence_id"].as_str().unwrap()
        ),
        mime_type: "application/json".into(),
        byte_size: content.len() as u64,
        sha256: Sha256::digest(&content).to_vec(),
        created_at: event.observed_at.clone(),
        privacy_class: event.privacy_class,
        retention_class: event.retention_class,
        ..Default::default()
    };
    event.payload = Some(prost_types::Any {
        type_url: registration.payload_type_url.into(),
        value: evidence.encode_to_vec(),
    });
    let wire = event.encode_to_vec();
    let registrations = [registration];
    sign(
        &SchemaAdmission::new(&registrations)
            .unwrap()
            .decode(&wire)
            .unwrap(),
        &SigningKeyRecord::new(
            &key(vectors, signer),
            KeyValidity::new(1_700_000_000, 0, 1_900_000_000, 0).unwrap(),
        ),
    )
    .unwrap()
    .wire()
    .to_vec()
}

pub async fn receiver() -> CurrentConsentJournal {
    receiver_with(
        include_bytes!("../../../../specs/homewalk-demo/v1/fixtures/current-consent-profile.json"),
        &fixture(),
    )
    .await
}

/// Synthetic local enrollment setup through the real canonical source ledger.
/// Alternate vectors must carry actual matching material and public test seeds.
pub async fn receiver_with(profile_wire: &[u8], vectors: &Value) -> CurrentConsentJournal {
    let policy = SourceAdmissionPolicySnapshot::compile(
        serde_json::to_vec(&source_policy(profile_wire, vectors))
            .unwrap()
            .into_boxed_slice(),
    )
    .unwrap();
    receiver_with_policy(profile_wire, vectors, policy).await
}

/// Supply one shared canonical policy from the outset; never replace its scope.
pub async fn receiver_with_policy(
    profile_wire: &[u8],
    vectors: &Value,
    policy: SourceAdmissionPolicySnapshot,
) -> CurrentConsentJournal {
    let admin = connect("ENGRAM_CURRENT_CONSENT_ADMIN_URL").await;
    let p: Value = serde_json::from_slice(profile_wire).unwrap();
    let tenant = uuid(p["tenant_id"].as_str().unwrap());
    let site = uuid(p["site_id"].as_str().unwrap());
    admin.execute("INSERT INTO engram.tenants (tenant_id,display_name) VALUES ($1,'Synthetic consent tenant') ON CONFLICT DO NOTHING",&[&tenant]).await.unwrap();
    admin.execute("INSERT INTO engram.sites (site_id,tenant_id,display_name,purpose_scope) VALUES ($1,$2,'Synthetic consent site',ARRAY['consent-authority','fixture','second-purpose']) ON CONFLICT DO NOTHING",&[&site,&tenant]).await.unwrap();
    let enrollment: Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    for actor in [
        p["receiver_actor_id"].as_str().unwrap(),
        p["enrollment_key"]["actor_id"].as_str().unwrap(),
        p["verifier_key"]["actor_id"].as_str().unwrap(),
        enrollment["participant_authorities"][0]["key"]["actor_id"]
            .as_str()
            .unwrap(),
    ] {
        admin.execute("INSERT INTO engram.actors (tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES ($1,$2,$3,'HUMAN',ARRAY['consent-authority','fixture','second-purpose']) ON CONFLICT DO NOTHING",&[&tenant,&site,&uuid(actor)]).await.unwrap();
    }
    let authority_actor = enrollment["participant_authorities"][0]["key"]["actor_id"]
        .as_str()
        .unwrap();
    let registrations = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        SiteEventContext::new(
            tenant,
            site,
            uuid(p["receiver_actor_id"].as_str().unwrap()),
            p["source_purpose"].as_str().unwrap(),
        )
        .unwrap(),
        &registrations,
        policy,
    )
    .await
    .unwrap();
    for (source, signer, actor) in [
        (
            &enrollment["corpus"],
            "enrollment",
            p["enrollment_key"]["actor_id"].as_str().unwrap(),
        ),
        (
            &enrollment["coverage"],
            "verifier",
            p["verifier_key"]["actor_id"].as_str().unwrap(),
        ),
        (
            &enrollment["participant_authorities"][0]["attestation"],
            "participant",
            authority_actor,
        ),
        (
            &enrollment["participant_authorities"][0]["verification"],
            "verifier",
            p["verifier_key"]["actor_id"].as_str().unwrap(),
        ),
    ] {
        let wire = signed_source(&p, vectors, source, signer, actor);
        let receipt = ledger.append_local_candidate_batch(&[&wire]).await.unwrap();
        assert!(
            matches!(
                receipt.results[0].disposition,
                EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
            ),
            "{:?}",
            receipt.results[0].disposition
        );
    }
    CurrentConsentJournal::open_receiver(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        InstalledConsentAuthority::decode(profile_wire).unwrap(),
    )
    .await
    .unwrap()
}

/// Exact synthetic source rows, extendable before first canonical policy install.
pub fn source_policy(profile_wire: &[u8], vectors: &Value) -> Value {
    let p: Value = serde_json::from_slice(profile_wire).unwrap();
    let enrollment: Value =
        serde_json::from_str(vectors["enrollment_utf8"].as_str().unwrap()).unwrap();
    let authority_actor = enrollment["participant_authorities"][0]["key"]["actor_id"]
        .as_str()
        .unwrap();
    let mut policy: Value = serde_json::from_slice(include_bytes!(
        "../../../../config/event-source-admission/draft-m1-002-source-profile.json"
    ))
    .unwrap();
    policy["sources"]=Value::Array([(p["enrollment_key"]["actor_id"].as_str().unwrap(),"enrollment"),(p["verifier_key"]["actor_id"].as_str().unwrap(),"verifier"),(authority_actor,"participant")].iter().map(|(actor,name)|json!({
        "tenant_id":uuid(p["tenant_id"].as_str().unwrap()).simple().to_string(),"site_id":uuid(p["site_id"].as_str().unwrap()).simple().to_string(),"source_actor_id":uuid(actor).simple().to_string(),
        "allowed_event_types":[evidence_object_schema_registration().event_type],"keys":[{
            "public_key":hex(&key(vectors, name).verifying_key().to_bytes()),"not_before":{"seconds":1_700_000_000_i64,"nanos":0},
            "not_after":{"seconds":1_900_000_000_i64,"nanos":0},"lifecycle":"ACTIVE"}]
    })).collect());
    policy
}

pub async fn admit_source(
    profile_wire: &[u8],
    vectors: &Value,
    source: &Value,
    signer: &str,
    actor: &str,
) {
    let p: Value = serde_json::from_slice(profile_wire).unwrap();
    let registrations = [evidence_object_schema_registration()];
    let mut ledger = SiteEventLedger::open_local_candidate(
        &std::env::var("ENGRAM_CURRENT_CONSENT_OWNER_URL").unwrap(),
        SiteEventContext::new(
            uuid(p["tenant_id"].as_str().unwrap()),
            uuid(p["site_id"].as_str().unwrap()),
            uuid(p["receiver_actor_id"].as_str().unwrap()),
            p["source_purpose"].as_str().unwrap(),
        )
        .unwrap(),
        &registrations,
        SourceAdmissionPolicySnapshot::compile(
            serde_json::to_vec(&source_policy(profile_wire, vectors))
                .unwrap()
                .into_boxed_slice(),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let exact = signed_source(&p, vectors, source, signer, actor);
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

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    for b in bytes {
        write!(s, "{b:02x}").unwrap();
    }
    s
}
