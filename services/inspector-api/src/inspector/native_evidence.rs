//! Exact native source metadata, buffered behind independent current-use gates.
use super::{
    constant_time_eq, exact_timestamp_dto, lower_hex, one_capability, one_header_capability,
    parse_exact_uuid_value, timestamp_ns_u64, to_bytes, valid_local_capability, world, ExactTime,
    HeaderMap, InspectorHttpError, InspectorHttpState, InspectorReadError, IntoResponse,
    OriginalUri, Response, Serialize, State, Uri, Uuid,
};
use engram_hub::homewalk::admission::{NativeEvidenceSelection, NativeSourceEvidence};

pub(super) const HASH_CONTEXT: &str = "engram.local-native-source-evidence.read-capability.v1";
const HEADER: &str = "x-engram-evidence-capability";

#[derive(Serialize)]
struct Report<'a> {
    contract_version: &'static str,
    import_id: Uuid,
    checked_at: ExactTime,
    canonical_observations_available: bool,
    semantic_media_decoded: bool,
    request_sha256: String,
    source_policy_sha256: String,
    event_id: Uuid,
    event_wire_sha256: String,
    reference_ordinal: String,
    evidence_id: Uuid,
    selector_profile: &'static str,
    content_sha256: String,
    file_bytes: String,
    privacy_class: &'static str,
    topic: &'a str,
    selection: Bounds,
    messages: Vec<Coordinates>,
}
#[derive(Serialize)]
struct Bounds {
    start_time_ns: Option<String>,
    end_time_exclusive_ns: Option<String>,
    frame_start: Option<String>,
    frame_end_exclusive: Option<String>,
}
#[derive(Serialize)]
struct Coordinates {
    message_ordinal: String,
    channel_message_ordinal: String,
    channel_id: String,
    log_time_ns: String,
    publish_time_ns: String,
}

pub(super) async fn get(
    State(state): State<InspectorHttpState>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    request: axum::extract::Request,
) -> Response {
    let mut response = read(state, headers, uri, request).await.into_response();
    response.headers_mut().insert(
        "cache-control",
        axum::http::HeaderValue::from_static("no-store"),
    );
    response.headers_mut().insert(
        "vary",
        axum::http::HeaderValue::from_static(
            "X-Engram-Memory-Capability, X-Engram-Evidence-Capability",
        ),
    );
    response
}

async fn read(
    state: InspectorHttpState,
    headers: HeaderMap,
    uri: Uri,
    request: axum::extract::Request,
) -> Result<Response, InspectorHttpError> {
    if !state.authorize(one_capability(&headers)?) {
        return Err(InspectorHttpError::access_denied());
    }
    let token = one_header_capability(&headers, HEADER)?;
    if !valid_local_capability(token)
        || !state.native_evidence_hash.is_some_and(|expected| {
            constant_time_eq(
                &blake3::derive_key(HASH_CONTEXT, token.as_bytes()),
                &expected,
            )
        })
    {
        return Err(InspectorHttpError::access_denied());
    }
    if uri.query().is_some() || headers.contains_key("content-encoding") {
        return Err(InspectorHttpError::invalid());
    }
    let selection = selection(uri.path())?;
    if !tokio::time::timeout(
        std::time::Duration::from_secs(2),
        to_bytes(request.into_body(), 1),
    )
    .await
    .map_err(|_| InspectorHttpError::invalid())?
    .map_err(|_| InspectorHttpError::invalid())?
    .is_empty()
    {
        return Err(InspectorHttpError::invalid());
    }
    let data = state
        .data
        .as_ref()
        .ok_or_else(InspectorHttpError::not_configured)?;
    let result = data
        .read_native_evidence(selection)
        .await
        .map_err(map_error)?;
    if result.import_id() != selection.import_id()
        || result.event_id() != selection.event_id()
        || result.reference_ordinal() != selection.reference_ordinal()
    {
        return Err(InspectorHttpError::from_read(
            InspectorReadError::InvalidStoredState,
        ));
    }
    let body = encode(&result).map_err(InspectorHttpError::from_read)?;
    Ok(([("content-type", "application/json")], body).into_response())
}

