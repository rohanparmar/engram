//! New independently signed semantic-corruption Event; existing originals stay immutable.
use super::{actor_at, fixture};
use engram_core::{
    demo::{self, ProcessRole},
    event::{EventSchemaRegistration, SchemaAdmission},
    proto,
    signature::{self, KeyValidity, SigningKeyRecord},
    source_admission::SourceAdmissionPolicySnapshot,
};
use engram_hub::{
    events::{EventAppendDisposition, SiteEventContext, SiteEventLedger},
    mission::MissionStore,
};
use engram_mission::MissionError;
use prost::Message;
use uuid::Uuid;

pub async fn interleave(
    owner: &mut MissionStore<'_>,
    f: &fixture::Fixture,
    registry: &[EventSchemaRegistration<'_>],
    candidate: SourceAdmissionPolicySnapshot,
) {
    let mut admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let s = &f.definition.scope;
    let current = owner
        .read(&actor_at(f, ProcessRole::Operator, 2), s.mission_id)
        .await
        .unwrap();
    let row=admin.query_one("SELECT a.protobuf,m.last_event_id FROM engram.swarm_missions m JOIN engram.event_admission_records a ON a.event_id=m.last_event_id AND a.tenant_id=m.tenant_id AND a.site_id=m.site_id WHERE m.tenant_id=$1 AND m.mission_id=$2",&[&s.tenant_id,&s.mission_id]).await.unwrap();
    let bytes: Vec<u8> = row.get(0);
    let parent: Uuid = row.get(1);
    let mut envelope = proto::EventEnvelope::decode(bytes.as_slice()).unwrap();
    let begun =
        demo::MissionRestoreEvent::decode(envelope.payload.as_ref().unwrap().value.as_slice())
            .unwrap();
    let history = demo::MissionHistoryEvent {
        schema_version: "swarm-mission-history-v1".into(),
        scope: begun.scope,
        actor_id: f.definition.operator_actor_id.as_bytes().to_vec(),
        coordinator_generation: 3,
        idempotency_key: "interleaved-independent".into(),
        request_sha256: vec![1; 32],
        mission_sequence: current.mission_sequence + 1,
        operation: Some(demo::mission_history_event::Operation::SupervisorReplaced(
            demo::SupervisorReplaced {
                supervisor_actor_id: f.definition.supervisor_actor_id.as_bytes().to_vec(),
                previous_generation: 2,
            },
        )),
    };
    let id = Uuid::now_v7();
    envelope.event_id = id.as_bytes().to_vec();
    envelope.trace_id = Uuid::now_v7().as_bytes().to_vec();
    envelope.causal_parent_ids = vec![parent.as_bytes().to_vec()];
    envelope.event_type = "engram.swarm.mission.changed".into();
    envelope.schema_version = "swarm-mission-history-v1".into();
    envelope.payload = Some(prost_types::Any {
        type_url: "type.googleapis.com/engram.demo.v1.MissionHistoryEvent".into(),
        value: history.encode_to_vec(),
    });
    envelope.content_hash.clear();
    envelope.signature = None;
    let admission = SchemaAdmission::new(registry).unwrap();
    let valid = admission.validate(envelope).unwrap();
    let key = ed25519_dalek::SigningKey::from_bytes(&[1; 32]);
    let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
    let signed = signature::sign(&valid, &SigningKeyRecord::new(&key, validity)).unwrap();
    let context = SiteEventContext::new(s.tenant_id, s.site_id, f.source, &s.purpose).unwrap();
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut ledger = SiteEventLedger::open_local_candidate(&url, context, registry, candidate)
        .await
        .unwrap();
    let appended = ledger
        .append_local_candidate_batch(&[signed.wire()])
        .await
        .unwrap();
    assert!(
        matches!(appended.results.as_slice(),[r] if matches!(r.disposition,EventAppendDisposition::Accepted(ref e) if e.event_id==id))
    );
    // Normal scoped app writes install a new invalid semantic index. No old row,
    // signature, source policy or immutability trigger is rewritten or disabled.
    let tx = admin.transaction().await.unwrap();
    tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
    tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose',$4,true)",&[&s.tenant_id.to_string(),&s.site_id.to_string(),&f.source.to_string(),&s.purpose]).await.unwrap();
    tx.execute("INSERT INTO engram.swarm_mission_history(tenant_id,site_id,purpose,purpose_scope,mission_id,mission_sequence,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5::text::numeric,$6)",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&history.mission_sequence.to_string(),&id]).await.unwrap();
    tx.execute("UPDATE engram.swarm_missions SET mission_sequence=$5::text::numeric,last_event_id=$6,coordinator_generation=3 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4",&[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&history.mission_sequence.to_string(),&id]).await.unwrap();
    tx.commit().await.unwrap();
    let operator = actor_at(f, ProcessRole::Operator, 3);
    let before = owner.read(&operator, s.mission_id).await.unwrap();
    assert_eq!(
        owner.rebuild(&operator, s.mission_id).await,
        Err(MissionError::InvalidStoredState)
    );
    assert_eq!(owner.read(&operator, s.mission_id).await.unwrap(), before);
    let retained:Vec<u8>=admin.query_one("SELECT protobuf FROM engram.event_admission_records WHERE tenant_id=$1 AND event_id=$2",&[&s.tenant_id,&id]).await.unwrap().get(0);
    assert_eq!(retained, signed.wire());
}
