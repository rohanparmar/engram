//! Deterministic planning for purpose-scoped structured memory retrieval.

pub mod time;

use std::{
    collections::BTreeSet,
    error::Error,
    fmt::{self, Write},
};

use serde::Serialize;
use uuid::Uuid;

/// The database privacy classes accepted by the current memory read model.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PrivacyClass {
    Public,
    SiteInternal,
    Personal,
    SensitivePersonal,
    RestrictedOperational,
    SafetyCritical,
}

impl PrivacyClass {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Public => "PUBLIC",
            Self::SiteInternal => "SITE_INTERNAL",
            Self::Personal => "PERSONAL",
            Self::SensitivePersonal => "SENSITIVE_PERSONAL",
            Self::RestrictedOperational => "RESTRICTED_OPERATIONAL",
            Self::SafetyCritical => "SAFETY_CRITICAL",
        }
    }
}

/// PostgreSQL-compatible UTC timestamp precision used by the relational read model.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct TimestampMicros(i64);

impl TimestampMicros {
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> i64 {
        self.0
    }
}

/// Temporal view requested by a structured memory query.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemporalQuery {
    Current {
        world_at: Option<TimestampMicros>,
    },
    Historical {
        world_at: Option<TimestampMicros>,
        recorded_as_of: Option<TimestampMicros>,
    },
}

/// Required request context. Compilation validates it but does not authorize it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct QueryScope {
    pub tenant_id: Uuid,
    pub site_id: Uuid,
    pub principal_id: Uuid,
    pub on_behalf_of_id: Uuid,
    pub task_id: Uuid,
    pub purpose: String,
    pub consumer: String,
    pub allowed_privacy_classes: Vec<PrivacyClass>,
}

/// Structured filters accepted by the prototype planner.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StructuredMemoryQuery {
    pub scope: QueryScope,
    pub entity_hints: Vec<Uuid>,
    pub predicates: Vec<String>,
    pub temporal: TemporalQuery,
    pub include_disputed_claims: bool,
    pub include_unresolved_identity: bool,
    pub max_items: u32,
}

/// One typed value for a `PostgreSQL` prepared-statement placeholder.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BoundValue {
    Uuid(Uuid),
    Text(String),
    UuidArray(Vec<Uuid>),
    TextArray(Vec<String>),
    TimestampMicros(i64),
    Integer(i64),
}

/// A named bind in exact one-based placeholder order.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BoundParameter {
    position: usize,
    name: &'static str,
    value: BoundValue,
}

impl BoundParameter {
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.name
    }

    #[must_use]
    pub const fn value(&self) -> &BoundValue {
        &self.value
    }
}

/// Compilation never substitutes for the authorization pass required by M6-001.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum AuthorizationRequirement {
    PreauthorizedScope,
}

/// A deterministic prepared statement plus the validated request context it must audit.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct QueryPlan {
    authorization_requirement: AuthorizationRequirement,
    scope: QueryScope,
    sql: String,
    parameters: Vec<BoundParameter>,
}

impl QueryPlan {
    #[must_use]
    pub fn sql(&self) -> &str {
        &self.sql
    }

    #[must_use]
    pub fn scope(&self) -> &QueryScope {
        &self.scope
    }

    #[must_use]
    pub fn parameters(&self) -> &[BoundParameter] {
        &self.parameters
    }

    #[must_use]
    pub fn parameter_names(&self) -> Vec<&'static str> {
        self.parameters.iter().map(BoundParameter::name).collect()
    }

    #[must_use]
    pub const fn requires_preauthorized_scope(&self) -> bool {
        matches!(
            self.authorization_requirement,
            AuthorizationRequirement::PreauthorizedScope
        )
    }
}

