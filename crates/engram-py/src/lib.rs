//! `CPython` bindings for the local offline memory and guard kernel.
mod controls;
mod guard;
mod robot;
mod signing;
mod vla;
use vla::DecisionStage;

use engram_decision::local::{
    valid_digest, EmbeddedCedarEvaluator, GuardEvidence, LocalCommitRequest, RiskClass,
    LOCAL_READ_POLICY,
};
use engram_ledger::embedded;
use engram_state::{
    registry::{PredicateClaim, Status},
    PredicateRegistry, PredicateSpec,
};
use pyo3::{exceptions::PyValueError, prelude::*};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};
use signing::Identity;
use std::{
    collections::BTreeSet,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn py(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}
fn now_ns() -> Result<i64> {
    Ok(i64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos(),
    )?)
}
fn label(s: &str) -> PyResult<()> {
    if s.is_empty() || s.trim() != s || s.len() > 512 || s.chars().any(char::is_control) {
        Err(py("invalid identifier"))
    } else {
        Ok(())
    }
}
fn json_input(s: &str) -> PyResult<Value> {
    if s.len() > 1_048_576 {
        return Err(py("JSON input exceeds 1 MiB"));
    }
    serde_json::from_str(s).map_err(py)
}
#[pyclass(module = "_engram_native")]
struct NativeKernel {
    db: std::sync::Mutex<Connection>,
    owner: Identity,
    robot: robot::RobotScope,
    policy: EmbeddedCedarEvaluator,
    policy_text: String,
    policy_epoch: i64,
    registry: PredicateRegistry,
    loaded: BTreeSet<String>,
    pending_vla: Option<(Value, Instant)>,
}

fn events(
    db: &Connection,
    owner: &Identity,
    entity: &str,
    world: i64,
    record: i64,
) -> Result<Vec<Value>> {
    let mut stmt=db.prepare("SELECT receipt,id,predicate,world,recorded FROM kernel_event INDEXED BY kernel_noncontrol_cut WHERE entity=?1 AND predicate NOT IN ('EStopActive','GuardMode','ManifestDigest') AND world<=?2 AND recorded<=?3 ORDER BY recorded LIMIT 10001")?;
    let rows = stmt.query_map(params![entity, world, record], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (raw, id, predicate, w, r) = row?;
        let event: Value = serde_json::from_str(&raw)?;
        if event["entity_id"] != entity
            || event["event_id"] != id
            || event["predicate"] != predicate
            || event["world_time_ns"] != w
            || event["record_time_ns"] != r
            || !owner.verify(event.clone())?
        {
            return Err("stored claim integrity failure".into());
        }
        out.push(event);
    }
    if out.len() > 10_000 {
        return Err("claim replay budget exceeded".into());
    }
    Ok(out)
}
fn claims(events: &[Value]) -> Result<Vec<PredicateClaim>> {
    Ok(events
        .iter()
        .cloned()
        .map(serde_json::from_value)
        .collect::<std::result::Result<_, _>>()?)
}
fn current_policy(
    db: &Connection,
    robot: &str,
    epoch: i64,
    digest: &str,
) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM kernel_policy WHERE robot=?1 AND epoch=?2 AND digest=?3)",
        params![robot, epoch, digest],
        |r| r.get(0),
    )
}
fn persist(db: &Connection, receipt: &Value) -> Result<()> {
    db.execute("INSERT INTO kernel_event(id,entity,predicate,world,recorded,receipt) VALUES (?1,?2,?3,?4,?5,?6)",
        params![receipt["event_id"].as_str(),receipt["entity_id"].as_str(),receipt["predicate"].as_str(),receipt["world_time_ns"].as_i64(),
            receipt["record_time_ns"].as_i64(),receipt.to_string()])?;
    Ok(())
}

impl NativeKernel {
    fn refresh(&mut self) -> PyResult<()> {
        let mut stmt = self
            .db
            .get_mut()
            .map_err(py)?
            .prepare("SELECT name,schema FROM kernel_predicate")
            .map_err(py)?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(py)?;
        for row in rows {
            let (name, raw) = row.map_err(py)?;
            if !self.loaded.contains(&name) {
                self.registry
                    .register(&name, PredicateSpec::new(&json_input(&raw)?).map_err(py)?)
                    .map_err(py)?;
                self.loaded.insert(name);
            }
        }
        Ok(())
    }
}

