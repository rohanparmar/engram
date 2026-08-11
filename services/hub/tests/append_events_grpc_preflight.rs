use engram_hub::grpc::events::{preflight_append_events_message, AppendEventsPreflightError};

const MAX_EVENT_WIRE_BYTES: usize = 1024 * 1024;
const MAX_BATCH_WIRE_BYTES: usize = 4 * 1024 * 1024;

#[test]
fn preflight_rejects_millions_of_deprecated_empty_typed_fields_without_decoding() {
    let mut message = Vec::with_capacity(4_000_000);
    for _ in 0..2_000_000 {
        // AppendEventsRequest.events, length-delimited, empty EventEnvelope.
        message.extend_from_slice(&[0x1a, 0x00]);
    }

    assert_eq!(
        preflight_append_events_message(&message),
        Err(AppendEventsPreflightError::DeprecatedTypedEvents),
    );
}

#[test]
fn preflight_bounds_exact_event_wire_count_and_sizes() {
    let mut too_many = Vec::with_capacity(130);
    for _ in 0..65 {
        // AppendEventsRequest.event_wires, length-delimited, empty bytes.
        too_many.extend_from_slice(&[0x32, 0x00]);
    }
    assert_eq!(
        preflight_append_events_message(&too_many),
        Err(AppendEventsPreflightError::TooManyEvents),
    );

    let one_oversized_wire = bytes_field(6, &vec![0; MAX_EVENT_WIRE_BYTES + 1]);
    assert_eq!(
        preflight_append_events_message(&one_oversized_wire),
        Err(AppendEventsPreflightError::EventTooLarge),
    );

    let mut oversized_batch = Vec::with_capacity(MAX_BATCH_WIRE_BYTES + 64);
    for _ in 0..4 {
        oversized_batch.extend_from_slice(&bytes_field(6, &vec![0; MAX_EVENT_WIRE_BYTES]));
    }
    oversized_batch.extend_from_slice(&bytes_field(6, &[0]));
    assert_eq!(
        preflight_append_events_message(&oversized_batch),
        Err(AppendEventsPreflightError::BatchTooLarge),
    );
}

#[test]
fn preflight_rejects_malformed_outer_and_nested_protobuf() {
    assert_eq!(
        preflight_append_events_message(&[0x80]),
        Err(AppendEventsPreflightError::MalformedProtobuf),
    );

    // RequestContext containing a truncated varint-valued unknown field.
    assert_eq!(
        preflight_append_events_message(&[0x0a, 0x01, 0x80]),
        Err(AppendEventsPreflightError::MalformedProtobuf),
    );

    // RequestContext.purpose is a string and must be valid UTF-8 before Prost allocates it.
    assert_eq!(
        preflight_append_events_message(&[0x0a, 0x03, 0x4a, 0x01, 0xff]),
        Err(AppendEventsPreflightError::MalformedProtobuf),
    );
}

fn bytes_field(field_number: u8, value: &[u8]) -> Vec<u8> {
    let mut encoded = vec![(field_number << 3) | 2];
    encode_varint(value.len() as u64, &mut encoded);
    encoded.extend_from_slice(value);
    encoded
}

fn encode_varint(mut value: u64, output: &mut Vec<u8>) {
    while value >= 0x80 {
        output.push(u8::try_from(value & 0x7f).unwrap() | 0x80);
        value >>= 7;
    }
    output.push(u8::try_from(value).unwrap());
}
