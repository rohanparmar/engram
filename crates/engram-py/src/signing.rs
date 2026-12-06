use super::{now_ns, Result};
use ed25519_dalek::{Signature, Signer, SigningKey};
use engram_core::{
    event::{robot_observation_schema_registration, SchemaAdmission},
    proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass, RobotObservation},
    signature::{self, KeyValidity, SigningKeyRecord, VerificationKeyRecord},
};
use prost::Message;
use prost_types::{Any, Timestamp};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub struct Identity {
    pub key: SigningKey,
    pub tenant: Uuid,
    pub site: Uuid,
    pub actor: Uuid,
    pub boot: Uuid,
}

fn timestamp(ns: i64) -> Timestamp {
    Timestamp {
        seconds: ns.div_euclid(1_000_000_000),
        nanos: i32::try_from(ns.rem_euclid(1_000_000_000)).expect("nanosecond remainder"),
    }
}
fn validity() -> Result<KeyValidity> {
    Ok(KeyValidity::new(i64::MIN, 0, i64::MAX, 0)?)
}

impl Identity {
    pub fn event(&self, mut body: Value, robot: Uuid, seq: u64) -> Result<Value> {
        let reg = robot_observation_schema_registration();
        let id = Uuid::parse_str(body["event_id"].as_str().ok_or("event id missing")?)?;
        let world = body["world_time_ns"].as_i64().ok_or("world time missing")?;
        let record = body["record_time_ns"]
            .as_i64()
            .ok_or("record time missing")?;
        body["receipt_codec"] = json!(CODEC);
        let value = canonical_bytes(&body)?;
        let observation = RobotObservation {
            observation_type: body["kind"].as_str().ok_or("missing kind")?.into(),
            encoding: "application/json".into(),
            value_sha256: Sha256::digest(&value).to_vec(),
            value,
            metadata: None,
        };
        let mut parents = Vec::new();
        for p in body["supersedes"].as_array().ok_or("missing lineage")? {
            parents.push(
                Uuid::parse_str(p.as_str().ok_or("invalid parent")?)?
                    .as_bytes()
                    .to_vec(),
            );
        }
        parents.sort();
        let event = EventEnvelope {
            event_id: id.as_bytes().to_vec(),
            tenant_id: self.tenant.as_bytes().to_vec(),
            site_id: self.site.as_bytes().to_vec(),
            source_actor_id: self.actor.as_bytes().to_vec(),
            robot_id: robot.as_bytes().to_vec(),
            robot_boot_id: self.boot.as_bytes().to_vec(),
            source_sequence: Some(seq),
            observed_at: Some(timestamp(world)),
            recorded_at: Some(timestamp(record)),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: record / 1_000_000,
                logical_counter: 0,
                node_id: self.boot.as_bytes().to_vec(),
                source_clock_uncertainty_ms: 0,
            }),
            event_type: reg.event_type.into(),
            schema_version: reg.schema_version.into(),
            payload: Some(Any {
                type_url: reg.payload_type_url.into(),
                value: observation.encode_to_vec(),
            }),
            trace_id: id.as_bytes().to_vec(),
            causal_parent_ids: parents,
            privacy_class: PrivacyClass::SiteInternal.into(),
            retention_class: RetentionClass::TaskWindow.into(),
            ..Default::default()
        };
        let registry = [reg];
        let admission = SchemaAdmission::new(&registry)?;
        let signed = signature::sign(
            &admission.validate(event)?,
            &SigningKeyRecord::new(&self.key, validity()?),
        )?;
        let verified = signature::verify(
            admission.decode(signed.wire())?,
            &VerificationKeyRecord::new(&self.key.verifying_key(), validity()?),
        )?;
        body["emp_hex"] = json!(hex::encode(signed.wire()));
        body["blake3_hash"] = json!(hex::encode(&verified.event().content_hash));
        body["ed25519_signature"] = json!(hex::encode(
            &verified
                .event()
                .signature
                .as_ref()
                .ok_or("unsigned event")?
                .value
        ));
        body["public_key_hex"] = json!(hex::encode(self.key.verifying_key().to_bytes()));
        Ok(body)
    }
    pub fn sign_decision(&self, mut receipt: Value) -> Result<Value> {
        receipt["public_key_hex"] = json!(hex::encode(self.key.verifying_key().to_bytes()));
        receipt["receipt_codec"] = json!(CODEC);
        let hash = decision_hash(&receipt)?;
        receipt["blake3_hash"] = json!(hex::encode(hash));
        receipt["ed25519_signature"] = json!(hex::encode(self.key.sign(&hash).to_bytes()));
        Ok(receipt)
    }
    // Legacy decision signatures authenticate their original serialized order.
    // The immutable proof retains those bytes for a reordered copy of a receipt.
    pub fn verify_retained_decision(
        &self,
        db: &rusqlite::Connection,
        receipt: &Value,
    ) -> Result<bool> {
        use rusqlite::OptionalExtension;
        let Some(id) = receipt["decision_id"].as_str() else {
            return Ok(false);
        };
        let proof: Option<String> = db
            .query_row("SELECT proof FROM kernel_decision WHERE id=?", [id], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(proof) = proof else {
            return Ok(false);
        };
        let proof: Value = serde_json::from_str(&proof)?;
        let original = &proof["receipt"];
        Ok(original["decision_id"] == id
            && canonical_bytes(original)? == canonical_bytes(receipt)?
            && self.verify(original.clone())?)
    }

    pub fn verify(&self, mut receipt: Value) -> Result<bool> {
        let key = self.key.verifying_key();
        if receipt["public_key_hex"] != hex::encode(key.to_bytes()) {
            return Ok(false);
        }
        let obj = receipt.as_object_mut().ok_or("expected receipt")?;
        let digest = obj.remove("blake3_hash").ok_or("missing digest")?;
        let sig = obj.remove("ed25519_signature").ok_or("missing signature")?;
        let sig = Signature::from_slice(&receipt_hex(&sig)?)?;
        if let Some(wire) = obj.remove("emp_hex") {
            obj.remove("public_key_hex");
            let bytes = receipt_hex(&wire)?;
            let registry = [robot_observation_schema_registration()];
            let admission = SchemaAdmission::new(&registry)?;
            let verified = signature::verify(
                admission.decode(&bytes)?,
                &VerificationKeyRecord::new(&key, validity()?),
            )?;
            let env = verified.event();
            let payload = RobotObservation::decode(
                env.payload
                    .as_ref()
                    .ok_or("missing observation")?
                    .value
                    .as_slice(),
            )?;
            Ok(env
                .signature
                .as_ref()
                .is_some_and(|s| s.value == sig.to_bytes())
                && digest == hex::encode(&env.content_hash)
                && match receipt.get("receipt_codec") {
                    Some(codec) if codec == CODEC => {
                        env.encode_to_vec() == bytes && canonical_bytes(&receipt)? == payload.value
                    }
                    None => receipt == serde_json::from_slice::<Value>(&payload.value)?,
                    _ => false,
                })
        } else {
            let hash = decision_hash(&receipt)?;
            Ok(digest == hex::encode(hash) && key.verify_strict(&hash, &sig).is_ok())
        }
    }
}