#[pymethods]
impl NativeKernel {
    #[new]
    #[pyo3(signature=(db_path=None,policy_cedar=None,robot_id="robot-default"))]
    fn new(db_path: Option<&str>, policy_cedar: Option<&str>, robot_id: &str) -> PyResult<Self> {
        let mut db =
            embedded::open(db_path.filter(|p| *p != ":memory:").map(Path::new)).map_err(py)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(py)?;
        let owner = signing::identity(&tx).map_err(py)?;
        let robot = robot::RobotScope::open(&tx, robot_id, policy_cedar.is_some()).map_err(py)?;
        controls::initialize(&tx, &owner, &robot).map_err(py)?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT cedar FROM kernel_policy WHERE robot=?1",
                [&robot.wire],
                |r| r.get(0),
            )
            .optional()
            .map_err(py)?;
        let policy_text = policy_cedar
            .or(existing.as_deref())
            .unwrap_or(LOCAL_READ_POLICY)
            .to_owned();
        let policy = EmbeddedCedarEvaluator::new(&policy_text).map_err(py)?;
        tx.execute("INSERT INTO kernel_policy VALUES (?1,1,?2,?3) ON CONFLICT(robot) DO UPDATE SET epoch=epoch+1,digest=excluded.digest,cedar=excluded.cedar WHERE kernel_policy.digest!=excluded.digest",
            params![robot.wire,policy.policy_digest,policy_text]).map_err(py)?;
        let policy_epoch: i64 = tx
            .query_row(
                "SELECT epoch FROM kernel_policy WHERE robot=?1",
                [&robot.wire],
                |r| r.get(0),
            )
            .map_err(py)?;
        tx.commit().map_err(py)?;
        let mut kernel = Self {
            db: std::sync::Mutex::new(db),
            owner,
            robot,
            policy,
            policy_text,
            policy_epoch,
            registry: PredicateRegistry::default(),
            loaded: BTreeSet::new(),
            pending_vla: None,
        };
        kernel.refresh()?;
        Ok(kernel)
    }
    fn register_predicate(&mut self, name: &str, schema_json: &str) -> PyResult<()> {
        label(name)?;
        let schema = json_input(schema_json)?;
        let spec = PredicateSpec::new(&schema).map_err(py)?;
        let raw = schema.to_string();
        let tx = self
            .db
            .get_mut()
            .map_err(py)?
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(py)?;
        tx.execute(
            "INSERT INTO kernel_predicate VALUES (?1,?2) ON CONFLICT(name) DO NOTHING",
            params![name, raw],
        )
        .map_err(py)?;
        let existing: String = tx
            .query_row(
                "SELECT schema FROM kernel_predicate WHERE name=?1",
                [name],
                |r| r.get(0),
            )
            .map_err(py)?;
        if raw != existing {
            return Err(py("predicate already registered with another schema"));
        }
        if name.len() > 128 {
            return Err(py("predicate name exceeds 128 bytes"));
        }
        tx.commit().map_err(py)?;
        if self.loaded.insert(name.into()) {
            self.registry.register(name, spec).map_err(py)?;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments, reason = "published Python API")]
    #[pyo3(signature=(entity_id,predicate,value_json,robot_id,confidence,world_time_ns,evidence_hash=None,zone=None,metadata_json=None))]
    fn append_observation(
        &mut self,
        entity_id: &str,
        predicate: &str,
        value_json: &str,
        robot_id: &str,
        confidence: f64,
        world_time_ns: i64,
        evidence_hash: Option<&str>,
        zone: Option<&str>,
        metadata_json: Option<&str>,
    ) -> PyResult<String> {
        self.refresh()?;
        label(entity_id)?;
        if let Some(z) = zone {
            label(z)?;
        }
        if !self.robot.matches(robot_id) {
            return Err(py("observation source outside local robot authority"));
        }

        if !(0.0..=1.0).contains(&confidence) || evidence_hash.is_some_and(|h| !valid_digest(h)) {
            return Err(py("invalid confidence or evidence digest"));
        }
        let value = json_input(value_json)?;
        self.registry.validate(predicate, &value).map_err(py)?;
        let control = controls::NAMES.contains(&predicate);
        if control {
            controls::rank(predicate, &value).map_err(py)?;
        }
        if control
            && (!self.robot.matches(entity_id)
                || zone.is_some()
                || world_time_ns > now_ns().map_err(py)?)
        {
            return Err(py("control measurement outside current local robot scope"));
        }
        let metadata = metadata_json.map(json_input).transpose()?;
        let tx = self
            .db
            .get_mut()
            .map_err(py)?
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(py)?;
        let supersedes = if control {
            let identical = |sample: &Value| {
                sample["value"] == value
                    && sample["confidence"] == confidence
                    && sample["evidence_hash"] == json!(evidence_hash)
                    && sample["metadata"] == json!(metadata)
            };
            match controls::classify(
                &tx,
                &self.owner,
                &self.robot,
                predicate,
                world_time_ns,
                &value,
                identical,
            )
            .map_err(py)?
            {
                controls::Write::Retry(receipt) => return Ok(receipt.to_string()),
                controls::Write::Append(parent) => parent.into_iter().collect::<Vec<_>>(),
            }
        } else {
            Vec::new()
        };
        let (record, seq) = signing::next_record(&tx).map_err(py)?;
        let robot = embedded::resolve_robot(&tx, robot_id, true).map_err(py)?;
        let body = json!({
            "kind": "observation",
            "event_id": Uuid::now_v7().to_string(),
            "entity_id": entity_id,
            "predicate": predicate,
            "value": value,
            "robot_id": robot_id,
            "confidence": confidence,
            "world_time_ns": world_time_ns,
            "record_time_ns": record,
            "evidence_hash": evidence_hash,
            "zone": zone,
            "metadata": metadata,
            "supersedes": supersedes
        });
        let receipt = self.owner.event(body, robot, seq).map_err(py)?;
        persist(&tx, &receipt).map_err(py)?;
        tx.commit().map_err(py)?;
        Ok(receipt.to_string())
    }
    #[allow(clippy::too_many_arguments, reason = "published Python API")]
    #[pyo3(signature=(entity_id,predicate,value_json,authority_id,reason,world_time_ns,supersedes_event_id=None))]
    fn correct_belief(
        &mut self,
        entity_id: &str,
        predicate: &str,
        value_json: &str,
        authority_id: &str,
        reason: &str,
        world_time_ns: i64,
        supersedes_event_id: Option<&str>,
    ) -> PyResult<String> {
        self.refresh()?;
        label(authority_id)?;
        label(entity_id)?;
        if reason.trim().is_empty() || reason.len() > 4096 {
            return Err(py("correction reason required"));
        }
        if matches!(predicate, "EStopActive" | "ManifestDigest" | "GuardMode") {
            return Err(py("live controls require sensor observations"));
        }
        if !self
            .policy
            .permits_correction(authority_id, self.robot.entity(entity_id), predicate)
        {
            return Err(py("correction denied by local policy"));
        }
        let value = json_input(value_json)?;
        self.registry.validate(predicate, &value).map_err(py)?;
        let tx = self
            .db
            .get_mut()
            .map_err(py)?
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(py)?;
        let (record, seq) = signing::next_record(&tx).map_err(py)?;
        if !current_policy(
            &tx,
            &self.robot.wire,
            self.policy_epoch,
            &self.policy.policy_digest,
        )
        .map_err(py)?
        {
            return Err(py("local correction authority changed"));
        }
        let current = self
            .robot
            .read_claims(&tx, &self.owner, entity_id, world_time_ns, record)
            .map_err(py)?;
        let belief = self.registry.belief(
            self.robot.entity(entity_id),
            predicate,
            &current,
            world_time_ns,
            record,
            None,
        );
        let mut zone = belief.zone;
        let targets = if let Some(id) = supersedes_event_id {
            if !belief.supporting_event_ids.iter().any(|s| s == id) {
                return Err(py("target does not support current belief"));
            }
            zone = current
                .iter()
                .find(|c| c.event_id == id)
                .and_then(|c| c.zone.clone());
            vec![id.to_owned()]
        } else {
            if zone.is_none()
                && current
                    .iter()
                    .filter(|c| belief.supporting_event_ids.contains(&c.event_id))
                    .any(|c| c.zone.is_some())
            {
                return Err(py("cross-zone correction requires an explicit target"));
            }
            belief.supporting_event_ids
        };
        if targets.is_empty() {
            return Err(py("no current claim to supersede"));
        }
        let robot = embedded::resolve_robot(&tx, &self.robot.wire, false).map_err(py)?;
        let body = json!({
            "kind": "local_correction",
            "event_id": Uuid::now_v7().to_string(),
            "entity_id": entity_id,
            "predicate": predicate,
            "value": value,
            "robot_id": self.robot.name,
            "confidence": 1.0,
            "world_time_ns": world_time_ns,
            "record_time_ns": record,
            "authority_id": authority_id,
            "reason": reason,
            "policy_digest": self.policy.policy_digest,
            "supersedes": targets,
            "zone": zone,
            "evidence_hash": null
        });
        let receipt = self.owner.event(body, robot, seq).map_err(py)?;
        persist(&tx, &receipt).map_err(py)?;
        tx.commit().map_err(py)?;
        Ok(receipt.to_string())
    }
    #[pyo3(signature=(entity_id,predicate,world_time_ns=None,record_time_ns=None))]
    fn query_belief(
        &mut self,
        entity_id: &str,
        predicate: &str,
        world_time_ns: Option<i64>,
        record_time_ns: Option<i64>,
    ) -> PyResult<String> {
        self.refresh()?;
        let world = world_time_ns.unwrap_or(now_ns().map_err(py)?);
        let record = record_time_ns.unwrap_or(i64::MAX);
        let tx = self.db.get_mut().map_err(py)?.transaction().map_err(py)?;
        let db = &tx;
        let claims = if controls::NAMES.contains(&predicate) {
            let event = controls::for_entity(
                db,
                &self.owner,
                &self.robot,
                entity_id,
                predicate,
                world,
                record,
            )
            .map_err(py)?;
            let mut claims = event
                .map(serde_json::from_value::<PredicateClaim>)
                .transpose()
                .map_err(py)?
                .into_iter()
                .collect::<Vec<_>>();
            for claim in &mut claims {
                self.robot
                    .entity(entity_id)
                    .clone_into(&mut claim.entity_id);
            }
            claims
        } else {
            self.robot
                .read_claims(db, &self.owner, entity_id, world, record)
                .map_err(py)?
        };
        let mut belief = self.registry.belief(
            self.robot.entity(entity_id),
            predicate,
            &claims,
            world,
            record,
            None,
        );
        entity_id.clone_into(&mut belief.entity_id);
        Ok(json!(belief).to_string())
    }
    #[pyo3(signature=(limit=500,entity_id=None))]
    fn list_events(&mut self, limit: u32, entity_id: Option<&str>) -> PyResult<String> {
        if limit > 10000 {
            return Err(py("event limit exceeds 10000"));
        }
        let mut stmt=self.db.get_mut().map_err(py)?.prepare("SELECT receipt FROM kernel_event WHERE (?1 IS NULL OR entity=?1 OR entity=?3) ORDER BY recorded DESC LIMIT ?2").map_err(py)?;
        let rows = stmt
            .query_map(
                params![
                    entity_id.map(|id| self.robot.entity(id)),
                    limit,
                    entity_id
                        .filter(|id| self.robot.matches(id))
                        .map(|_| &self.robot.wire)
                ],
                |r| r.get::<_, String>(0),
            )
            .map_err(py)?;
        let mut out = Vec::new();
        for row in rows {
            let event: Value = serde_json::from_str(&row.map_err(py)?).map_err(py)?;
            if !self.owner.verify(event.clone()).map_err(py)? {
                return Err(py("stored claim integrity failure"));
            }
            out.push(event);
        }
        Ok(json!(out).to_string())
    }
    fn verify_receipt(&self, receipt_json: &str) -> bool {
        let Ok(receipt) = serde_json::from_str::<Value>(receipt_json) else {
            return false;
        };
        if receipt.get("receipt_codec").is_some() || receipt.get("emp_hex").is_some() {
            return self.owner.verify(receipt).unwrap_or(false);
        }
        self.owner.verify(receipt.clone()).unwrap_or(false)
            || self.db.lock().is_ok_and(|db| {
                self.owner
                    .verify_retained_decision(&db, &receipt)
                    .unwrap_or(false)
            })
    }
    fn export_proof_bundle(&mut self, decision_id: &str) -> PyResult<String> {
        let raw: String = self
            .db
            .get_mut()
            .map_err(py)?
            .query_row(
                "SELECT proof FROM kernel_decision WHERE id=?1",
                [decision_id],
                |r| r.get(0),
            )
            .map_err(py)?;
        let mut bundle: Value = serde_json::from_str(&raw).map_err(py)?;
        let receipt = &bundle["receipt"];
        let policy = bundle["policy"]["cedar"]
            .as_str()
            .ok_or_else(|| py("missing policy"))?;
        let claims = bundle["claims"]
            .as_array()
            .ok_or_else(|| py("missing claims"))?;
        let bytes = if receipt.get("receipt_codec").is_some() {
            signing::canonical_bytes(&bundle["claims"]).map_err(py)?
        } else {
            serde_json::to_vec(claims).map_err(py)?
        };
        let claims_hash = blake3::hash(&bytes).to_hex().to_string();
        if bundle["decision_id"] != decision_id
            || receipt["decision_id"] != decision_id
            || !self.owner.verify(receipt.clone()).map_err(py)?
            || bundle["beliefs"] != receipt["belief_snapshot"]
            || claims_hash != receipt["claims_digest"]
            || bundle["policy"]["digest"] != receipt["policy_digest"]
            || blake3::hash(policy.as_bytes()).to_hex().as_str() != receipt["policy_digest"]
        {
            return Err(py("stored proof integrity failure"));
        }
        if let Some(digest) = receipt.get("preview_digest") {
            let preview = &bundle["proposal_receipt"];
            if preview["blake3_hash"] != *digest
                || preview["decision_id"] != decision_id
                || !self.owner.verify(preview.clone()).map_err(py)?
            {
                return Err(py("proposal receipt integrity failure"));
            }
        }
        if let Some(ancestor) = bundle.get("expired_receipt") {
            if ancestor["decision_id"] != receipt["expired_decision_id"]
                || !self.owner.verify(ancestor.clone()).map_err(py)?
            {
                return Err(py("expired receipt integrity failure"));
            }
        }
        let ancestors =
            controls::ancestors(self.db.get_mut().map_err(py)?, &self.owner, claims).map_err(py)?;
        if !ancestors.is_empty() {
            bundle["control_ancestors"] = json!(ancestors);
        }
        Ok(bundle.to_string())
    }
    #[pyo3(signature=(task,entity_ids,token_budget=512,world_time_ns=None,record_time_ns=None))]
    fn compile_memory(
        &mut self,
        task: &str,
        entity_ids: Vec<String>,
        token_budget: usize,
        world_time_ns: Option<i64>,
        record_time_ns: Option<i64>,
    ) -> PyResult<String> {
        self.refresh()?;
        let world = world_time_ns.unwrap_or(now_ns().map_err(py)?);
        let record = record_time_ns.unwrap_or(i64::MAX);
        let tx = self.db.get_mut().map_err(py)?.transaction().map_err(py)?;
        let mut summary = Vec::new();
        for entity in entity_ids.into_iter().collect::<BTreeSet<_>>() {
            let claims = self
                .robot
                .read_claims(&tx, &self.owner, &entity, world, record)
                .map_err(py)?;
            let predicates: BTreeSet<_> = claims.iter().map(|c| &c.predicate).collect();
            if predicates.is_empty() {
                summary.push(json!({"entity_id":entity,"status":"UNKNOWN"}));
            }
            for predicate in predicates {
                let b = self.registry.belief(
                    self.robot.entity(&entity),
                    predicate,
                    &claims,
                    world,
                    record,
                    None,
                );
                summary.push(json!({"entity_id":entity,"predicate":predicate,"status":b.status,"value":b.value}));
            }
        }
        let mut result = json!({"task":task,"beliefs":summary});
        if result.to_string().len() > token_budget {
            for item in result["beliefs"].as_array_mut().expect("array") {
                item.as_object_mut().expect("object").remove("value");
            }
        }
        let out = result.to_string();
        if out.len() > token_budget {
            return Err(py("budget cannot represent all required belief statuses"));
        }
        Ok(out)
    }

    fn authorize_action(&mut self, request_json: &str) -> PyResult<String> {
        self.decide(&json_input(request_json)?, &DecisionStage::Direct)
    }

    fn preview_vla_action(&mut self, request_json: &str) -> PyResult<String> {
        self.pending_vla = None;
        self.decide(&json_input(request_json)?, &DecisionStage::Preview)
    }

    #[pyo3(signature=(proposal_id, feedback_json, confirm, rejection=None))]
    fn finish_vla_action(
        &mut self,
        proposal_id: &str,
        feedback_json: &str,
        confirm: &Bound<'_, PyAny>,
        rejection: Option<&str>,
    ) -> PyResult<String> {
        let Some((preview, deadline)) = &self.pending_vla else {
            return Err(py("no outstanding VLA proposal"));
        };
        if preview["decision_id"] != proposal_id {
            return Err(py("superseded VLA proposal"));
        }
        let stage = DecisionStage::Handoff {
            preview: preview.clone(),
            feedback: json_input(feedback_json)?,
            confirm,
            deadline: *deadline,
            rejection,
        };
        let request = preview["request"].clone();
        self.pending_vla = None;
        self.decide(&request, &stage)
    }
}

