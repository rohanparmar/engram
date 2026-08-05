use std::{error::Error, process::ExitCode};

use engram_query::{
    PrivacyClass, QueryCompiler, QueryScope, StructuredMemoryQuery, TemporalQuery, TimestampMicros,
};
use uuid::Uuid;

fn main() -> ExitCode {
    match run() {
        Ok(receipt) => {
            println!("{receipt}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("query-plan demo failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, Box<dyn Error>> {
    let plan = QueryCompiler::new(100)?.compile(StructuredMemoryQuery {
        scope: QueryScope {
            tenant_id: id("01920000-0000-7000-8000-000000000101")?,
            site_id: id("01920000-0000-7000-8000-000000000102")?,
            principal_id: id("01920000-0000-7000-8000-000000000201")?,
            on_behalf_of_id: id("01920000-0000-7000-8000-000000000202")?,
            task_id: id("01920000-0000-7000-8000-000000000301")?,
            purpose: "household".to_owned(),
            consumer: "planner-v0".to_owned(),
            allowed_privacy_classes: vec![PrivacyClass::SiteInternal, PrivacyClass::Personal],
        },
        entity_hints: vec![id("01920000-0000-7000-8000-000000000701")?],
        predicates: vec!["owned_by".to_owned()],
        temporal: TemporalQuery::Current {
            world_at: Some(TimestampMicros::new(1_775_562_400_123_456)),
        },
        include_disputed_claims: true,
        include_unresolved_identity: false,
        max_items: 20,
    })?;
    Ok(serde_json::to_string(&plan)?)
}

fn id(value: &str) -> Result<Uuid, uuid::Error> {
    Uuid::parse_str(value)
}
