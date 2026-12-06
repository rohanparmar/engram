//! Embedded guard evaluation. The returned lease is usable only on this
//! monotonic clock and only for the digest-bound action.
use cedar_policy::{Authorizer, Context, Decision, Entities, EntityUid, PolicySet, Request};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Ord, PartialOrd)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DegradedMode {
    Normal,
    Caution,
    AbstainProtected,
    FailClosed,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "UPPERCASE")]
pub enum RiskClass {
    Low,
    Protected,
    Hazardous,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LocalCommitRequest {
    pub action: String,
    pub robot_id: String,
    pub target_entity: String,
    pub risk_class: RiskClass,
    pub degraded_mode: DegradedMode,
    pub world_time_ns: i64,
    pub action_bytes_hex: Option<String>,
    #[serde(default)]
    pub frame_hashes: Vec<String>,
    pub estop_active: Option<bool>,
    pub manifest_digest: Option<String>,
    pub lease_ttl_ms: Option<u64>,
    pub zone: Option<String>,
    #[serde(default)]
    pub context: BTreeMap<String, Value>,
}
pub type GuardCommitRequest = LocalCommitRequest;

#[allow(
    clippy::struct_excessive_bools,
    reason = "independent commit checks may fail in any combination"
)]
pub struct GuardEvidence {
    pub known: bool,
    pub fresh: bool,
    pub robot_matches: bool,
    pub authority_current: bool,
    pub beliefs: Value,
    pub frame_hashes_verified: bool,
    pub live_estop: Option<bool>,
    pub manifest_digest: Option<String>,
}

pub struct ActionLease {
    deadline: Instant,
    pub ttl: Duration,
    pub action_digest: String,
}

impl ActionLease {
    #[must_use]
    pub fn valid_at(&self, now: Instant, action_digest: &str) -> bool {
        now < self.deadline && self.action_digest == action_digest
    }
}

pub struct GuardDecision {
    pub verdict: &'static str,
    pub reasons: Vec<&'static str>,
    pub action_digest: String,
    pub lease: Option<ActionLease>,
}

pub struct EmbeddedCedarEvaluator {
    policies: PolicySet,
    pub policy_digest: String,
}
pub const LOCAL_READ_POLICY: &str = r#"permit(principal, action, resource) when { context.risk_class == "LOW" && (action == Action::"inspect" || action == Action::"read") };
permit(principal is Authority, action == Action::"correct_belief", resource);"#;

#[must_use]
pub fn valid_digest(raw: &str) -> bool {
    let hex = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("blake3:"))
        .unwrap_or(raw);
    hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

