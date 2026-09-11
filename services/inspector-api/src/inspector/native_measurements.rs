//! Retained measurement explanations through the existing current-use owner.
use super::{
    exact_timestamp_dto, lower_hex, one_capability, parse_exact_uuid_path, to_bytes, world,
    ExactTime, HeaderMap, InspectorHttpError, InspectorHttpState, InspectorReadError, IntoResponse,
    OriginalUri, Response, Serialize, State, TimeIntervalDto, Uri, Uuid,
};
use engram_core::proto::{
    HomewalkArtifactKind, HomewalkArtifactReference, HomewalkCandidateReference,
    HomewalkHashProfile, HomewalkObservationMeasurement, Region3D,
};
use engram_hub::homewalk::admission::{RetainedMeasurementSource, ReviewQualification};
use engram_validators::homewalk_demo::{Verdict, VERSION};

#[derive(Serialize)]
struct Report<'a> {
    contract_version: &'static str,
    import_id: Uuid,
    checked_at: ExactTime,
    canonical_observations_available: bool,
    validator_version: &'static str,
    request_sha256: String,
    world_profile_sha256: String,
    source_policy_sha256: String,
    installed_measurement_artifacts: Artifacts<'a>,
    candidates: Vec<Assessment<'a>>,
    measurement_sources: Vec<MeasurementEvidence<'a>>,
}
#[derive(Serialize)]
struct Assessment<'a> {
    candidate_id: &'a str,
    verdict: &'static str,
    reasons: Vec<&'static str>,
}
#[derive(Serialize)]
struct Artifacts<'a> {
    clock: PinnedArtifact<'a>,
    frame: PinnedArtifact<'a>,
    quality: PinnedArtifact<'a>,
}
#[derive(Serialize)]
struct PinnedArtifact<'a> {
    kind: &'static str,
    hash_profile: &'static str,
    artifact: ArtifactVersion<'a>,
}
#[derive(Serialize)]
struct ArtifactVersion<'a> {
    name: &'a str,
    version: &'a str,
    content_hash: String,
}
#[derive(Serialize)]
struct Reference<'a> {
    source_session_id: &'a str,
    source_package_sha256: String,
    imported_revision: String,
    candidate_batch_event_id: Uuid,
    candidate_batch_sha256: String,
    external_candidate_id: &'a str,
    candidate_sha256: String,
}
#[derive(Serialize)]
struct Selection {
    event_id: Uuid,
    evidence_ref_ordinal: u32,
}
#[derive(Serialize)]
struct Bounds<'a> {
    coordinate_frame: &'a str,
    min_x_m: f64,
    min_y_m: f64,
    min_z_m: f64,
    max_x_m: f64,
    max_y_m: f64,
    max_z_m: f64,
}
#[derive(Serialize)]
struct MeasurementEvidence<'a> {
    event_id: Uuid,
    actor_id: Uuid,
    event_wire_sha256: String,
    measurement_contract_version: &'a str,
    candidate: Reference<'a>,
    source_evidence: Vec<Selection>,
    source_frame: &'a str,
    measured_at: ExactTime,
    measurement_valid_time: TimeIntervalDto,
    clock_uncertainty_ns: Option<String>,
    subject_bounds: Option<Bounds<'a>>,
    reference_bounds: Option<Bounds<'a>>,
    subject_error_bound_m: Option<f64>,
    reference_error_bound_m: Option<f64>,
    clock_qualification: PinnedArtifact<'a>,
    frame_qualification: PinnedArtifact<'a>,
    quality_profile: PinnedArtifact<'a>,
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
        axum::http::HeaderValue::from_static("X-Engram-Memory-Capability"),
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
    if uri.query().is_some() || headers.contains_key("content-encoding") {
        return Err(InspectorHttpError::invalid());
    }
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
    let path = uri
        .path()
        .strip_suffix("/measurements")
        .ok_or_else(InspectorHttpError::invalid)?;
    let import = parse_exact_uuid_path(path, "/v1/homewalk/imports/")?;
    let data = state
        .data
        .as_ref()
        .ok_or_else(InspectorHttpError::not_configured)?;
    let result = data
        .read_native_measurements(import)
        .await
        .map_err(map_error)?;
    if result.report.import_id() != import {
        return Err(InspectorHttpError::from_read(invalid()));
    }
    let body = encode(&result).map_err(InspectorHttpError::from_read)?;
    Ok(([("content-type", "application/json")], body).into_response())
}
fn invalid() -> InspectorReadError {
    InspectorReadError::InvalidStoredState
}
fn bounded(count: usize) -> Result<(), InspectorReadError> {
    if count > 256 {
        Err(InspectorReadError::ResourceLimit)
    } else {
        Ok(())
    }
}
fn hash(value: &[u8]) -> Result<String, InspectorReadError> {
    if value.len() != 32 {
        return Err(invalid());
    }
    Ok(lower_hex(value))
}
fn uuid(value: &[u8]) -> Result<Uuid, InspectorReadError> {
    let id = Uuid::from_slice(value).map_err(|_| invalid())?;
    if id.get_version_num() != 7 || id.get_variant() != uuid::Variant::RFC4122 {
        return Err(invalid());
    }
    Ok(id)
}
fn timestamp(value: &prost_types::Timestamp) -> Result<ExactTime, InspectorReadError> {
    ExactTime::from_parts(value.seconds, value.nanos)
}
fn artifact(
    value: &HomewalkArtifactReference,
    expected: HomewalkArtifactKind,
) -> Result<PinnedArtifact<'_>, InspectorReadError> {
    if value.kind != expected as i32
        || value.hash_profile != HomewalkHashProfile::Sha256ExactBytes as i32
    {
        return Err(invalid());
    }
    let version = value.artifact.as_ref().ok_or_else(invalid)?;
    Ok(PinnedArtifact {
        kind: expected.as_str_name(),
        hash_profile: HomewalkHashProfile::Sha256ExactBytes.as_str_name(),
        artifact: ArtifactVersion {
            name: &version.name,
            version: &version.version,
            content_hash: hash(&version.content_hash)?,
        },
    })
}
fn reference(value: &HomewalkCandidateReference) -> Result<Reference<'_>, InspectorReadError> {
    Ok(Reference {
        source_session_id: &value.source_session_id,
        source_package_sha256: hash(&value.source_package_sha256)?,
        imported_revision: value.imported_revision.to_string(),
        candidate_batch_event_id: uuid(&value.candidate_batch_event_id)?,
        candidate_batch_sha256: hash(&value.candidate_batch_sha256)?,
        external_candidate_id: &value.external_candidate_id,
        candidate_sha256: hash(&value.candidate_sha256)?,
    })
}
fn bounds(value: &Region3D) -> Result<Bounds<'_>, InspectorReadError> {
    if ![
        value.min_x_m,
        value.min_y_m,
        value.min_z_m,
        value.max_x_m,
        value.max_y_m,
        value.max_z_m,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err(invalid());
    }
    Ok(Bounds {
        coordinate_frame: &value.coordinate_frame,
        min_x_m: value.min_x_m,
        min_y_m: value.min_y_m,
        min_z_m: value.min_z_m,
        max_x_m: value.max_x_m,
        max_y_m: value.max_y_m,
        max_z_m: value.max_z_m,
    })
}
fn source<'a>(
    value: &'a RetainedMeasurementSource,
    report: &ReviewQualification,
) -> Result<MeasurementEvidence<'a>, InspectorReadError> {
    let m: &HomewalkObservationMeasurement = value.measurement();
    bounded(m.source_evidence.len())?;
    if m.subject_error_bound_m.is_some_and(|v| !v.is_finite())
        || m.reference_error_bound_m.is_some_and(|v| !v.is_finite())
    {
        return Err(invalid());
    }
    let interval = m.measurement_valid_time.as_ref().ok_or_else(invalid)?;
    Ok(MeasurementEvidence {
        event_id: value.event_id(),
        actor_id: value.actor_id(),
        event_wire_sha256: hash(
            report
                .source_wire_sha256()
                .get(value.event_id().as_bytes().as_slice())
                .ok_or_else(invalid)?,
        )?,
        measurement_contract_version: &m.contract_version,
        candidate: reference(m.candidate.as_ref().ok_or_else(invalid)?)?,
        source_evidence: m
            .source_evidence
            .iter()
            .map(|s| {
                let ordinal = s
                    .evidence_ref_ordinal
                    .filter(|v| *v <= 255)
                    .ok_or_else(invalid)?;
                Ok(Selection {
                    event_id: uuid(&s.event_id)?,
                    evidence_ref_ordinal: ordinal,
                })
            })
            .collect::<Result<_, InspectorReadError>>()?,
        source_frame: &m.source_frame,
        measured_at: timestamp(m.measured_at.as_ref().ok_or_else(invalid)?)?,
        measurement_valid_time: TimeIntervalDto {
            start: timestamp(interval.start.as_ref().ok_or_else(invalid)?)?,
            end: interval.end.as_ref().map(timestamp).transpose()?,
        },
        clock_uncertainty_ns: m.clock_uncertainty_ns.map(|v| v.to_string()),
        subject_bounds: m.subject_bounds.as_ref().map(bounds).transpose()?,
        reference_bounds: m.reference_bounds.as_ref().map(bounds).transpose()?,
        subject_error_bound_m: m.subject_error_bound_m,
        reference_error_bound_m: m.reference_error_bound_m,
        clock_qualification: artifact(
            m.clock_qualification.as_ref().ok_or_else(invalid)?,
            HomewalkArtifactKind::ClockQualification,
        )?,
        frame_qualification: artifact(
            m.frame_qualification.as_ref().ok_or_else(invalid)?,
            HomewalkArtifactKind::FrameQualification,
        )?,
        quality_profile: artifact(
            m.quality_profile.as_ref().ok_or_else(invalid)?,
            HomewalkArtifactKind::WorldProfile,
        )?,
    })
}
fn encode(read: &world::NativeMeasurementRead) -> Result<Vec<u8>, InspectorReadError> {
    let q = read.report.qualification();
    bounded(q.candidates().len())?;
    bounded(q.measurement_sources().len())?;
    let mut candidates = q
        .candidates()
        .iter()
        .map(|c| {
            bounded(c.reasons().len())?;
            Ok(Assessment {
                candidate_id: c.candidate_id(),
                verdict: match c.verdict() {
                    Verdict::Support => "SUPPORT",
                    Verdict::Contradict => "CONTRADICT",
                    Verdict::Unknown => "UNKNOWN",
                },
                reasons: c.reasons().iter().map(|r| r.code()).collect(),
            })
        })
        .collect::<Result<Vec<_>, InspectorReadError>>()?;
    candidates.sort_by(|a, b| a.candidate_id.cmp(b.candidate_id));
    let mut measurement_sources = q
        .measurement_sources()
        .iter()
        .map(|s| source(s, q))
        .collect::<Result<Vec<_>, _>>()?;
    measurement_sources.sort_by(|a, b| {
        (a.candidate.external_candidate_id, a.event_id)
            .cmp(&(b.candidate.external_candidate_id, b.event_id))
    });
    let body = serde_json::to_vec(&Report {
        contract_version: "engram.native-measurement-explanation/draft-v1",
        import_id: read.report.import_id(),
        checked_at: exact_timestamp_dto(q.evaluated_at())?,
        canonical_observations_available: false,
        validator_version: VERSION,
        request_sha256: lower_hex(q.request_sha256()),
        world_profile_sha256: lower_hex(q.profile_sha256()),
        source_policy_sha256: lower_hex(q.policy_sha256()),
        installed_measurement_artifacts: Artifacts {
            clock: artifact(&read.artifacts[0], HomewalkArtifactKind::ClockQualification)?,
            frame: artifact(&read.artifacts[1], HomewalkArtifactKind::FrameQualification)?,
            quality: artifact(&read.artifacts[2], HomewalkArtifactKind::WorldProfile)?,
        },
        candidates,
        measurement_sources,
    })
    .map_err(|_| invalid())?;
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
        E::InvalidStoredState => InspectorHttpError::from_read(invalid()),
        E::Database => InspectorHttpError::from_read(InspectorReadError::Database),
    }
}
