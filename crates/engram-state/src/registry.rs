//! Deterministic local adjudication for schema-registered predicates.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PredicateClaim {
    pub event_id: String,
    pub entity_id: String,
    pub predicate: String,
    pub value: Value,
    pub confidence: f64,
    pub world_time_ns: i64,
    pub record_time_ns: i64,
    pub supersedes: Vec<String>,
    pub zone: Option<String>,
    pub evidence_hash: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    Known,
    Disputed,
    Unknown,
    Stale,
}

#[derive(Debug, Serialize)]
pub struct RegisteredBelief {
    pub entity_id: String,
    pub predicate: String,
    pub status: Status,
    pub value: Option<Value>,
    pub confidence: f64,
    pub world_time_ns: Option<i64>,
    pub record_time_ns: Option<i64>,
    pub supporting_event_ids: Vec<String>,
    pub zone: Option<String>,
    pub evidence_hashes: Vec<String>,
}

/// An adjudicator receives visible, unsuperseded support in canonical order.
pub type Adjudicator = fn(&[&PredicateClaim]) -> (Status, Option<Value>, f64);

fn consensus(claims: &[&PredicateClaim]) -> (Status, Option<Value>, f64) {
    let Some(first) = claims.first() else {
        return (Status::Unknown, None, 0.0);
    };
    if claims.iter().any(|c| c.value != first.value) {
        return (Status::Disputed, None, 0.0);
    }
    (
        Status::Known,
        Some(first.value.clone()),
        claims.iter().map(|c| c.confidence).fold(1.0, f64::min),
    )
}

pub struct PredicateSpec {
    schema: jsonschema::Validator,
    adjudicate: Adjudicator,
    max_age_ns: Option<i64>,
}

impl PredicateSpec {
    /// # Errors
    /// Returns the schema compiler's diagnostic for invalid local schemas.
    pub fn new(schema: &Value) -> Result<Self, String> {
        let max_age_ns = schema
            .get("x-engram-max-age-ns")
            .map(|v| {
                v.as_i64()
                    .filter(|v| *v > 0)
                    .ok_or("invalid predicate freshness interval")
            })
            .transpose()?;
        Ok(Self {
            schema: jsonschema::validator_for(schema).map_err(|e| e.to_string())?,
            adjudicate: consensus,
            max_age_ns,
        })
    }
    #[must_use]
    pub fn with_adjudicator(mut self, adjudicate: Adjudicator) -> Self {
        self.adjudicate = adjudicate;
        self
    }
}

#[derive(Default)]
pub struct PredicateRegistry(BTreeMap<String, PredicateSpec>);

impl PredicateRegistry {
    /// # Errors
    /// Duplicate and empty predicate names cannot replace an installed adjudicator.
    pub fn register(&mut self, name: &str, spec: PredicateSpec) -> Result<(), String> {
        if name.is_empty() || name.trim() != name || name.len() > 128 || self.0.contains_key(name) {
            return Err("invalid or duplicate predicate".into());
        }
        self.0.insert(name.to_owned(), spec);
        Ok(())
    }
    /// # Errors
    /// Rejects an unregistered predicate or a value outside its registered schema.
    pub fn validate(&self, name: &str, value: &Value) -> Result<(), String> {
        self.0
            .get(name)
            .ok_or("unknown predicate")?
            .schema
            .validate(value)
            .map_err(|e| e.to_string())
    }
    #[must_use]
    pub fn belief(
        &self,
        entity: &str,
        predicate: &str,
        claims: &[PredicateClaim],
        world: i64,
        record: i64,
        zone: Option<&str>,
    ) -> RegisteredBelief {
        let visible: Vec<_> = claims
            .iter()
            .filter(|c| {
                c.entity_id == entity
                    && c.predicate == predicate
                    && c.world_time_ns <= world
                    && c.record_time_ns <= record
            })
            .collect();
        let superseded: BTreeSet<_> = visible.iter().flat_map(|c| &c.supersedes).collect();
        let mut active: Vec<_> = visible
            .into_iter()
            .filter(|c| {
                !superseded.contains(&c.event_id)
                    && zone.is_none_or(|z| c.zone.as_deref() == Some(z))
            })
            .collect();
        active.sort_by_key(|c| (c.world_time_ns, c.record_time_ns, &c.event_id));
        let spec = self.0.get(predicate);
        let (mut status, mut value, confidence) =
            spec.map_or((Status::Unknown, None, 0.0), |s| (s.adjudicate)(&active));
        if status == Status::Known
            && spec.and_then(|s| s.max_age_ns).is_some_and(|age| {
                active
                    .iter()
                    .all(|c| world.saturating_sub(c.world_time_ns) > age)
            })
        {
            status = Status::Stale;
            value = None;
        }
        let zones: BTreeSet<_> = active.iter().map(|c| c.zone.clone()).collect();
        RegisteredBelief {
            entity_id: entity.into(),
            predicate: predicate.into(),
            status,
            value,
            confidence,
            world_time_ns: active.last().map(|c| c.world_time_ns),
            record_time_ns: active.iter().map(|c| c.record_time_ns).max(),
            zone: if zones.len() == 1 {
                zones.into_iter().next().flatten()
            } else {
                None
            },
            evidence_hashes: active
                .iter()
                .filter_map(|c| c.evidence_hash.clone())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            supporting_event_ids: active.into_iter().map(|c| c.event_id.clone()).collect(),
        }
    }
}
