#![no_main]

use engram_core::event::{
    evidence_object_schema_registration, SchemaAdmission, MAX_EVENT_ENVELOPE_BYTES,
};
use engram_core::proto::{AppendEventsRequest, Compression, RequestContext};
use engram_hub::append::{draft_batch_hash, validate_append_call, AppendCall, TrustedEventScope};
use engram_hub::grpc::events::preflight_append_events_message;
use libfuzzer_sys::fuzz_target;
use prost::Message;

const MAX_REQUEST_BYTES: usize = 5 * 1024 * 1024;
const MAX_EVENT_WIRES: usize = 64;
const MAX_BASELINE_WIRE_BYTES: usize = 1024;

const TENANT_ID: &str = "01989abc-0000-7000-8000-000000000002";
const SITE_ID: &str = "01989abc-0000-7000-8000-000000000003";
const PRINCIPAL_ID: &str = "01989abc-0000-7000-8000-000000000004";
const ROBOT_ID: &str = "01989abc-0000-7000-8000-000000000005";
const ROBOT_BOOT_ID: [u8; 16] = 0x0198_9abc_0000_7000_8000_0000_0000_0006_u128.to_be_bytes();
const PURPOSE: &str = "fixture";

fuzz_target!(|data: &[u8]| {
    let registrations = [evidence_object_schema_registration()];
    let admission = SchemaAdmission::new(&registrations).expect("static registration is valid");

    if data.len() > MAX_REQUEST_BYTES {
        return;
    }

    // Exercise the raw Event wire boundary independently of the batch shape.
    if data.len() <= MAX_EVENT_ENVELOPE_BYTES {
        let _ = admission.decode(data);
    }

    let preflight = preflight_append_events_message(data);

    let scope = trusted_scope();
    let _ = validate_append_call(&scope, &valid_call(&scope, fuzz_batch_wires(data)));

    // Generated decode only sees the allocation-bounded production preflight.
    if preflight.is_err() {
        return;
    }
    if let Ok(request) = AppendEventsRequest::decode(data) {
        let AppendEventsRequest {
            context,
            robot_boot_id,
            compression,
            batch_hash,
            event_wires,
            ..
        } = request;
        for wire in event_wires.iter().take(MAX_EVENT_WIRES) {
            let _ = admission.decode(wire);
        }

        let decoded_call = AppendCall {
            request_context: context,
            robot_boot_id,
            event_wires,
            compression,
            batch_hash,
        };
        let _ = validate_append_call(&scope, &decoded_call);
        let AppendCall {
            request_context,
            robot_boot_id,
            compression,
            batch_hash,
            ..
        } = decoded_call;

        let baseline_wire = if data.is_empty() {
            vec![0]
        } else {
            data[..data.len().min(MAX_BASELINE_WIRE_BYTES)].to_vec()
        };
        let baseline_wires = vec![baseline_wire];

        validate_append_call(&scope, &valid_call(&scope, baseline_wires.clone()))
            .expect("the normalized append call is valid");

        let mut context_call = valid_call(&scope, baseline_wires.clone());
        context_call.request_context = request_context;
        let _ = validate_append_call(&scope, &context_call);

        let mut boot_call = valid_call(&scope, baseline_wires.clone());
        boot_call.robot_boot_id = robot_boot_id;
        let _ = validate_append_call(&scope, &boot_call);

        let mut compression_call = valid_call(&scope, baseline_wires.clone());
        compression_call.compression = compression;
        let _ = validate_append_call(&scope, &compression_call);

        let mut hash_call = valid_call(&scope, baseline_wires);
        hash_call.batch_hash = batch_hash;
        let _ = validate_append_call(&scope, &hash_call);
    }
});

fn fuzz_batch_wires(data: &[u8]) -> Vec<Vec<u8>> {
    let Some((&selector, payload)) = data.split_first() else {
        return Vec::new();
    };
    match selector % 3 {
        0 => vec![Vec::new(); usize::from(payload.first().copied().unwrap_or_default())],
        1 => vec![payload.to_vec()],
        _ => payload
            .chunks(MAX_EVENT_ENVELOPE_BYTES)
            .map(<[u8]>::to_vec)
            .collect(),
    }
}

fn trusted_scope() -> TrustedEventScope {
    TrustedEventScope::new(
        TENANT_ID.parse().expect("fixed tenant UUID is valid"),
        SITE_ID.parse().expect("fixed site UUID is valid"),
        PRINCIPAL_ID.parse().expect("fixed principal UUID is valid"),
        ROBOT_ID.parse().expect("fixed robot UUID is valid"),
        PURPOSE,
    )
    .expect("fixed fuzz Scope is valid")
}

fn valid_call(scope: &TrustedEventScope, event_wires: Vec<Vec<u8>>) -> AppendCall {
    AppendCall {
        request_context: Some(RequestContext {
            principal_id: scope.principal_id().as_bytes().to_vec(),
            tenant_id: scope.tenant_id().as_bytes().to_vec(),
            site_id: scope.site_id().as_bytes().to_vec(),
            robot_id: scope.robot_id().as_bytes().to_vec(),
            purpose: scope.purpose().to_owned(),
            ..RequestContext::default()
        }),
        robot_boot_id: ROBOT_BOOT_ID.to_vec(),
        compression: Compression::None as i32,
        batch_hash: draft_batch_hash(&event_wires).to_vec(),
        event_wires,
    }
}