/// Validation and read-model errors returned at the compiler seam.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QueryError {
    InvalidConfiguredLimit(u32),
    InvalidItemLimit { requested: u32, configured: u32 },
    MissingField(&'static str),
    NilId(&'static str),
    MissingPrivacyScope,
    MissingRecordedAsOf,
    HistoricalReadModelUnavailable,
}

impl fmt::Display for QueryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguredLimit(limit) => {
                write!(
                    formatter,
                    "configured item limit must be positive, got {limit}"
                )
            }
            Self::InvalidItemLimit {
                requested,
                configured,
            } => write!(
                formatter,
                "requested item limit {requested} is outside 1..={configured}"
            ),
            Self::MissingField(field) => write!(formatter, "{field} is required"),
            Self::NilId(field) => write!(formatter, "{field} must not be nil"),
            Self::MissingPrivacyScope => {
                formatter.write_str("at least one allowed privacy class is required")
            }
            Self::MissingRecordedAsOf => {
                formatter.write_str("historical queries require recorded_as_of")
            }
            Self::HistoricalReadModelUnavailable => formatter.write_str(
                "historical planning requires the indexed bitemporal read model from M2-004",
            ),
        }
    }
}

impl Error for QueryError {}

/// Compiles structured queries against the current `PostgreSQL` belief read model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueryCompiler {
    configured_max_items: u32,
}

impl QueryCompiler {
    /// Creates a compiler with a trusted, configured result bound.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError::InvalidConfiguredLimit`] for a zero limit.
    pub const fn new(configured_max_items: u32) -> Result<Self, QueryError> {
        if configured_max_items == 0 {
            return Err(QueryError::InvalidConfiguredLimit(configured_max_items));
        }
        Ok(Self {
            configured_max_items,
        })
    }

    /// Validates, normalizes, and compiles one query without executing it.
    ///
    /// # Errors
    ///
    /// Returns [`QueryError`] when required scope, filters, temporal mode, or
    /// item bounds cannot produce a safe plan.
    pub fn compile(&self, request: StructuredMemoryQuery) -> Result<QueryPlan, QueryError> {
        let request = normalize_request(request, self.configured_max_items)?;
        let world_at = current_world_time(request.temporal)?;

        let mut parameters = Vec::new();
        push_parameter(
            &mut parameters,
            "tenant_id",
            BoundValue::Uuid(request.scope.tenant_id),
        );
        push_parameter(
            &mut parameters,
            "site_id",
            BoundValue::Uuid(request.scope.site_id),
        );
        push_parameter(
            &mut parameters,
            "purpose",
            BoundValue::Text(request.scope.purpose.clone()),
        );
        push_parameter(
            &mut parameters,
            "allowed_privacy_classes",
            BoundValue::TextArray(
                request
                    .scope
                    .allowed_privacy_classes
                    .iter()
                    .map(|class| class.as_str().to_owned())
                    .collect(),
            ),
        );
        push_parameter(
            &mut parameters,
            "task_id",
            BoundValue::Uuid(request.scope.task_id),
        );

        let mut sql = CURRENT_BELIEF_SELECT.to_owned();
        if !request.entity_hints.is_empty() {
            let placeholder = push_parameter(
                &mut parameters,
                "entity_hints",
                BoundValue::UuidArray(request.entity_hints),
            );
            write!(
                sql,
                "\n  AND b.subject_entity_id = ANY (${placeholder}::uuid[])"
            )
            .expect("writing to String cannot fail");
        }
        if !request.predicates.is_empty() {
            let placeholder = push_parameter(
                &mut parameters,
                "predicates",
                BoundValue::TextArray(request.predicates),
            );
            write!(sql, "\n  AND b.predicate = ANY (${placeholder}::text[])")
                .expect("writing to String cannot fail");
        }
        if let Some(world_at) = world_at {
            let placeholder = push_parameter(
                &mut parameters,
                "world_at",
                BoundValue::TimestampMicros(world_at.value()),
            );
            write!(sql, "\n  AND b.valid_time @> ${placeholder}::timestamptz")
                .expect("writing to String cannot fail");
        }
        if !request.include_disputed_claims {
            sql.push_str("\n  AND b.status <> 'DISPUTED'::engram.belief_status");
        }
        if !request.include_unresolved_identity {
            sql.push_str("\n  AND e.status <> 'UNRESOLVED'::engram.entity_status");
        }
        sql.push_str("\nORDER BY b.subject_entity_id, b.predicate, b.belief_id");
        let limit_placeholder = push_parameter(
            &mut parameters,
            "max_items",
            BoundValue::Integer(i64::from(request.max_items)),
        );
        write!(sql, "\nLIMIT ${limit_placeholder}::bigint").expect("writing to String cannot fail");

        Ok(QueryPlan {
            authorization_requirement: AuthorizationRequirement::PreauthorizedScope,
            scope: request.scope,
            sql,
            parameters,
        })
    }
}

