//! Replay qualification with new signed facts, never edits to immutable history.
use super::fixture;
use ed25519_dalek::SigningKey;
use engram_core::{
    demo::{self, mission_execution_event::Operation, ProcessRole},
    event::SchemaAdmission,
    proto,
    signature::{self, KeyValidity, SigningKeyRecord},
};
use engram_hub::{
    events::{EventAppendDisposition, SiteEventContext, SiteEventLedger},
    mission::{mission_schema_registration, GatewaySession},
};
use engram_mission::MissionError;
use prost::Message;
use serde_json::json;
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Clone, Copy, Debug)]
enum Change {
    Control,
    Request,
    Result,
    Bundle,
}

// The public history format hashes these length-framed fixture preimages. This
// prepares independently signed input; the assertion uses the public rebuild.
fn request_hash(operation: &str, parts: &[&[u8]]) -> Vec<u8> {
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0SWARM_MISSION_REQUEST\0V1\0");
    hash.update(operation.as_bytes());
    for part in parts {
        hash.update(u64::try_from(part.len()).unwrap().to_be_bytes());
        hash.update(part);
    }
    hash.finalize().to_vec()
}

fn prepare_history(
    history: &mut demo::MissionExecutionEvent,
    f: &fixture::Fixture,
    change: Change,
) {
    let Some(Operation::Requested(request)) = history.operation.as_mut() else {
        panic!("expected the original admitted denial");
    };
    assert!(request.command.is_none());
    let intent = request.intent.as_mut().unwrap();
    intent.idempotency_key = "independent-replay-fact".into();
    history.idempotency_key.clone_from(&intent.idempotency_key);
    history.request_sha256 = request_hash("skill", &[&intent.encode_to_vec()]);
    let proposal_id = Uuid::now_v7().as_bytes().to_vec();
    request
        .proposal
        .as_mut()
        .unwrap()
        .action_proposal_id
        .clone_from(&proposal_id);
    let decision = request.decision.as_mut().unwrap();
    decision.action_proposal_id = proposal_id;
    decision.decision_id = Uuid::now_v7().as_bytes().to_vec();
    let input = request.input.as_mut().unwrap();
    let evaluation = input.policy_evaluation.as_mut().unwrap();
    match change {
        Change::Request => {
            let mut value: serde_json::Value =
                serde_json::from_slice(&evaluation.request_json).unwrap();
            value["context"]["zone"] = json!("another-valid-zone");
            evaluation.request_json = serde_json::to_vec(&value).unwrap();
            evaluation.request_sha256 = Sha256::digest(&evaluation.request_json).to_vec();
        }
        Change::Result => {
            evaluation.result = proto::EvaluationResult::Allow as i32;
            decision.policy_result = evaluation.result;
        }
        // The Bundle case keeps the exact old receipt after a separately
        // admitted next policy epoch. Its bytes remain well-typed and signed.
        Change::Control | Change::Bundle => {}
    }
    let mut preimage = input.clone();
    preimage.current_state_sha256.clear();
    input.current_state_sha256 = request_hash(
        "decision-current",
        &[
            &history.scope.as_ref().unwrap().encode_to_vec(),
            &f.definition.goal_sha256,
            &f.definition.design_sha256,
            &preimage.encode_to_vec(),
        ],
    );
}

async fn projection_rows(admin: &tokio_postgres::Client, tenant: Uuid) -> serde_json::Value {
    // xmin detects replacement even if a failed rebuild produced equal values.
    admin.query_one("SELECT jsonb_build_object('tasks',(SELECT jsonb_agg(to_jsonb(x) ORDER BY task_name) FROM (SELECT *,xmin::text AS row_version FROM engram.swarm_tasks WHERE tenant_id=$1) x),'robots',(SELECT jsonb_agg(to_jsonb(x) ORDER BY robot_id) FROM (SELECT *,xmin::text AS row_version FROM engram.swarm_robots WHERE tenant_id=$1) x),'resources',(SELECT jsonb_agg(to_jsonb(x) ORDER BY resource_name) FROM (SELECT *,xmin::text AS row_version FROM engram.swarm_resources WHERE tenant_id=$1) x))", &[&tenant]).await.unwrap().get(0)
}