fn selection(path: &str) -> Result<NativeEvidenceSelection, InspectorHttpError> {
    let mut parts = path
        .strip_prefix("/v1/homewalk/imports/")
        .ok_or_else(InspectorHttpError::invalid)?
        .split('/');
    let import = parse_exact_uuid_value(parts.next().ok_or_else(InspectorHttpError::invalid)?)?;
    if parts.next() != Some("evidence") {
        return Err(InspectorHttpError::invalid());
    }
    let event = parse_exact_uuid_value(parts.next().ok_or_else(InspectorHttpError::invalid)?)?;
    let text = parts.next().ok_or_else(InspectorHttpError::invalid)?;
    let ordinal = text
        .parse::<u8>()
        .map_err(|_| InspectorHttpError::invalid())?;
    if ordinal.to_string() != text || parts.next().is_some() {
        return Err(InspectorHttpError::invalid());
    }
    NativeEvidenceSelection::new(import, event, ordinal).map_err(|_| InspectorHttpError::invalid())
}

fn timestamp_ns(value: &prost_types::Timestamp) -> Result<String, InspectorReadError> {
    timestamp_ns_u64(value).map(|value| value.to_string())
}

fn encode(read: &NativeSourceEvidence) -> Result<Vec<u8>, InspectorReadError> {
    if read.messages().len() > 256 || read.topic().len() > 4096 {
        return Err(InspectorReadError::ResourceLimit);
    }
    if read.topic().is_empty() || read.topic().chars().any(char::is_control) {
        return Err(InspectorReadError::InvalidStoredState);
    }
    let reference = read.signed_reference();
    let body = serde_json::to_vec(&Report {
        contract_version: "engram.native-source-evidence/draft-v1",
        import_id: read.import_id(),
        checked_at: exact_timestamp_dto(read.checked_at())?,
        canonical_observations_available: false,
        semantic_media_decoded: false,
        request_sha256: lower_hex(read.request_sha256()),
        source_policy_sha256: lower_hex(read.source_policy_sha256()),
        event_id: read.event_id(),
        event_wire_sha256: lower_hex(read.event_wire_sha256()),
        reference_ordinal: read.reference_ordinal().to_string(),
        evidence_id: read.evidence_id(),
        selector_profile: "mcap-log-time-channel-order-half-open-v0",
        content_sha256: lower_hex(read.content_sha256()),
        file_bytes: read.file_bytes().to_string(),
        privacy_class: match read.privacy_class() {
            engram_evidence::PrivacyClass::Public => "PUBLIC",
            engram_evidence::PrivacyClass::SiteInternal => "SITE_INTERNAL",
            engram_evidence::PrivacyClass::Personal => "PERSONAL",
            engram_evidence::PrivacyClass::SensitivePersonal => "SENSITIVE_PERSONAL",
            engram_evidence::PrivacyClass::RestrictedOperational => "RESTRICTED_OPERATIONAL",
            engram_evidence::PrivacyClass::SafetyCritical => "SAFETY_CRITICAL",
        },
        topic: read.topic(),
        selection: Bounds {
            start_time_ns: reference
                .start_time
                .as_ref()
                .map(timestamp_ns)
                .transpose()?,
            end_time_exclusive_ns: reference.end_time.as_ref().map(timestamp_ns).transpose()?,
            frame_start: reference.frame_start.map(|v| v.to_string()),
            frame_end_exclusive: reference.frame_end.map(|v| v.to_string()),
        },
        messages: read
            .messages()
            .iter()
            .map(|m| Coordinates {
                message_ordinal: m.message_order().to_string(),
                channel_message_ordinal: m.channel_message_order().to_string(),
                channel_id: m.channel_id().get().to_string(),
                log_time_ns: m.log_time_ns().to_string(),
                publish_time_ns: m.publish_time_ns().to_string(),
            })
            .collect(),
    })
    .map_err(|_| InspectorReadError::InvalidStoredState)?;
    if body.len() > 1_048_576 {
        return Err(InspectorReadError::ResourceLimit);
    }
    Ok(body)
}

fn map_error(error: world::InspectorWorldError) -> InspectorHttpError {
    use world::InspectorWorldError as E;
    match error {
        E::OwnerUnavailable => InspectorHttpError::not_configured(),
        E::AccessDenied => InspectorHttpError::access_denied(),
        E::InvalidRequest => InspectorHttpError::invalid(),
        E::ResourceLimit => InspectorHttpError::from_read(InspectorReadError::ResourceLimit),
        E::InvalidStoredState => {
            InspectorHttpError::from_read(InspectorReadError::InvalidStoredState)
        }
        E::Database => InspectorHttpError::from_read(InspectorReadError::Database),
    }
}
