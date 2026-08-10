use engram_query::{
    BoundValue, PrivacyClass, QueryCompiler, QueryError, QueryScope, StructuredMemoryQuery,
    TemporalQuery, TimestampMicros,
};
use uuid::Uuid;

const EXPECTED_CURRENT_SQL: &str = "SELECT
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
  AND (b.task_scope_id IS NULL OR b.task_scope_id = $5)
  AND b.subject_entity_id = ANY ($6::uuid[])
  AND b.predicate = ANY ($7::text[])
  AND b.status <> 'DISPUTED'::engram.belief_status
  AND e.status <> 'UNRESOLVED'::engram.entity_status
ORDER BY b.subject_entity_id, b.predicate, b.belief_id
LIMIT $8::bigint";

#[test]
fn structured_current_query_compiles_to_one_stable_parameterized_plan() {
    let compiler = QueryCompiler::new(100).expect("configured limit is valid");
    let mut request = current_query();
    request.entity_hints = vec![id("01920000-0000-7000-8000-000000000702"), entity_id()];
    request.predicates = vec![" located_in ".to_owned(), "owned_by".to_owned()];

    let first = compiler
        .compile(request)
        .expect("structured query compiles");

    let mut reordered = current_query();
    reordered.entity_hints = vec![
        entity_id(),
        id("01920000-0000-7000-8000-000000000702"),
        entity_id(),
    ];
    reordered.predicates = vec![
        "owned_by".to_owned(),
        "located_in".to_owned(),
        "owned_by".to_owned(),
    ];
    let second = compiler
        .compile(reordered)
        .expect("equivalent query compiles");

    assert_eq!(first, second);
    assert_eq!(first.sql(), EXPECTED_CURRENT_SQL);
    assert_eq!(first.sql().matches("  AND b.site_id = $2").count(), 1);
    assert_eq!(
        first.parameter_names(),
        [
            "tenant_id",
            "site_id",
            "purpose",
            "allowed_privacy_classes",
            "task_id",
            "entity_hints",
            "predicates",
            "max_items",
        ]
    );
    assert_eq!(
        first.parameters()[5].value(),
        &BoundValue::UuidArray(vec![
            entity_id(),
            id("01920000-0000-7000-8000-000000000702"),
        ])
    );
    assert_eq!(
        first.parameters()[6].value(),
        &BoundValue::TextArray(vec!["located_in".to_owned(), "owned_by".to_owned()])
    );
    assert_eq!(first.parameters()[7].value(), &BoundValue::Integer(20));
    assert!(first.requires_preauthorized_scope());
}

#[test]
fn user_values_never_enter_the_sql_text() {
    let payload = "owned_by'); DROP TABLE engram.beliefs_current; --";
    let mut request = current_query();
    request.scope.purpose = "household'); SELECT pg_sleep(10); --".to_owned();
    request.predicates = vec![payload.to_owned()];

    let plan = QueryCompiler::new(100)
        .expect("configured limit is valid")
        .compile(request)
        .expect("hostile-looking values remain data");

    assert!(!plan.sql().contains("DROP TABLE"));
    assert!(!plan.sql().contains("pg_sleep"));
    assert_eq!(
        plan.parameters()[2].value(),
        &BoundValue::Text("household'); SELECT pg_sleep(10); --".to_owned())
    );
    assert_eq!(
        plan.parameters()[6].value(),
        &BoundValue::TextArray(vec![payload.to_owned()])
    );
}

#[test]
fn optional_world_time_is_a_typed_bind_and_never_literal_sql() {
    let mut request = current_query();
    request.temporal = TemporalQuery::Current {
        world_at: Some(TimestampMicros::new(1_775_562_400_123_456)),
    };

    let plan = QueryCompiler::new(100)
        .expect("configured limit is valid")
        .compile(request)
        .expect("world-time query compiles");

    assert!(plan.sql().contains("b.valid_time @> $8::timestamptz"));
    assert!(!plan.sql().contains("1775562400123456"));
    assert_eq!(
        plan.parameters()[7].value(),
        &BoundValue::TimestampMicros(1_775_562_400_123_456)
    );
    assert_eq!(plan.parameters()[8].value(), &BoundValue::Integer(20));
}