impl NativeKernel {
    fn decide(&mut self, request_value: &Value, stage: &DecisionStage<'_, '_>) -> PyResult<String> {
        self.refresh()?;
        let start = Instant::now();
        let mut req = self.robot.parse_request(request_value)?;
        let tx = self
            .db
            .get_mut()
            .map_err(py)?
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(py)?;
        let lease_start = Instant::now();
        let now = now_ns().map_err(py)?;
        // A historical cut may support memory queries, never current action authority.
        let authority_current = current_policy(
            &tx,
            &self.robot.wire,
            self.policy_epoch,
            &self.policy.policy_digest,
        )
        .map_err(py)?;
        let (chain, snapshot) = guard::read_snapshot(
            &tx,
            &self.owner,
            &self.registry,
            &mut req,
            now,
            &self.robot,
            authority_current,
        )
        .map_err(py)?;
        let (chain, claims_digest) =
            guard::proof_claims(chain, snapshot.support.clone()).map_err(py)?;
        let limits = stage.check(
            &req,
            &snapshot,
            &claims_digest,
            (self.policy_epoch, &self.policy.policy_digest),
            now,
            lease_start,
        )?;
        let decision = self.policy.evaluate(&req, &snapshot.evidence, lease_start);
        let lease_expires_ns = limits.lease_expiry(&decision, now);
        let expired = || {
            limits.expired()
                || decision
                    .lease
                    .as_ref()
                    .is_some_and(|lease| !lease.valid_at(Instant::now(), &decision.action_digest))
        };
        let mut reasons = decision.reasons;
        let verdict = limits.verdict(decision.verdict, &mut reasons, expired());
        let id = &limits.id;
        let mut body = json!({
            "decision_id": id,
            "allow": verdict == "ALLOW",
            "verdict": verdict,
            "reasons": reasons,
            "degraded_mode": req.degraded_mode,
            "policy_engine": "cedar-rust",
            "lease_expires_ns": if verdict == "ALLOW" { lease_expires_ns } else { None },
            "evaluated_at_ns": now,
            "latency_us": start.elapsed().as_micros(),
            "kernel": "rust-pyo3",
            "policy_digest": self.policy.policy_digest,
            "authority_epoch": self.policy_epoch,
            "effective_risk_class": req.risk_class,
            "action_digest": decision.action_digest,
            "request": request_value,
            "claims_digest": claims_digest
        });
        snapshot.bind(&mut body);
        stage.bind(&mut body);
        let receipt = self.owner.sign_decision(body).map_err(py)?;
        if verdict == "READY" {
            self.pending_vla = Some((receipt.clone(), limits.deadline.expect("VLA deadline")));
            return Ok(receipt.to_string());
        }
        let mut proof = json!({
            "decision_id": id,
            "claims": chain,
            "beliefs": snapshot.facts,
            "policy": {"cedar": self.policy_text, "digest": self.policy.policy_digest},
            "receipt": receipt
        });
        if let DecisionStage::Handoff { preview, .. } = stage {
            proof["proposal_receipt"] = preview.clone();
        }
        let receipt = persist_final_decision(tx, &self.owner, &mut proof, receipt, |r| {
            stage.final_restriction(&self.owner, r, expired)
        })?;
        if matches!(stage, DecisionStage::Direct) && verdict == "ALLOW" && expired() {
            return record_expiry(
                self.db.get_mut().map_err(py)?,
                &self.owner,
                id,
                receipt,
                proof,
            );
        }
        Ok(receipt.to_string())
    }
}

