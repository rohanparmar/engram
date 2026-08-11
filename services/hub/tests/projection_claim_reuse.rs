use engram_core::claim::Claim;
use engram_hub::claims::{
    canonical_claim_from_row, canonical_v1_lineage_from_row, scope_claim_transaction,
    ClaimStoreContext, ClaimStoreError, CANONICAL_CLAIM_SELECT_COLUMNS,
    CANONICAL_V1_LINEAGE_SELECT_COLUMNS,
};
use tokio_postgres::Row;
use uuid::Uuid;

#[test]
fn projection_adapter_can_reuse_exact_claim_and_lineage_decoders() {
    let _: fn(&Row) -> Result<Claim, ClaimStoreError> = canonical_claim_from_row;
    let _ = canonical_v1_lineage_from_row;
    let _ = scope_claim_transaction;

    assert!(CANONICAL_CLAIM_SELECT_COLUMNS.contains("claim_contract_version"));
    assert!(CANONICAL_CLAIM_SELECT_COLUMNS.contains("value_protobuf"));
    assert!(CANONICAL_V1_LINEAGE_SELECT_COLUMNS.contains("canonical_v1_bytes"));
    assert!(CANONICAL_V1_LINEAGE_SELECT_COLUMNS.contains("recorded_at_nanos"));
}

#[test]
fn projection_adapter_can_read_authenticated_scope_without_debug_exposure() {
    let context = ClaimStoreContext::new(uuid(1), uuid(2), uuid(3), "household")
        .expect("valid authenticated scope");

    assert_eq!(context.tenant_id(), uuid(1));
    assert_eq!(context.site_id(), uuid(2));
    assert_eq!(context.actor_id(), uuid(3));
    assert_eq!(context.purpose(), "household");
    assert!(!format!("{context:?}").contains("household"));
}

fn uuid(seed: u8) -> Uuid {
    let mut bytes = [0_u8; 16];
    bytes[0] = seed;
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    Uuid::from_bytes(bytes)
}