#[test]
fn required_scope_and_configured_item_limit_fail_closed() {
    let compiler = QueryCompiler::new(100).expect("configured limit is valid");

    let mut missing_purpose = current_query();
    missing_purpose.scope.purpose = "  ".to_owned();
    assert_eq!(
        compiler.compile(missing_purpose),
        Err(QueryError::MissingField("purpose"))
    );

    let mut missing_consumer = current_query();
    missing_consumer.scope.consumer = String::new();
    assert_eq!(
        compiler.compile(missing_consumer),
        Err(QueryError::MissingField("consumer"))
    );

    let mut no_privacy_scope = current_query();
    no_privacy_scope.scope.allowed_privacy_classes.clear();
    assert_eq!(
        compiler.compile(no_privacy_scope),
        Err(QueryError::MissingPrivacyScope)
    );

    let mut nil_principal = current_query();
    nil_principal.scope.principal_id = Uuid::nil();
    assert_eq!(
        compiler.compile(nil_principal),
        Err(QueryError::NilId("principal_id"))
    );

    let mut zero_items = current_query();
    zero_items.max_items = 0;
    assert_eq!(
        compiler.compile(zero_items),
        Err(QueryError::InvalidItemLimit {
            requested: 0,
            configured: 100,
        })
    );

    let mut too_many_items = current_query();
    too_many_items.max_items = 101;
    assert_eq!(
        compiler.compile(too_many_items),
        Err(QueryError::InvalidItemLimit {
            requested: 101,
            configured: 100,
        })
    );

    assert_eq!(
        QueryCompiler::new(0),
        Err(QueryError::InvalidConfiguredLimit(0))
    );
}

#[test]
fn historical_query_is_rejected_until_the_bitemporal_read_model_exists() {
    let compiler = QueryCompiler::new(100).expect("configured limit is valid");
    let mut request = current_query();
    request.temporal = TemporalQuery::Historical {
        world_at: None,
        recorded_as_of: None,
    };
    assert_eq!(
        compiler.compile(request),
        Err(QueryError::MissingRecordedAsOf)
    );

    let mut request = current_query();
    request.temporal = TemporalQuery::Historical {
        world_at: Some(TimestampMicros::new(1_775_562_400_000_000)),
        recorded_as_of: Some(TimestampMicros::new(1_775_566_000_000_000)),
    };
    assert_eq!(
        compiler.compile(request),
        Err(QueryError::HistoricalReadModelUnavailable)
    );
}

fn current_query() -> StructuredMemoryQuery {
    StructuredMemoryQuery {
        scope: QueryScope {
            tenant_id: id("01920000-0000-7000-8000-000000000101"),
            site_id: id("01920000-0000-7000-8000-000000000102"),
            principal_id: id("01920000-0000-7000-8000-000000000201"),
            on_behalf_of_id: id("01920000-0000-7000-8000-000000000202"),
            task_id: id("01920000-0000-7000-8000-000000000301"),
            purpose: " household ".to_owned(),
            consumer: " planner-v0 ".to_owned(),
            allowed_privacy_classes: vec![PrivacyClass::Personal, PrivacyClass::SiteInternal],
        },
        entity_hints: vec![entity_id()],
        predicates: vec!["owned_by".to_owned()],
        temporal: TemporalQuery::Current { world_at: None },
        include_disputed_claims: false,
        include_unresolved_identity: false,
        max_items: 20,
    }
}

fn entity_id() -> Uuid {
    id("01920000-0000-7000-8000-000000000701")
}

fn id(value: &str) -> Uuid {
    Uuid::parse_str(value).expect("fixture UUID is valid")
}
