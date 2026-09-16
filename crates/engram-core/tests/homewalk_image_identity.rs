//! Explicit HUMAN identity decisions do not assert a spatial relationship.

use engram_core::homewalk_image_identity::{decode_human_image_identity, VERSION};
use engram_core::proto::{EntityType, HomewalkHumanImageIdentity};
use prost::Message;

#[path = "../../../tests/fixtures/homewalk_image_teaching.rs"]
mod fixture;

#[test]
fn a_place_identity_can_be_reviewed_without_a_usual_location_assertion() {
    let teaching = fixture::assertion();
    let expected = HomewalkHumanImageIdentity {
        contract_version: VERSION.into(),
        scope: teaching.scope,
        source_import_id: teaching.source_import_id,
        source_import_request_sha256: teaching.source_import_request_sha256,
        image: teaching.image,
        entity_type: EntityType::Place as i32,
        identity: teaching.object,
    };
    assert_eq!(
        decode_human_image_identity(&expected.encode_to_vec()).unwrap(),
        expected
    );
}

#[test]
fn identity_review_cannot_reinterpret_a_teaching_or_name_a_person() {
    let teaching = fixture::assertion();
    assert!(decode_human_image_identity(&teaching.encode_to_vec()).is_err());
    let mut identity = HomewalkHumanImageIdentity {
        contract_version: VERSION.into(),
        scope: teaching.scope,
        source_import_id: teaching.source_import_id,
        source_import_request_sha256: teaching.source_import_request_sha256,
        image: teaching.image,
        entity_type: EntityType::ObjectInstance as i32,
        identity: teaching.object,
    };
    assert!(decode_human_image_identity(&identity.encode_to_vec()).is_ok());
    for kind in [
        EntityType::Unspecified,
        EntityType::Person,
        EntityType::Robot,
        EntityType::Container,
    ] {
        identity.entity_type = kind as i32;
        assert!(decode_human_image_identity(&identity.encode_to_vec()).is_err());
    }
    identity.entity_type = EntityType::Place as i32;
    identity.identity = None;
    assert!(decode_human_image_identity(&identity.encode_to_vec()).is_err());
}

#[test]
fn identity_review_rejects_unknown_duplicate_and_unbounded_wire() {
    let teaching = fixture::assertion();
    let identity = HomewalkHumanImageIdentity {
        contract_version: VERSION.into(),
        scope: teaching.scope,
        source_import_id: teaching.source_import_id,
        source_import_request_sha256: teaching.source_import_request_sha256,
        image: teaching.image,
        entity_type: EntityType::Place as i32,
        identity: teaching.place,
    };
    let wire = identity.encode_to_vec();
    assert!(decode_human_image_identity(&wire).is_ok());
    let mut unknown = wire.clone();
    prost::encoding::encode_varint(8 << 3, &mut unknown);
    unknown.push(1);
    assert!(decode_human_image_identity(&unknown).is_err());
    let duplicate = [wire.as_slice(), wire.as_slice()].concat();
    assert!(decode_human_image_identity(&duplicate).is_err());
    assert!(decode_human_image_identity(&[]).is_err());
    assert!(decode_human_image_identity(&vec![0; 1_048_577]).is_err());
    let mut nested = vec![0x2a];
    prost::encoding::encode_varint(9000, &mut nested);
    nested.extend([0x28, 1].repeat(4500));
    assert!(decode_human_image_identity(&nested).is_err());
}