fn receipt_hex(value: &Value) -> Result<Vec<u8>> {
    let text = value.as_str().ok_or("expected receipt hex")?;
    if text.bytes().any(|b| b.is_ascii_uppercase()) {
        return Err("noncanonical receipt hex".into());
    }
    Ok(hex::decode(text)?)
}

const CODEC: &str = "engram.canonical-json/v1";

// UTF-8 compact serde_json encoding, recursively sorted object keys. Arrays
// retain their order. Numbers use the round-tripping i64/u64/f64 encoding.
pub(super) fn canonical_bytes(body: &Value) -> Result<Vec<u8>> {
    let mut sorted = body.clone();
    sorted.sort_all_objects();
    Ok(serde_json::to_vec(&sorted)?)
}

fn decision_hash(body: &Value) -> Result<[u8; 32]> {
    match body.get("receipt_codec") {
        Some(codec) if codec == CODEC => Ok(blake3::derive_key(
            "engram.local-guard.decision.v2",
            &canonical_bytes(body)?,
        )),
        None => Ok(blake3::derive_key(
            "engram.local-guard.decision.v1",
            &serde_json::to_vec(body)?,
        )),
        _ => Err("unsupported receipt encoding".into()),
    }
}
pub fn identity(db: &rusqlite::Connection) -> Result<Identity> {
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).map_err(|_| "OS entropy unavailable")?;
    db.execute(
        "INSERT INTO kernel_identity VALUES (1,?1,?2,?3,?4) ON CONFLICT(singleton) DO NOTHING",
        rusqlite::params![
            secret,
            Uuid::now_v7().to_string(),
            Uuid::now_v7().to_string(),
            Uuid::now_v7().to_string()
        ],
    )?;
    let (bytes, tenant, site, actor): (Vec<u8>, String, String, String) = db.query_row(
        "SELECT key,tenant,site,actor FROM kernel_identity WHERE singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    Ok(Identity {
        key: SigningKey::from_bytes(&bytes.try_into().map_err(|_| "invalid key")?),
        tenant: tenant.parse()?,
        site: site.parse()?,
        actor: actor.parse()?,
        boot: Uuid::now_v7(),
    })
}