impl EmbeddedCedarEvaluator {
    /// # Errors
    /// Fails startup when the configured policy is malformed.
    pub fn new(source: &str) -> Result<Self, String> {
        Ok(Self {
            policies: source.parse::<PolicySet>().map_err(|e| e.to_string())?,
            policy_digest: blake3::hash(source.as_bytes()).to_hex().to_string(),
        })
    }
    fn permits(
        &self,
        principal_type: &str,
        principal: &str,
        action: &str,
        resource: &str,
        context: Value,
    ) -> bool {
        let uid = |ty: &str, id: &str| EntityUid::from_json(json!({"type":ty,"id":id})).ok();
        let Some(((p, a), r)) = uid(principal_type, principal)
            .zip(uid("Action", action))
            .zip(uid("Entity", resource))
        else {
            return false;
        };
        let Ok(ctx) = Context::from_json_value(context, None) else {
            return false;
        };
        let Ok(req) = Request::new(p, a, r, ctx, None) else {
            return false;
        };
        let response = Authorizer::new().is_authorized(&req, &self.policies, &Entities::empty());
        response.diagnostics().errors().next().is_none() && response.decision() == Decision::Allow
    }
    #[must_use]
    pub fn permits_correction(&self, actor: &str, entity: &str, predicate: &str) -> bool {
        self.permits(
            "Authority",
            actor,
            "correct_belief",
            entity,
            json!({"risk_class":"LOCAL_CORRECTION","predicate":predicate}),
        )
    }
    #[must_use]
    pub fn evaluate(
        &self,
        r: &LocalCommitRequest,
        e: &GuardEvidence,
        start: Instant,
    ) -> GuardDecision {
        let protected = r.risk_class >= RiskClass::Protected;
        let max_ttl = match r.risk_class {
            RiskClass::Low => 120_000,
            RiskClass::Protected => 10_000,
            RiskClass::Hazardous => 2_000,
        };
        let ttl = r.lease_ttl_ms.unwrap_or(max_ttl);
        let mut deny = Vec::new();
        let mut hold = Vec::new();
        let payload = r.action_bytes_hex.as_deref().map(hex::decode).transpose();
        let action_digest = blake3::hash(
            payload
                .as_ref()
                .ok()
                .and_then(Option::as_deref)
                .unwrap_or_default(),
        )
        .to_hex()
        .to_string();
        let context = cedar_context(r, e, &action_digest);
        if !self.permits("Robot", &r.robot_id, &r.action, &r.target_entity, context) {
            deny.push("POLICY_DENIED");
        }
        if !e.authority_current {
            deny.push("AUTHORITY_EPOCH_CHANGED");
        }
        if !e.robot_matches {
            deny.push("ROBOT_SCOPE_MISMATCH");
        }
        if r.estop_active == Some(true) || e.live_estop == Some(true) {
            deny.push("ESTOP_ACTIVE");
        }
        if protected && (r.estop_active.is_none() || e.live_estop.is_none()) {
            hold.push("ESTOP_UNAVAILABLE");
        }
        if r.degraded_mode == DegradedMode::FailClosed
            || (protected && r.degraded_mode != DegradedMode::Normal)
        {
            deny.push("DEGRADED_MODE");
        }
        if !e.known {
            hold.push("BELIEF_UNRESOLVED");
        }
        if protected && !e.fresh {
            hold.push("FRESHNESS_REQUIRED");
        }
        let manifest = r
            .manifest_digest
            .as_deref()
            .or_else(|| r.context.get("manifest_digest").and_then(Value::as_str));
        if protected
            && !manifest.is_some_and(|m| valid_digest(m) && e.manifest_digest.as_deref() == Some(m))
        {
            hold.push("MANIFEST_UNVERIFIED");
        }
        if r.frame_hashes.iter().any(|h| !valid_digest(h))
            || (protected && (r.frame_hashes.is_empty() || !e.frame_hashes_verified))
        {
            hold.push("FRAME_EVIDENCE_REQUIRED");
        }
        if payload.is_err()
            || (protected && !matches!(&payload,Ok(Some(bytes)) if !bytes.is_empty()))
        {
            hold.push("ACTION_PAYLOAD_REQUIRED");
        }
        let ttl = Duration::from_millis(ttl.min(max_ttl));
        let deadline = start.checked_add(ttl);
        if ttl.is_zero() || deadline.is_none_or(|d| Instant::now() >= d) {
            deny.push("LEASE_EXPIRED");
        }
        let verdict = if !deny.is_empty() {
            "DENY"
        } else if !hold.is_empty() {
            "HOLD"
        } else {
            "ALLOW"
        };
        deny.extend(hold);
        GuardDecision {
            verdict,
            reasons: deny,
            action_digest: action_digest.clone(),
            lease: deadline
                .filter(|_| verdict == "ALLOW")
                .map(|deadline| ActionLease {
                    deadline,
                    ttl,
                    action_digest,
                }),
        }
    }
}

fn cedar_context(r: &LocalCommitRequest, e: &GuardEvidence, action_digest: &str) -> Value {
    let mut context: serde_json::Map<String, Value> = r.context.clone().into_iter().collect();
    context.insert("beliefs".into(), e.beliefs.clone());
    context.insert("action_digest".into(), json!(action_digest));
    context.insert("frame_hashes".into(), json!(r.frame_hashes));
    context.insert("estop_active".into(), json!(e.live_estop.unwrap_or(true)));
    if let Some(m) = &e.manifest_digest {
        context.insert("manifest_digest".into(), json!(m));
    } else {
        context.remove("manifest_digest");
    }
    context.insert("risk_class".into(), json!(r.risk_class));
    context.insert("degraded_mode".into(), json!(r.degraded_mode));
    context.insert("belief_known".into(), json!(e.known));
    if let Some(zone) = &r.zone {
        context.insert("zone".into(), json!(zone));
    } else {
        context.remove("zone");
    }
    Value::Object(context)
}
