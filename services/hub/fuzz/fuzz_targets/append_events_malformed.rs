#![no_main]

use engram_core::event::{evidence_object_schema_registration, SchemaAdmission};
use engram_core::proto::AppendEventsRequest;
use libfuzzer_sys::fuzz_target;
use prost::Message;

const MAX_REQUEST_BYTES: usize = 5 * 1024 * 1024;
const MAX_EVENT_WIRES: usize = 64;

fuzz_target!(|data: &[u8]| {
    let registrations = [evidence_object_schema_registration()];
    let admission = SchemaAdmission::new(&registrations).expect("static registration is valid");

    // Exercise the raw Event wire boundary independently of the batch shape.
    let _ = admission.decode(data);

    // Match the gRPC decoder ceiling and cap the decoded collection traversal.
    if data.len() > MAX_REQUEST_BYTES {
        return;
    }
    if let Ok(request) = AppendEventsRequest::decode(data) {
        for wire in request.event_wires.iter().take(MAX_EVENT_WIRES) {
            let _ = admission.decode(wire);
        }
    }
});
