//! Candidate-free HUMAN consumption over the configured native source owner.
use super::{
    authorize_controller, header, header_secret, import_response, one_header, to_bytes, Arc,
    CapabilityKind, Duration, Extension, ImportFailure, ImportRoute, IntoResponse, Json, Mutex,
    NativeHttpOwner, Request, Response, State, StatusCode, Store,
};
use crate::homewalk::admission::{ImageTeachingQuery, NativeEvidenceReadError};
use engram_core::homewalk_image_teaching::VERSION;

const REQUEST_DEADLINE: Duration = Duration::from_secs(30);
const HISTORY: &str = "engram.homewalk-image-teaching-history/v1";

fn transport_contract(route: ImportRoute) -> &'static str {
    if matches!(route, ImportRoute::PersonalSource) {
        "engram.homewalk-human-image-teaching/v2"
    } else {
        VERSION
    }
}

pub(super) async fn consume(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    import_response(
        tokio::time::timeout(REQUEST_DEADLINE, append(&store, &native, request))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    )
}
async fn append(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
) -> Result<Response, ImportFailure> {
    let secret = header_secret(request.headers(), CapabilityKind::Import)?;
    authorize_controller(store, &secret, ImportRoute::SourceOnly).await?;
    let source_route = native.lock().await.source_route();
    let contract = transport_contract(source_route);
    if request.uri().query().is_some() || request.headers().contains_key(header::CONTENT_ENCODING) {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    match one_header(request.headers(), "x-engram-homewalk-contract") {
        Some(value) if value == contract => (),
        Some(_) => return Err(ImportFailure::UnsupportedContract),
        None => return Err(StatusCode::BAD_REQUEST.into()),
    }
    let (import, assertion) = request
        .uri()
        .path()
        .strip_prefix(source_route.prefix())
        .and_then(|path| path.split_once("/image-teachings/"))
        .ok_or(StatusCode::BAD_REQUEST)?;
    let (import, assertion) = (
        super::human_claim::uuid(import)?,
        super::human_claim::uuid(assertion)?,
    );
    let body = tokio::time::timeout(Duration::from_secs(2), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let native = &mut *native;
    let receipt = store
        .consume_image_teaching(
            &secret,
            import,
            assertion,
            native
                .image_scope
                .as_ref()
                .ok_or(StatusCode::SERVICE_UNAVAILABLE)?,
            &mut native.owner,
        )
        .await
        .map_err(ImportFailure::from)?;
    Ok(Json(
        serde_json::json!({"contract_version": contract, "phase": "TEACHING_STORED",
        "claim_status": "PROPOSED", "proposer_type": "HUMAN", "effects": receipt}),
    )
    .into_response())
}

/// One exact HUMAN image-teaching Event source, selected by receiving/v5.
pub const IMAGE_TEACHING_ADMISSION_CONTRACT: &str =
    "engram.homewalk-human-image-teaching-admission/v1";
type ImageStore = Arc<Mutex<crate::homewalk::admission::ImageTeachingAdmissionStore>>;
pub fn image_teaching_router(store: ImageStore) -> axum::Router {
    axum::Router::new()
        .route(
            "/v1/homewalk/human-image-teaching-assertions",
            axum::routing::post(admit),
        )
        .with_state(store)
        .layer(axum::middleware::map_response(super::private_response))
}
async fn admit(State(store): State<ImageStore>, request: Request) -> Response {
    tokio::time::timeout(REQUEST_DEADLINE, admission(&store, request))
        .await
        .unwrap_or(Err(StatusCode::SERVICE_UNAVAILABLE))
        .unwrap_or_else(IntoResponse::into_response)
}
async fn admission(store: &ImageStore, request: Request) -> Result<Response, StatusCode> {
    let secret = header_secret(request.headers(), CapabilityKind::Review)?;
    store
        .lock()
        .await
        .authorize(&secret)
        .await
        .map_err(super::status)?;
    let wire = super::source_body(request, IMAGE_TEACHING_ADMISSION_CONTRACT).await?;
    let result = store
        .lock()
        .await
        .append_image_teaching(&secret, &wire)
        .await
        .map_err(super::status)?;
    super::source_response(result, IMAGE_TEACHING_ADMISSION_CONTRACT)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    object_name: Option<String>,
    object_id: Option<String>,
}

pub(super) async fn query(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    let mut response = import_response(
        tokio::time::timeout(REQUEST_DEADLINE, read(&store, &native, request, false))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    );
    response.headers_mut().insert(
        header::VARY,
        super::HeaderValue::from_static("X-Engram-Memory-Capability"),
    );
    response
}

pub(super) async fn query_history(
    State(store): State<Store>,
    Extension(native): Extension<Arc<Mutex<NativeHttpOwner>>>,
    request: Request,
) -> Response {
    let mut response = import_response(
        tokio::time::timeout(REQUEST_DEADLINE, read(&store, &native, request, true))
            .await
            .unwrap_or_else(|_| Err(StatusCode::SERVICE_UNAVAILABLE.into())),
    );
    response.headers_mut().insert(
        header::VARY,
        super::HeaderValue::from_static("X-Engram-Memory-Capability"),
    );
    response
}
async fn read(
    store: &Store,
    native: &Mutex<NativeHttpOwner>,
    request: Request,
    include_history: bool,
) -> Result<Response, ImportFailure> {
    let secret = header_secret(request.headers(), CapabilityKind::MemoryRead)?;
    store
        .lock()
        .await
        .authorize(&secret, CapabilityKind::MemoryRead)
        .await
        .map_err(ImportFailure::from)?;
    let contract = if include_history {
        HISTORY
    } else {
        transport_contract(native.lock().await.source_route())
    };
    if request.uri().to_string().len() > 1024
        || request.headers().contains_key(header::CONTENT_ENCODING)
        || one_header(request.headers(), "x-engram-homewalk-contract") != Some(contract)
    {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let axum::extract::Query(query) = axum::extract::Query::<Query>::try_from_uri(request.uri())
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    let query = match (query.object_name, query.object_id) {
        (Some(name), None)
            if !name.is_empty()
                && name.len() <= 256
                && name.trim() == name
                && !name.chars().any(char::is_control) =>
        {
            ImageTeachingQuery::ObjectName(name)
        }
        (None, Some(id)) => ImageTeachingQuery::ObjectId(super::human_claim::uuid(&id)?),
        _ => return Err(StatusCode::BAD_REQUEST.into()),
    };
    let body = tokio::time::timeout(Duration::from_secs(2), to_bytes(request.into_body(), 1))
        .await
        .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    if !body.is_empty() {
        return Err(StatusCode::BAD_REQUEST.into());
    }
    let mut store = store.lock().await;
    let mut native = native.lock().await;
    let native = &mut *native;
    let privacy = native
        .image_scope
        .as_ref()
        .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let read = if include_history {
        store
            .read_image_teaching_history(&secret, &query, privacy, &mut native.owner)
            .await
    } else {
        store
            .read_image_teachings(&secret, &query, privacy, &mut native.owner)
            .await
    }
    .map_err(|error| match error {
        NativeEvidenceReadError::Admission(error) => ImportFailure::from(error),
        NativeEvidenceReadError::ResourceLimit => {
            ImportFailure::from(StatusCode::PAYLOAD_TOO_LARGE)
        }
    })?;
    memory_response(read, native.source_route(), include_history)
}

fn memory_response(
    read: crate::homewalk::admission::ImageTeachingRead,
    source_route: ImportRoute,
    include_history: bool,
) -> Result<Response, ImportFailure> {
    use engram_core::proto::homewalk_image_entity_intent::Decision;
    use std::collections::BTreeSet;
    use uuid::Uuid;
    let named = |intent: Option<&engram_core::proto::HomewalkImageEntityIntent>| match intent
        .and_then(|intent| intent.decision.as_ref())
    {
        Some(Decision::CreateDistinct(named)) => Some(named.name.clone()),
        _ => None,
    };
    let mut objects = BTreeSet::new();
    let items = read.items.into_iter().map(|item| {
        let claim = &item.claim;
        let image = item.assertion.image.as_ref().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let selection = image.source.as_ref().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        let source_event = Uuid::from_slice(&selection.event_id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
        let ordinal = selection.evidence_ref_ordinal.ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
        objects.insert(item.effects.object_entity_id);
        let original = serde_json::json!({"effects":item.effects,
            "source_import_request_sha256":hex(&item.assertion.source_import_request_sha256),
            "object_name":named(item.assertion.object.as_ref()), "place_name":named(item.assertion.place.as_ref()),
            "claim_status":claim.status().as_str(),"proposer_type":claim.provenance().proposer().proposer_type().as_str(),
            "proposed_by_actor_id":Uuid::from_bytes(claim.provenance().proposed_by_actor_id().into_bytes()),
            "predicate":claim.proposition().predicate().as_str(),"initial_confidence":claim.initial_confidence().get(),
            "initial_confidence_ieee754_hex":format!("{:016x}",claim.initial_confidence().get().to_bits()),
            "world_valid_time":{"start":stamp(claim.valid_time().start()),"end":claim.valid_time().end().map(stamp)},
            "recorded_at":stamp(claim.recorded_at().timestamp()),"independently_observed":false,
            "image": image_response(image, &item.original_image, source_route, item.effects.source_import_id)?
        });
        if !include_history { return Ok::<_,StatusCode>(original); }
        let current_claim_id = item.corrections.last().map_or(item.effects.claim_id, |correction| correction.effects.claim_id);
        let corrections = item.corrections.into_iter().map(|correction| {
            let claim = correction.claim;
            serde_json::json!({"effects":correction.effects,
                "claim_status":claim.status().as_str(),"proposer_type":claim.provenance().proposer().proposer_type().as_str(),
                "proposed_by_actor_id":Uuid::from_bytes(claim.provenance().proposed_by_actor_id().into_bytes()),
                "predicate":claim.proposition().predicate().as_str(),"initial_confidence":claim.initial_confidence().get(),
                "initial_confidence_ieee754_hex":format!("{:016x}",claim.initial_confidence().get().to_bits()),
                "world_valid_time":{"start":stamp(claim.valid_time().start()),"end":claim.valid_time().end().map(stamp)},
                "recorded_at":stamp(claim.recorded_at().timestamp()),"independently_observed":false,
                "reason":correction.assertion.reason,
                "source_import_request_sha256":hex(&correction.assertion.source_import_request_sha256),
                "evidence_path":format!("{}{}/evidence/{source_event}/{ordinal}/mcap",source_route.prefix(),item.effects.source_import_id)})
        }).collect::<Vec<_>>();
        Ok(serde_json::json!({"original":original,"corrections":corrections,"current_claim_id":current_claim_id}))
    }).collect::<Result<Vec<_>,_>>()?;
    let scope = &read.scope;
    let body = serde_json::to_vec(&serde_json::json!({"contract_version":if include_history { HISTORY } else { transport_contract(source_route) },"checked_at":stamp(read.checked_at),
        "scope":{"tenant_id":Uuid::from_slice(&scope.tenant_id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,
            "site_id":Uuid::from_slice(&scope.site_id).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?,
            "purpose":scope.purpose,"privacy_class":engram_core::proto::PrivacyClass::try_from(scope.privacy_class)
                .map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?.as_str_name()},
        "matching_object_ids":objects,"items":items})).map_err(|_|StatusCode::INTERNAL_SERVER_ERROR)?;
    if body.len() > 1_048_576 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE.into());
    }
    Ok(([("content-type", "application/json")], body).into_response())
}
pub(super) fn stamp(value: engram_core::claim::ExactTimestamp) -> serde_json::Value {
    serde_json::json!({"seconds":value.seconds().to_string(),"nanos":value.nanos()})
}
pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").expect("String writes");
        s
    })
}