pub fn next_record(db: &rusqlite::Connection) -> Result<(i64, u64)> {
    let (last, seq): (Option<i64>, u64) = db.query_row(
        "SELECT (SELECT MAX(recorded) FROM kernel_event),COALESCE((SELECT MAX(seq) FROM kernel_event),0)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((
        now_ns()?.max(
            last.unwrap_or(0)
                .checked_add(1)
                .ok_or("record clock exhausted")?,
        ),
        seq,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_codec_binds_nested_values_and_keeps_legacy_preimages() {
        let db = engram_ledger::embedded::open(None).unwrap();
        let signer = identity(&db).unwrap();
        let json = json!({"z": [{"num": -0.0, "den": 5.25}], "a": 1});
        let new = signer.sign_decision(json.clone()).unwrap();
        let mut sorted = new.clone();
        sorted.sort_all_objects();
        assert!(signer.verify(sorted.clone()).unwrap());
        sorted["z"][0]["num"] = json!(0.0);
        assert!(!signer.verify(sorted).unwrap());

        let mut old = json;
        old["public_key_hex"] = json!(hex::encode(signer.key.verifying_key().to_bytes()));
        let hash = blake3::derive_key(
            "engram.local-guard.decision.v1",
            &serde_json::to_vec(&old).unwrap(),
        );
        old["blake3_hash"] = json!(hex::encode(hash));
        old["ed25519_signature"] = json!(hex::encode(signer.key.sign(&hash).to_bytes()));
        assert!(signer.verify(old.clone()).unwrap());
        let mut stored = old.clone();
        stored["decision_id"] = json!("legacy");
        stored.as_object_mut().unwrap().remove("blake3_hash");
        stored.as_object_mut().unwrap().remove("ed25519_signature");
        let hash = decision_hash(&stored).unwrap();
        stored["blake3_hash"] = json!(hex::encode(hash));
        stored["ed25519_signature"] = json!(hex::encode(signer.key.sign(&hash).to_bytes()));
        db.execute(
            "INSERT INTO kernel_decision VALUES (?,?)",
            rusqlite::params!["legacy", json!({"receipt":stored}).to_string()],
        )
        .unwrap();
        stored.sort_all_objects();
        assert!(signer.verify_retained_decision(&db, &stored).unwrap());
        stored["a"] = json!(9);
        assert!(!signer.verify_retained_decision(&db, &stored).unwrap());
        old["receipt_codec"] = json!(CODEC);
        assert!(!signer.verify(old).unwrap());
    }
}
