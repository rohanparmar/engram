//! Conditions on the one journal decision for a VLA control interval.
use super::{guard, json, now_ns, py, Identity, LocalCommitRequest, PyResult, Value};
use pyo3::{prelude::*, types::PyAny};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub(super) enum DecisionStage<'a, 'py> {
    Direct,
    Preview,
    Handoff {
        preview: Value,
        feedback: Value,
        confirm: &'a Bound<'py, PyAny>,
        deadline: Instant,
        rejection: Option<&'a str>,
    },
}

pub(super) struct Limits<'a> {
    pub id: String,
    pub deadline: Option<Instant>,
    pub utc_expiry: Option<i64>,
    restriction: Option<(&'static str, &'a str)>,
    preview: bool,
}

impl<'a> DecisionStage<'a, '_> {
    pub fn check(
        &self,
        req: &LocalCommitRequest,
        snapshot: &guard::Snapshot,
        claims: &str,
        policy: (i64, &str),
        now: i64,
        start: Instant,
    ) -> PyResult<Limits<'a>> {
        let mut limits = Limits {
            id: Uuid::now_v7().to_string(),
            deadline: None,
            utc_expiry: None,
            restriction: None,
            preview: matches!(self, Self::Preview),
        };
        if matches!(self, Self::Direct) {
            return Ok(limits);
        }
        let origin = req
            .context
            .get("proposal_utc_ns")
            .and_then(Value::as_i64)
            .ok_or_else(|| py("missing proposal clock"))?;
        let expiry = req
            .context
            .get("deadline_utc_ns")
            .and_then(Value::as_i64)
            .ok_or_else(|| py("missing proposal deadline"))?;
        limits.utc_expiry = Some(expiry);
        let remaining = expiry.saturating_sub(now).clamp(0, 10_000_000_000);
        limits.deadline = Some(start + Duration::from_nanos(remaining.unsigned_abs()));
        limits.restriction = guard::vla_clearance(snapshot, req.zone.as_deref(), now);
        if now < origin {
            limits.restriction = Some(("DENY", "CLOCK_ROLLBACK"));
        }
        if let Self::Handoff {
            preview,
            feedback,
            deadline,
            rejection,
            ..
        } = self
        {
            preview["decision_id"]
                .as_str()
                .ok_or_else(|| py("missing proposal ID"))?
                .clone_into(&mut limits.id);
            limits.deadline = Some(*deadline);
            if preview["authority_epoch"] != policy.0
                || preview["policy_digest"] != policy.1
                || preview["claims_digest"] != claims
                || preview["belief_snapshot"] != json!(snapshot.facts)
                || preview["classification_beliefs"] != json!(snapshot.classification)
                || now < preview["evaluated_at_ns"].as_i64().unwrap_or(i64::MAX)
            {
                limits.restriction = Some(("DENY", "PROPOSAL_STATE_CHANGED"));
            }
            let context = &preview["request"]["context"];
            if ["plan_digest", "geometry_digest", "state_version"]
                .iter()
                .any(|key| feedback[*key].is_null() || feedback[*key] != context[*key])
                || !["motion_digest", "projection_digest"].iter().all(|key| {
                    feedback[*key]
                        .as_str()
                        .is_some_and(engram_decision::local::valid_digest)
                })
                || !feedback["kinematics"]
                    .as_array()
                    .is_some_and(|fs| !fs.is_empty() && fs.iter().all(|f| f["passed"] == true))
            {
                limits.restriction = Some(("DENY", "LIVE_FEEDBACK_UNVERIFIED"));
            }
            if let Some(reason) = rejection {
                limits.restriction = Some(("DENY", reason));
            }
        }
        Ok(limits)
    }
}

impl DecisionStage<'_, '_> {
    pub fn bind(&self, body: &mut Value) {
        if !matches!(self, Self::Direct) {
            body["proposal_id"] = body["decision_id"].clone();
        }
        if let Self::Handoff {
            preview, feedback, ..
        } = self
        {
            body["preview_digest"] = preview["blake3_hash"].clone();
            body["handoff_feedback"] = feedback.clone();
        }
    }

    pub fn final_restriction(
        &self,
        owner: &Identity,
        receipt: &Value,
        expired: impl FnOnce() -> bool,
    ) -> PyResult<Option<&'static str>> {
        if let Self::Handoff { confirm, .. } = self {
            if receipt["allow"] == true {
                if !owner.verify(receipt.clone()).map_err(py)?
                    || !confirm.call1((receipt.to_string(),))?.extract::<bool>()?
                {
                    return Ok(Some("HANDOFF_CONFIRMATION_FAILED"));
                }
                return Ok(expired().then_some("LEASE_EXPIRED"));
            }
        }
        Ok(None)
    }
}

impl<'a> Limits<'a> {
    pub fn lease_expiry(
        &self,
        decision: &engram_decision::local::GuardDecision,
        now: i64,
    ) -> Option<i64> {
        decision
            .lease
            .as_ref()
            .and_then(|l| i64::try_from(l.ttl.as_nanos()).ok())
            .and_then(|d| now.checked_add(d))
            .map(|ns| ns.min(self.utc_expiry.unwrap_or(i64::MAX)))
    }

    pub fn expired(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
            || self
                .utc_expiry
                .is_some_and(|d| now_ns().map_or(true, |utc| utc >= d))
    }

    pub fn verdict(
        &self,
        mut verdict: &'static str,
        reasons: &mut Vec<&'a str>,
        expired: bool,
    ) -> &'static str {
        if let Some((floor, reason)) = self.restriction {
            if verdict != "DENY" {
                verdict = floor;
            }
            reasons.push(reason);
        }
        if expired {
            reasons.push("LEASE_EXPIRED");
            return "DENY";
        }
        if self.preview && verdict == "ALLOW" {
            "READY"
        } else {
            verdict
        }
    }
}

pub(super) fn refused_receipt(
    owner: &Identity,
    mut receipt: Value,
    reason: &str,
) -> PyResult<Value> {
    let body = receipt.as_object_mut().expect("signed receipt object");
    body.remove("blake3_hash");
    body.remove("ed25519_signature");
    receipt["allow"] = json!(false);
    receipt["verdict"] = json!("DENY");
    receipt["lease_expires_ns"] = Value::Null;
    receipt["reasons"] = json!([reason]);
    owner.sign_decision(receipt).map_err(py)
}
