use engram_state::{
    project_ownership, ClaimId, EntityId, OwnershipBeliefStatus, OwnershipClaim,
    OwnershipProjectionRequest, OwnershipTransfer, OwnershipValidationReason, RecordedTime,
    ValidTime, ValidatorVerdict, WorldTime, OWNERSHIP_ADJUDICATOR_VERSION,
    OWNERSHIP_PROJECTION_VERSION,
};

#[test]
fn ownership_transfer_is_world_ordered_and_arrival_order_independent() {
    let object = entity_id(1);
    let alice = entity_id(2);
    let bob = entity_id(3);
    let alice_claim_id = claim_id(10);
    let bob_claim_id = claim_id(11);

    // Alice's older world fact arrives after the Bob transfer. Recorded time
    // must not become an implicit last-write-wins truth order.
    let alice_claim = OwnershipClaim::new(
        alice_claim_id,
        object,
        alice,
        ValidTime::starting_at(world(100)),
        recorded(400),
    );
    let bob_claim = OwnershipClaim::new(
        bob_claim_id,
        object,
        bob,
        ValidTime::starting_at(world(200)),
        recorded(300),
    );
    assert!(alice_claim.recorded_at() > bob_claim.recorded_at());

    let transfer = OwnershipTransfer::new(bob_claim_id, alice_claim_id);
    let forward = project_ownership(OwnershipProjectionRequest::new(
        object,
        world(250),
        vec![alice_claim.clone(), bob_claim.clone()],
        vec![transfer],
    ))
    .expect("valid transfer projects");
    let reverse = project_ownership(OwnershipProjectionRequest::new(
        object,
        world(250),
        vec![bob_claim.clone(), alice_claim.clone()],
        vec![transfer],
    ))
    .expect("arrival order cannot change projection");
    let duplicate_replay = project_ownership(OwnershipProjectionRequest::new(
        object,
        world(250),
        vec![bob_claim.clone(), alice_claim.clone(), bob_claim],
        vec![transfer, transfer],
    ))
    .expect("identical replay inputs are idempotent");

    assert_eq!(forward, reverse);
    assert_eq!(forward, duplicate_replay);
    assert_eq!(
        serde_json::to_vec(&forward).expect("projection serializes"),
        serde_json::to_vec(&reverse).expect("projection serializes")
    );
    assert_eq!(
        forward.current.projection_version,
        OWNERSHIP_PROJECTION_VERSION
    );
    assert_eq!(
        forward.current.adjudicator_version,
        OWNERSHIP_ADJUDICATOR_VERSION
    );
    assert_eq!(forward.current.status, OwnershipBeliefStatus::Provisional);
    assert_eq!(forward.current.selected_owner_entity_id, Some(bob));
    assert_eq!(
        forward.current.valid_time,
        ValidTime::starting_at(world(200))
    );
    assert_eq!(forward.current.supporting_claim_ids, vec![bob_claim_id]);
    assert!(forward.current.contradicting_claim_ids.is_empty());

    assert_eq!(forward.history.len(), 2);
    assert_eq!(forward.history[0].selected_owner_entity_id, Some(alice));
    assert_eq!(
        forward.history[0].valid_time,
        ValidTime::new(world(100), Some(world(200)))
    );
    assert_eq!(
        forward.history[0].supporting_claim_ids,
        vec![alice_claim_id]
    );
    assert_eq!(forward.history[1], forward.current);

    let alice_validation = forward
        .validations
        .iter()
        .find(|validation| validation.claim_id == alice_claim_id)
        .expect("Alice validation retained");
    assert_eq!(alice_validation.verdict, ValidatorVerdict::Support);
    assert!(alice_validation
        .reason_codes
        .contains(&OwnershipValidationReason::SupersededAtLaterWorldTime));
    let bob_validation = forward
        .validations
        .iter()
        .find(|validation| validation.claim_id == bob_claim_id)
        .expect("Bob validation retained");
    assert_eq!(bob_validation.verdict, ValidatorVerdict::Support);
    assert!(bob_validation
        .reason_codes
        .contains(&OwnershipValidationReason::ValidOwnershipTransfer));
}

#[test]
fn overlapping_owners_without_transfer_lineage_are_disputed() {
    let object = entity_id(1);
    let alice = entity_id(2);
    let bob = entity_id(3);
    let bob_claim_id = claim_id(11);
    // A different owner at the same world-valid time without transfer lineage
    // is an unresolved conflict, not whichever claim happened to arrive last.
    let conflicting_claim_id = claim_id(12);
    let conflict = project_ownership(OwnershipProjectionRequest::new(
        object,
        world(250),
        vec![
            OwnershipClaim::new(
                bob_claim_id,
                object,
                bob,
                ValidTime::starting_at(world(200)),
                recorded(300),
            ),
            OwnershipClaim::new(
                conflicting_claim_id,
                object,
                alice,
                ValidTime::starting_at(world(200)),
                recorded(500),
            ),
        ],
        vec![],
    ))
    .expect("semantic conflicts remain projectable");
    assert_eq!(conflict.current.status, OwnershipBeliefStatus::Disputed);
    assert_eq!(conflict.current.selected_owner_entity_id, None);
    assert_eq!(
        conflict.current.alternative_owner_entity_ids,
        vec![alice, bob]
    );
    assert!(conflict.current.supporting_claim_ids.is_empty());
    assert_eq!(
        conflict.current.contradicting_claim_ids,
        vec![bob_claim_id, conflicting_claim_id]
    );
    assert!(conflict.validations.iter().all(|validation| {
        validation.verdict == ValidatorVerdict::Unknown
            && validation
                .reason_codes
                .contains(&OwnershipValidationReason::ConflictingActiveOwnership)
    }));
}

const fn world(nanos: i64) -> WorldTime {
    WorldTime::from_unix_nanos(nanos)
}

const fn recorded(nanos: i64) -> RecordedTime {
    RecordedTime::from_unix_nanos(nanos)
}

const fn entity_id(suffix: u8) -> EntityId {
    EntityId::from_bytes(uuid_v7(suffix))
}

const fn claim_id(suffix: u8) -> ClaimId {
    ClaimId::from_bytes(uuid_v7(suffix))
}

const fn uuid_v7(suffix: u8) -> [u8; 16] {
    [0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, suffix]
}