const CURRENT_BELIEF_SELECT: &str = "SELECT
    b.belief_id,
    b.subject_entity_id,
    b.predicate,
    b.selected_value,
    b.alternative_values,
    b.probability,
    b.status::text AS status,
    lower(b.valid_time) AS valid_from,
    upper(b.valid_time) AS valid_to,
    b.computed_at,
    b.projection_version,
    b.adjudicator_version,
    b.independent_evidence_count,
    b.privacy_class::text AS privacy_class,
    b.actionability_summary
FROM engram.beliefs_current AS b
JOIN engram.entities AS e
  ON e.tenant_id = b.tenant_id
 AND e.site_id = b.site_id
 AND e.entity_id = b.subject_entity_id
WHERE b.tenant_id = $1
  AND b.site_id = $2
  AND ($3 = ANY (b.purpose_scope) OR '*' = ANY (b.purpose_scope))
  AND ($3 = ANY (e.purpose_scope) OR '*' = ANY (e.purpose_scope))
  AND b.privacy_class::text = ANY ($4::text[])
  AND (b.task_scope_id IS NULL OR b.task_scope_id = $5)";

fn normalize_request(
    mut request: StructuredMemoryQuery,
    configured_max_items: u32,
) -> Result<StructuredMemoryQuery, QueryError> {
    validate_id(request.scope.tenant_id, "tenant_id")?;
    validate_id(request.scope.site_id, "site_id")?;
    validate_id(request.scope.principal_id, "principal_id")?;
    validate_id(request.scope.on_behalf_of_id, "on_behalf_of_id")?;
    validate_id(request.scope.task_id, "task_id")?;

    request.scope.purpose = required_text(&request.scope.purpose, "purpose")?;
    request.scope.consumer = required_text(&request.scope.consumer, "consumer")?;
    if request.scope.allowed_privacy_classes.is_empty() {
        return Err(QueryError::MissingPrivacyScope);
    }
    request.scope.allowed_privacy_classes = request
        .scope
        .allowed_privacy_classes
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    if request.max_items == 0 || request.max_items > configured_max_items {
        return Err(QueryError::InvalidItemLimit {
            requested: request.max_items,
            configured: configured_max_items,
        });
    }

    request.entity_hints = request
        .entity_hints
        .into_iter()
        .map(|id| {
            validate_id(id, "entity_hint")?;
            Ok(id)
        })
        .collect::<Result<BTreeSet<_>, QueryError>>()?
        .into_iter()
        .collect();
    request.predicates = request
        .predicates
        .iter()
        .map(|value| required_text(value, "predicate"))
        .collect::<Result<BTreeSet<_>, QueryError>>()?
        .into_iter()
        .collect();
    Ok(request)
}

fn current_world_time(temporal: TemporalQuery) -> Result<Option<TimestampMicros>, QueryError> {
    match temporal {
        TemporalQuery::Current { world_at } => Ok(world_at),
        TemporalQuery::Historical {
            recorded_as_of: None,
            ..
        } => Err(QueryError::MissingRecordedAsOf),
        TemporalQuery::Historical {
            recorded_as_of: Some(_),
            ..
        } => Err(QueryError::HistoricalReadModelUnavailable),
    }
}

fn required_text(value: &str, field: &'static str) -> Result<String, QueryError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(QueryError::MissingField(field));
    }
    Ok(value.to_owned())
}

fn validate_id(value: Uuid, field: &'static str) -> Result<(), QueryError> {
    if value.is_nil() {
        return Err(QueryError::NilId(field));
    }
    Ok(())
}

fn push_parameter(
    parameters: &mut Vec<BoundParameter>,
    name: &'static str,
    value: BoundValue,
) -> usize {
    let position = parameters.len() + 1;
    parameters.push(BoundParameter {
        position,
        name,
        value,
    });
    position
}