pub(super) fn image_response(
    image: &engram_core::proto::HomewalkTeachingImage,
    lineage: &crate::homewalk::admission::ImageLineage,
    source_route: ImportRoute,
    import: uuid::Uuid,
) -> Result<serde_json::Value, StatusCode> {
    let selection = image
        .source
        .as_ref()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let source_event = uuid::Uuid::from_slice(&selection.event_id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let ordinal = selection
        .evidence_ref_ordinal
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let coordinate = &lineage.coordinate;
    Ok(
        serde_json::json!({"source_event_id":source_event,"reference_ordinal":ordinal,
                "message_wire_sha256":hex(&image.message_wire_sha256),"header_wire_sha256":hex(&image.header_wire_sha256),
                "pixel_payload_sha256":hex(&image.pixel_payload_sha256),"width":image.width,"height":image.height,
                "original_record_ordinal":coordinate.record_ordinal.to_string(), "original_message_ordinal":coordinate.message_ordinal.to_string(),
                "original_channel_message_ordinal":coordinate.channel_message_ordinal.to_string(),"original_channel_id":coordinate.channel_id,
                "original_sequence":coordinate.sequence,"original_log_time_ns":coordinate.log_time_ns.to_string(),
                "original_publish_time_ns":coordinate.publish_time_ns.to_string(),"clocks":lineage.clocks,
                "evidence_path":format!("{}{}/evidence/{source_event}/{ordinal}/mcap",source_route.prefix(),import)}),
    )
}
