use engram_core::claim::{
    ClaimScope, ExactTimestamp, Predicate, PrivacyClass, ScopeDimensions, ScopeId,
};
use engram_core::entity::{ClaimId, EntityId, ScopeValue, SiteId};
use engram_hub::claims::ClaimStoreContext;
use engram_projection_engine::{
    PostgresProjectionRepository, ProjectKeyRequest, ProjectionError, ProjectionRepository,
    MAX_BOUND_VALIDATOR_RESULTS,
};
use engram_state::starter::{
    BoundValidatorResult, StarterProfile, StarterProjectionTarget, ValidationTarget,
};
use engram_validators::contract::{ReasonCode, ValidatorKind, ValidatorResult, ValidatorVerdict};
use uuid::Uuid;

#[test]
fn postgres_adapter_implements_the_one_operation_repository_seam() {
    fn assert_repository<T: ProjectionRepository>() {}

    assert_repository::<PostgresProjectionRepository>();
}

#[test]
fn project_key_request_binds_authenticated_scope_and_redacts_debug() {
    let target = target(1, 2, "household");
    let context = context(1, 2, 3, "household");
    let request = ProjectKeyRequest::new(context, target, Vec::new())
        .expect("matching scope should be accepted");

    assert_eq!(request.validator_results().len(), 0);
    assert_eq!(request.context().purpose(), "household");
    assert!(!format!("{request:?}").contains("household"));
    assert!(!format!("{request:?}").contains("owned_by"));
}

#[test]
fn project_key_request_rejects_cross_scope_target() {
    let request = ProjectKeyRequest::new(
        context(1, 2, 3, "household"),
        target(9, 2, "household"),
        Vec::new(),
    );

    assert!(matches!(request, Err(ProjectionError::InvalidRequest)));
}

#[test]
fn project_key_request_rejects_unbounded_validator_batch() {
    let evaluated_at = timestamp();
    let validators = (0..=MAX_BOUND_VALIDATOR_RESULTS)
        .map(|ordinal| {
            let result = ValidatorResult::new(
                ValidatorKind::Schema,
                ValidatorVerdict::Unknown,
                [ReasonCode::ClaimSchemaUnavailable],
            )
            .expect("closed result");
            BoundValidatorResult::new(
                ValidationTarget::claim(claim_id(ordinal)),
                evaluated_at,
                result,
            )
        })
        .collect();

    let request = ProjectKeyRequest::new(
        context(1, 2, 3, "household"),
        target(1, 2, "household"),
        validators,
    );

    assert!(matches!(request, Err(ProjectionError::InputLimitExceeded)));
}

#[test]
fn project_key_request_rejects_stable_key_larger_than_persistence_contract() {
    let tenant_id = ScopeId::from_bytes(*uuid(1).as_bytes()).expect("UUIDv7 tenant");
    let site_id = SiteId::from_bytes(*uuid(2).as_bytes()).expect("UUIDv7 site");
    let subject = EntityId::from_bytes(*uuid(4).as_bytes()).expect("UUIDv7 subject");
    let visibility_groups = (0..8)
        .map(|ordinal| {
            ScopeValue::new(format!("{ordinal:02}{}", "x".repeat(198)))
                .expect("bounded unique visibility group")
        })
        .collect();
    let scope = ClaimScope::new(
        site_id,
        ScopeDimensions::new(tenant_id, None, None, None, None, None),
        ScopeValue::new("household").expect("bounded purpose"),
        None,
        visibility_groups,
        PrivacyClass::SiteInternal,
    )
    .expect("domain-valid exact scope");
    let target = StarterProjectionTarget::new(
        subject,
        Predicate::new("owned_by").expect("bounded predicate"),
        scope,
        StarterProfile::OwnedByV1,
        timestamp(),
    );

    assert!(target.canonical_key_bytes().len() > 1_024);
    assert!(matches!(
        ProjectKeyRequest::new(context(1, 2, 3, "household"), target, Vec::new()),
        Err(ProjectionError::InputLimitExceeded)
    ));
}

fn target(tenant: u8, site: u8, purpose: &str) -> StarterProjectionTarget {
    let tenant_id = ScopeId::from_bytes(*uuid(tenant).as_bytes()).expect("UUIDv7 tenant");
    let site_id = SiteId::from_bytes(*uuid(site).as_bytes()).expect("UUIDv7 site");
    let subject = EntityId::from_bytes(*uuid(4).as_bytes()).expect("UUIDv7 subject");
    let scope = ClaimScope::new(
        site_id,
        ScopeDimensions::new(tenant_id, None, None, None, None, None),
        ScopeValue::new(purpose).expect("bounded purpose"),
        None,
        Vec::new(),
        PrivacyClass::SiteInternal,
    )
    .expect("exact scope");
    StarterProjectionTarget::new(
        subject,
        Predicate::new("owned_by").expect("bounded predicate"),
        scope,
        StarterProfile::OwnedByV1,
        timestamp(),
    )
}

fn context(tenant: u8, site: u8, actor: u8, purpose: &str) -> ClaimStoreContext {
    ClaimStoreContext::new(uuid(tenant), uuid(site), uuid(actor), purpose)
        .expect("valid authenticated scope")
}

fn timestamp() -> ExactTimestamp {
    ExactTimestamp::new(1_700_000_000, 123_456_789).expect("exact timestamp")
}

fn claim_id(ordinal: usize) -> ClaimId {
    let mut value = *uuid(8).as_bytes();
    value[14..].copy_from_slice(
        &u16::try_from(ordinal)
            .expect("bounded ordinal")
            .to_be_bytes(),
    );
    ClaimId::from_bytes(value).expect("UUIDv7 Claim ID")
}

fn uuid(seed: u8) -> Uuid {
    let mut bytes = [0_u8; 16];
    bytes[0] = seed;
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    Uuid::from_bytes(bytes)
}