#[tokio::test]
#[ignore = "requires the explicit owned PostgreSQL execution harness"]
#[allow(
    clippy::too_many_lines,
    reason = "one public replay path compares three separately admitted mismatches with an unmodified control"
)]
async fn typed_cedar_history_mismatches_refuse_rebuild_without_projection_writes() {
    let url = std::env::var("ENGRAM_SWARM_TEST_URL").unwrap();
    let mut admin = fixture::connect(&std::env::var("ENGRAM_SWARM_TEST_ADMIN_URL").unwrap()).await;
    let mut registry = vec![mission_schema_registration()];
    registry.extend(engram_hub::mission::execution_schema_registrations());
    for change in [
        Change::Control,
        Change::Request,
        Change::Result,
        Change::Bundle,
    ] {
        let f = fixture::Fixture::new();
        let s = &f.definition.scope;
        f.setup(&admin).await;
        let profile = f.execution_profile(&url).await;
        let mut store = f.open(&url, &registry).await;
        let operator = f.actor(ProcessRole::Operator);
        store
            .create(&operator, &f.definition, "create")
            .await
            .unwrap();
        store
            .configure_execution(&operator, s.mission_id, &profile, "profile")
            .await
            .unwrap();
        let mut bundle = f.cedar_policy(&profile);
        bundle.cedar_policy_text.clear();
        store
            .configure_execution_policy(&operator, s.mission_id, &bundle, 0, "policy")
            .await
            .unwrap();
        store
            .assign(&f.actor(ProcessRole::Supervisor), &f.intent("assign", true))
            .await
            .unwrap();
        let gateway = GatewaySession::from_authenticated_driver(f.boot, 1, 100, 0, false).unwrap();
        let denied = store
            .request_skill(
                &f.actor(ProcessRole::Worker),
                &f.intent("denied", false),
                &gateway,
            )
            .await
            .unwrap();
        assert!(denied.execution_id.is_empty());
        let row=admin.query_one("SELECT a.protobuf FROM engram.swarm_execution_requests r JOIN engram.event_admission_records a USING(tenant_id,site_id,event_id) WHERE r.tenant_id=$1 AND r.decision_id=$2", &[&s.tenant_id,&Uuid::from_slice(&denied.decision_id).unwrap()]).await.unwrap();
        let original: Vec<u8> = row.get(0);
        let mut envelope = proto::EventEnvelope::decode(original.as_slice()).unwrap();
        let mut history = demo::MissionExecutionEvent::decode(
            envelope.payload.as_ref().unwrap().value.as_slice(),
        )
        .unwrap();
        if matches!(change, Change::Bundle) {
            bundle.policy_epoch = 2;
            bundle.policy_version = "2".into();
            store
                .configure_execution_policy(&operator, s.mission_id, &bundle, 1, "next-policy")
                .await
                .unwrap();
        }
        let current = store.read(&operator, s.mission_id).await.unwrap();
        assert_eq!(
            store.rebuild(&operator, s.mission_id).await.unwrap(),
            current
        );
        history.mission_sequence = current.mission_sequence + 1;
        prepare_history(&mut history, &f, change);

        let event_id = Uuid::now_v7();
        let parent: Uuid = admin.query_one("SELECT last_event_id FROM engram.swarm_missions WHERE tenant_id=$1 AND mission_id=$2", &[&s.tenant_id,&s.mission_id]).await.unwrap().get(0);
        envelope.event_id = event_id.as_bytes().to_vec();
        envelope.trace_id = Uuid::now_v7().as_bytes().to_vec();
        envelope.causal_parent_ids = vec![parent.as_bytes().to_vec()];
        envelope.payload.as_mut().unwrap().value = history.encode_to_vec();
        envelope.content_hash.clear();
        envelope.signature = None;
        let now = chrono::Utc::now();
        let timestamp = prost_types::Timestamp {
            seconds: now.timestamp(),
            nanos: i32::try_from(now.timestamp_subsec_nanos()).unwrap(),
        };
        envelope.observed_at = Some(timestamp);
        envelope.recorded_at = Some(timestamp);
        envelope.hlc.as_mut().unwrap().physical_time_ms = now.timestamp_millis();
        let admission = SchemaAdmission::new(&registry).unwrap();
        // All cases pass the real typed payload validator and source signature.
        let validated = admission.validate(envelope).unwrap();
        let signing_key = SigningKey::from_bytes(&[1; 32]);
        let validity = KeyValidity::new(1_700_000_000, 0, 2_100_000_000, 0).unwrap();
        let signed =
            signature::sign(&validated, &SigningKeyRecord::new(&signing_key, validity)).unwrap();
        let context = SiteEventContext::new(s.tenant_id, s.site_id, f.source, &s.purpose).unwrap();
        let mut ledger =
            SiteEventLedger::open_local_candidate(&url, context, &registry, f.policy())
                .await
                .unwrap();
        let accepted = ledger
            .append_local_candidate_batch(&[signed.wire()])
            .await
            .unwrap();
        assert!(
            matches!(accepted.results.as_slice(), [result] if matches!(result.disposition, EventAppendDisposition::Accepted(durable) if durable.event_id == event_id))
        );

        // Install only the new admitted history index/head, using normal app
        // privileges and current scope. No trigger, old row or source policy is
        // disabled/rewritten; the fixture models a corrupt semantic history.
        let tx = admin.transaction().await.unwrap();
        tx.batch_execute("SET LOCAL ROLE engram_app").await.unwrap();
        tx.query_one("SELECT set_config('engram.tenant_id',$1,true),set_config('engram.site_id',$2,true),set_config('engram.actor_id',$3,true),set_config('engram.purpose',$4,true)", &[&s.tenant_id.to_string(),&s.site_id.to_string(),&f.source.to_string(),&s.purpose]).await.unwrap();
        tx.execute("INSERT INTO engram.swarm_mission_history(tenant_id,site_id,purpose,purpose_scope,mission_id,mission_sequence,event_id) VALUES($1,$2,$3,ARRAY[$3],$4,$5::text::numeric,$6)", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&history.mission_sequence.to_string(),&event_id]).await.unwrap();
        tx.execute("UPDATE engram.swarm_missions SET mission_sequence=$5::text::numeric,last_event_id=$6 WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND mission_id=$4", &[&s.tenant_id,&s.site_id,&s.purpose,&s.mission_id,&history.mission_sequence.to_string(),&event_id]).await.unwrap();
        tx.commit().await.unwrap();
        let before = store.read(&operator, s.mission_id).await.unwrap();
        let projections = projection_rows(&admin, s.tenant_id).await;
        let immutable = admin.query("SELECT event_id,protobuf FROM engram.event_admission_records WHERE tenant_id=$1 ORDER BY event_id", &[&s.tenant_id]).await.unwrap().into_iter().map(|row|(row.get::<_,Uuid>(0),row.get::<_,Vec<u8>>(1))).collect::<Vec<_>>();
        let result = store.rebuild(&operator, s.mission_id).await;
        if matches!(change, Change::Control) {
            assert_eq!(result, Ok(before.clone()));
        } else {
            assert_eq!(result, Err(MissionError::InvalidStoredState));
            assert_eq!(projection_rows(&admin, s.tenant_id).await, projections);
        }
        assert_eq!(store.read(&operator, s.mission_id).await.unwrap(), before);
        assert_eq!(admin.query("SELECT event_id,protobuf FROM engram.event_admission_records WHERE tenant_id=$1 ORDER BY event_id", &[&s.tenant_id]).await.unwrap().into_iter().map(|row|(row.get::<_,Uuid>(0),row.get::<_,Vec<u8>>(1))).collect::<Vec<_>>(),immutable);
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.cache/swarm-evidence/execution-owner")
            .join(format!("cedar-replay-{}-{change:?}", s.mission_id));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("original.pb"), original).unwrap();
        std::fs::write(directory.join("independent-signed.pb"), signed.wire()).unwrap();
        let result_name = match result {
            Ok(_) => "ACCEPTED_CONTROL".into(),
            Err(error) => format!("{error:?}"),
        };
        let summary = json!({"change":format!("{change:?}"),"admission":"ACCEPTED","mission_sequence":history.mission_sequence,"rebuild":result_name,"immutable_events_unchanged":true,"failed_projection_row_versions_unchanged":!matches!(change,Change::Control)});
        std::fs::write(
            directory.join("result.json"),
            serde_json::to_vec_pretty(&summary).unwrap(),
        )
        .unwrap();
        println!("{summary}");
    }
}