fn persist_final_decision(
    mut tx: rusqlite::Transaction<'_>,
    owner: &Identity,
    proof: &mut Value,
    mut receipt: Value,
    reject: impl FnOnce(&Value) -> PyResult<Option<&'static str>>,
) -> PyResult<Value> {
    let id = receipt["decision_id"]
        .as_str()
        .expect("decision ID")
        .to_owned();
    let insert = "INSERT INTO kernel_decision VALUES (?1,?2)";
    if receipt.get("preview_digest").is_some() && receipt["allow"] == true {
        let mut candidate = tx.savepoint().map_err(py)?;
        candidate
            .execute(insert, params![id, proof.to_string()])
            .map_err(py)?;
        // Even uncommitted decisions are immutable. On refusal discard this
        // candidate insert and write only the signed denial in the outer transaction.
        if let Some(reason) = reject(&receipt)? {
            candidate.rollback().map_err(py)?;
            receipt = vla::refused_receipt(owner, receipt, reason)?;
            proof["receipt"] = receipt.clone();
            candidate
                .execute(insert, params![id, proof.to_string()])
                .map_err(py)?;
        }
        candidate.commit().map_err(py)?;
    } else {
        tx.execute(insert, params![id, proof.to_string()])
            .map_err(py)?;
    }
    tx.commit().map_err(py)?;
    Ok(receipt)
}

fn record_expiry(
    db: &Connection,
    owner: &Identity,
    id: &str,
    receipt: Value,
    proof: Value,
) -> PyResult<String> {
    let mut expired = receipt;
    let obj = expired.as_object_mut().expect("receipt object");
    obj.remove("blake3_hash");
    obj.remove("ed25519_signature");
    let new_id = Uuid::now_v7().to_string();
    expired["decision_id"] = json!(new_id);
    expired["expired_decision_id"] = json!(id);
    expired["verdict"] = json!("DENY");
    expired["allow"] = json!(false);
    expired["lease_expires_ns"] = Value::Null;
    expired["reasons"] = json!(["LEASE_EXPIRED"]);
    let terminal = owner.sign_decision(expired).map_err(py)?;
    let mut bundle = proof;
    bundle["decision_id"] = json!(new_id);
    bundle["expired_receipt"] = bundle["receipt"].clone();
    bundle["receipt"] = terminal.clone();
    db.execute(
        "INSERT INTO kernel_decision VALUES (?1,?2)",
        params![new_id, bundle.to_string()],
    )
    .map_err(py)?;
    Ok(terminal.to_string())
}

#[pymodule]
fn _engram_native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<NativeKernel>()
}
