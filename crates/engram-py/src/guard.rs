use super::{
    json, BTreeSet, GuardEvidence, LocalCommitRequest, PredicateClaim, PredicateRegistry,
    RiskClass, Status, Value,
};
use engram_state::registry::RegisteredBelief;

pub(super) struct Snapshot {
    pub facts: serde_json::Map<String, Value>,
    pub estop: RegisteredBelief,
    pub manifest: RegisteredBelief,
    pub mode: RegisteredBelief,
    pub classification: [RegisteredBelief; 2],
    pub evidence: GuardEvidence,
    pub support: BTreeSet<String>,
}

fn apply_risk_floor(
    registry: &PredicateRegistry,
    req: &mut LocalCommitRequest,
    target: &[PredicateClaim],
    world: i64,
) -> [RegisteredBelief; 2] {
    let protected = registry.belief(
        &req.target_entity,
        "ProtectedObject",
        target,
        world,
        i64::MAX,
        None,
    );
    let hazard = registry.belief(
        &req.target_entity,
        "HazardClass",
        target,
        world,
        i64::MAX,
        None,
    );
    if protected
        .value
        .as_ref()
        .is_some_and(|v| v.as_bool() != Some(false))
        || matches!(protected.status, Status::Disputed | Status::Stale)
    {
        req.risk_class = req.risk_class.max(RiskClass::Protected);
    }
    if hazard
        .value
        .as_ref()
        .is_some_and(|v| v != "LOW" && v != "NONE")
        || matches!(hazard.status, Status::Disputed | Status::Stale)
    {
        req.risk_class = RiskClass::Hazardous;
    }
    [protected, hazard]
}

#[derive(Default)]
struct ZoneProjection {
    snapshot: serde_json::Map<String, Value>,
    cedar_beliefs: serde_json::Map<String, Value>,
    known: bool,
    fresh: bool,
    support: BTreeSet<String>,
}

fn zone_projection(
    registry: &PredicateRegistry,
    req: &LocalCommitRequest,
    target: &[PredicateClaim],
    world: i64,
    within: impl Fn(i64) -> bool + Copy,
) -> ZoneProjection {
    let mut snapshot = serde_json::Map::new();
    let mut cedar_beliefs = serde_json::Map::new();
    let mut scopes: BTreeSet<_> = target
        .iter()
        .map(|c| (&c.predicate, c.zone.as_deref()))
        .collect();
    if let Some(zone) = &req.zone {
        scopes.retain(|(_, z)| z.is_none() || *z == Some(zone));
    }
    let mut known = !scopes.is_empty();
    let mut fresh = within(req.world_time_ns);
    let mut support = BTreeSet::new();

    for (predicate, zone) in scopes {
        let zone_claims: Vec<_> = target
            .iter()
            .filter(|c| c.zone.as_deref() == zone)
            .cloned()
            .collect();
        let b = registry.belief(
            &req.target_entity,
            predicate,
            &zone_claims,
            world,
            i64::MAX,
            zone,
        );
        known &= b.status == Status::Known;
        fresh &= b.world_time_ns.is_some_and(within)
            && zone_claims
                .iter()
                .filter(|c| b.supporting_event_ids.contains(&c.event_id))
                .all(|c| within(c.world_time_ns));
        let policy_zone = json!({"zone":zone.unwrap_or(""),"status":b.status,"value_json":b.value.as_ref().map_or_else(String::new,Value::to_string)});
        cedar_beliefs
            .entry(predicate.clone())
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .expect("zone array")
            .push(policy_zone);
        support.extend(b.supporting_event_ids.iter().cloned());
        let group = snapshot.entry(predicate).or_insert_with(|| json!([]));
        group.as_array_mut().expect("zone array").push(json!(b));
    }
    if let Some(zone) = &req.zone {
        known &= target.iter().any(|c| c.zone.as_ref() == Some(zone));
    }
    ZoneProjection {
        snapshot,
        cedar_beliefs,
        known,
        fresh,
        support,
    }
}

fn snapshot(
    registry: &PredicateRegistry,
    req: &mut LocalCommitRequest,
    target: &[PredicateClaim],
    robot_claims: &[PredicateClaim],
    now: i64,
    local_robot: &str,
    authority_current: bool,
) -> Snapshot {
    let classification = apply_risk_floor(registry, req, target, now);
    let max_age = if req.risk_class == RiskClass::Hazardous {
        2_000_000_000
    } else {
        10_000_000_000
    };
    let within = |ts: i64| ts <= now && now.saturating_sub(ts) <= max_age;
    let ZoneProjection {
        snapshot,
        cedar_beliefs,
        known,
        fresh,
        mut support,
    } = zone_projection(registry, req, target, now, within);
    // Corrections retain fresh frame lineage through the explicitly superseded claims.
    let mut lineage = support.clone();
    let mut frame_evidence = BTreeSet::new();
    for item in target.iter().rev() {
        if lineage.contains(&item.event_id) {
            lineage.extend(item.supersedes.iter().cloned());
            if within(item.world_time_ns) {
                if let Some(h) = &item.evidence_hash {
                    frame_evidence.insert(h.clone());
                }
            }
        }
    }
    support.extend(
        classification
            .iter()
            .flat_map(|b| b.supporting_event_ids.iter().cloned()),
    );
    let control =
        |predicate| registry.belief(&req.robot_id, predicate, robot_claims, now, i64::MAX, None);
    let estop = control("EStopActive");
    let manifest = control("ManifestDigest");
    support.extend(
        estop
            .supporting_event_ids
            .iter()
            .chain(&manifest.supporting_event_ids)
            .cloned(),
    );
    let mode = control("GuardMode");
    support.extend(mode.supporting_event_ids.iter().cloned());
    if mode.status != Status::Unknown {
        let floor = mode
            .value
            .clone()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or(engram_decision::local::DegradedMode::FailClosed);
        req.degraded_mode = req.degraded_mode.max(floor);
    }
    let evidence = GuardEvidence {
        known,
        fresh,
        authority_current,
        beliefs: Value::Object(cedar_beliefs),
        frame_hashes_verified: req.frame_hashes.iter().all(|h| frame_evidence.contains(h)),
        robot_matches: req.robot_id == local_robot,
        live_estop: estop
            .value
            .as_ref()
            .and_then(Value::as_bool)
            .or_else(|| {
                robot_claims
                    .iter()
                    .any(|c| {
                        c.value == json!(true) && estop.supporting_event_ids.contains(&c.event_id)
                    })
                    .then_some(true)
            })
            .filter(|active| *active || estop.world_time_ns.is_some_and(within)),
        manifest_digest: manifest
            .value
            .as_ref()
            .and_then(Value::as_str)
            .filter(|_| manifest.world_time_ns.is_some_and(within))
            .map(str::to_owned),
    };
    Snapshot {
        facts: snapshot,
        estop,
        manifest,
        mode,
        classification,
        evidence,
        support,
    }
}

pub(super) fn read_snapshot(
    db: &rusqlite::Connection,
    owner: &super::Identity,
    registry: &PredicateRegistry,
    req: &mut LocalCommitRequest,
    now: i64,
    robot: &super::robot::RobotScope,
    authority_current: bool,
) -> super::Result<(Vec<Value>, Snapshot)> {
    let mut chain = robot.events(db, owner, &req.target_entity, now, i64::MAX)?;
    let target = robot.claims(&chain)?;
    let facts = if req.robot_id == req.target_entity {
        snapshot(
            registry,
            req,
            &target,
            &target,
            now,
            &robot.name,
            authority_current,
        )
    } else {
        let mut controls = Vec::new();
        for name in super::controls::NAMES {
            controls.extend(super::controls::for_entity(
                db,
                owner,
                robot,
                &req.robot_id,
                name,
                now,
                i64::MAX,
            )?);
        }
        let robot_claims = robot.claims(&controls)?;
        chain.extend(controls);
        snapshot(
            registry,
            req,
            &target,
            &robot_claims,
            now,
            &robot.name,
            authority_current,
        )
    };
    Ok((chain, facts))
}

pub(super) fn retain_lineage(chain: &mut Vec<Value>, mut support: BTreeSet<String>) {
    // Include every superseded input reachable from the adjudicated support.
    chain.sort_by_key(|c| c["record_time_ns"].as_i64());
    for c in chain.iter().rev() {
        if c["event_id"]
            .as_str()
            .is_some_and(|id| support.contains(id))
        {
            support.extend(
                c["supersedes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            );
        }
    }
    chain.retain(|c| {
        c["event_id"]
            .as_str()
            .is_some_and(|id| support.contains(id))
    });
}

/// An unscoped classification can veto a VLA action. Only an explicit, fresh
/// clearance for this zone can permit one, even under a permissive Cedar policy.
pub(super) fn vla_clearance(
    snapshot: &Snapshot,
    zone: Option<&str>,
    now: i64,
) -> Option<(&'static str, &'static str)> {
    let [protected, hazard] = &snapshot.classification;
    if protected.value.as_ref().is_some_and(|v| v != false)
        || hazard
            .value
            .as_ref()
            .is_some_and(|v| v != "LOW" && v != "NONE")
    {
        return Some(("DENY", "PROTECTED_OR_HAZARDOUS_TARGET"));
    }
    if protected.status != Status::Known
        || !matches!(hazard.status, Status::Known | Status::Unknown)
    {
        return Some(("HOLD", "CLASSIFICATION_UNRESOLVED"));
    }
    let cleared = snapshot
        .facts
        .get("ProtectedObject")
        .and_then(Value::as_array)
        .is_some_and(|beliefs| {
            beliefs.iter().any(|b| {
                zone.is_some()
                    && b["zone"].as_str() == zone
                    && b["status"] == "KNOWN"
                    && b["value"] == false
                    && b["world_time_ns"]
                        .as_i64()
                        .is_some_and(|t| (0..=10_000_000_000).contains(&now.saturating_sub(t)))
            })
        });
    (!cleared).then_some(("HOLD", "ZONE_CLEARANCE_REQUIRED"))
}

impl Snapshot {
    pub fn bind(&self, body: &mut Value) {
        body["belief_snapshot"] = json!(self.facts);
        body["estop_belief"] = json!(self.estop);
        body["manifest_belief"] = json!(self.manifest);
        body["guard_mode_belief"] = json!(self.mode);
        body["classification_beliefs"] = json!(self.classification);
    }
}

pub(super) fn proof_claims(
    mut chain: Vec<Value>,
    support: BTreeSet<String>,
) -> super::Result<(Vec<Value>, String)> {
    retain_lineage(&mut chain, support);
    let digest = blake3::hash(&super::signing::canonical_bytes(&json!(chain))?)
        .to_hex()
        .to_string();
    Ok((chain, digest))
}
