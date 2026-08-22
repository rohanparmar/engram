//! Fail-closed read projection for one exact admitted model-proposal Event.

use engram_core::event::{
    model_proposal_run_schema_registration, SchemaAdmission, MODEL_PROPOSAL_RUN_EVENT_TYPE,
    MODEL_PROPOSAL_RUN_SCHEMA_VERSION, MODEL_PROPOSAL_RUN_TYPE_URL,
};
use engram_core::proto::{EventEnvelope, PrivacyClass, RetentionClass};
use prost::Message as _;
use prost_types::{value::Kind, Struct};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

pub(crate) const MODEL_PROPOSAL_CONTRACT_VERSION: &str = "engram.inspector-model-proposal/draft-v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ModelProposalDecodeError {
    NotModelProposal,
    InvalidStoredState,
}

#[derive(Debug)]
pub(crate) struct DecodedModelProposal {
    run: ModelRunDto,
    durable_disposition: String,
    model: ModelDto,
    prompt: PromptDto,
    output: OutputDto,
    source_event_id: Uuid,
    evidence_reference_ordinal: u8,
    usage: UsageDto,
    safety_filters: Value,
    policy: PolicyDto,
}

impl DecodedModelProposal {
    #[must_use]
    pub(crate) const fn source_event_id(&self) -> Uuid {
        self.source_event_id
    }

    #[must_use]
    pub(crate) const fn evidence_reference_ordinal(&self) -> u8 {
        self.evidence_reference_ordinal
    }

    #[must_use]
    pub(crate) fn into_envelope(
        self,
        access_profile: &'static str,
        evidence: SourceEvidenceDto,
    ) -> ModelProposalEnvelope {
        let claim_materialization = if self.durable_disposition == "PROPOSED" {
            if self.output.claims.is_empty() {
                "NO_CANDIDATE_CLAIMS"
            } else {
                "PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED"
            }
        } else {
            "QUARANTINED_NO_CLAIM"
        };
        ModelProposalEnvelope {
            contract_version: MODEL_PROPOSAL_CONTRACT_VERSION,
            authority_evaluated: false,
            access_profile,
            receipt_authority: "LOCAL_DEVELOPMENT_ONLY",
            truth_boundary: TruthBoundaryDto {
                model_output_kind: "PROPOSAL",
                belief_status: "NOT_A_BELIEF",
                claim_materialization,
                direct_belief_materialization_allowed: false,
            },
            durable_disposition: self.durable_disposition,
            run: self.run,
            model: self.model,
            prompt: self.prompt,
            output: self.output,
            evidence,
            usage: self.usage,
            safety_filters: self.safety_filters,
            policy: self.policy,
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct ModelProposalEnvelope {
    contract_version: &'static str,
    authority_evaluated: bool,
    access_profile: &'static str,
    receipt_authority: &'static str,
    truth_boundary: TruthBoundaryDto,
    durable_disposition: String,
    run: ModelRunDto,
    model: ModelDto,
    prompt: PromptDto,
    output: OutputDto,
    evidence: SourceEvidenceDto,
    usage: UsageDto,
    safety_filters: Value,
    policy: PolicyDto,
}

#[derive(Debug, Serialize)]
struct TruthBoundaryDto {
    model_output_kind: &'static str,
    belief_status: &'static str,
    claim_materialization: &'static str,
    direct_belief_materialization_allowed: bool,
}

#[derive(Debug, Serialize)]
struct ModelRunDto {
    event_id: Uuid,
    source_actor_id: Uuid,
    observed_at_ns: String,
    recorded_at_ns: String,
    trace_id: String,
    content_blake3: String,
    input_sha256: String,
    privacy_class: String,
}

#[derive(Debug, Serialize)]
struct ModelDto {
    registry_id: Uuid,
    model_id: String,
    version: String,
    model_sha256: String,
    vision_projector_sha256: String,
    content_sha256: String,
    serving_runtime: String,
    calibration_domain: String,
}

#[derive(Debug, Serialize)]
struct PromptDto {
    run_contract_version: String,
    output_contract_version: String,
    event_schema_version: String,
    template_id: String,
    prompt_sha256: String,
    schema_sha256: String,
    sampling_parameters: Value,
}

#[derive(Debug, Serialize)]
struct OutputDto {
    sha256: String,
    claims: Vec<ProposalClaimDto>,
}

#[derive(Debug, Serialize)]
struct ProposalClaimDto {
    subject_entity_id: Uuid,
    predicate: String,
    object_entity_id: Uuid,
    confidence_ppm: u32,
    alternatives: Vec<AlternativeDto>,
    evidence_region: EvidenceRegionDto,
    status: String,
}

#[derive(Debug, Serialize)]
struct AlternativeDto {
    object_entity_id: Uuid,
    confidence_ppm: u32,
}

#[derive(Debug, Serialize)]
struct EvidenceRegionDto {
    #[serde(rename = "x_min_ppm")]
    x_min: u32,
    #[serde(rename = "y_min_ppm")]
    y_min: u32,
    #[serde(rename = "x_max_ppm")]
    x_max: u32,
    #[serde(rename = "y_max_ppm")]
    y_max: u32,
}

#[derive(Debug, Serialize)]
pub(crate) struct SourceEvidenceDto {
    pub(crate) event_id: Uuid,
    pub(crate) reference_ordinal: u8,
    pub(crate) evidence_id: String,
    pub(crate) start_time_ns: Option<String>,
    pub(crate) end_time_ns: Option<String>,
    pub(crate) frame_start: Option<String>,
    pub(crate) frame_end: Option<String>,
    pub(crate) coordinate_frame: String,
    pub(crate) channel_or_topic: String,
    pub(crate) transcript_span: String,
    pub(crate) exact_mcap_available: bool,
    pub(crate) rerun_available: bool,
}

impl SourceEvidenceDto {
    #[expect(
        clippy::too_many_arguments,
        reason = "projection fields mirror the fixed Evidence envelope"
    )]
    pub(crate) fn from_stored(
        event_id: Uuid,
        reference_ordinal: u8,
        evidence_id: String,
        start_time_ns: Option<String>,
        end_time_ns: Option<String>,
        frame_start: Option<String>,
        frame_end: Option<String>,
        coordinate_frame: String,
        channel_or_topic: String,
        transcript_span: String,
        exact_mcap_available: bool,
        rerun_available: bool,
    ) -> Result<Self, ModelProposalDecodeError> {
        if !valid_printable_ascii(&coordinate_frame, 256)
            || !valid_printable_ascii(&channel_or_topic, 256)
            || !valid_printable_ascii(&transcript_span, 4096)
        {
            return Err(invalid());
        }
        Ok(Self {
            event_id,
            reference_ordinal,
            evidence_id,
            start_time_ns,
            end_time_ns,
            frame_start,
            frame_end,
            coordinate_frame,
            channel_or_topic,
            transcript_span,
            exact_mcap_available,
            rerun_available,
        })
    }
}

#[derive(Debug, Serialize)]
struct UsageDto {
    prompt_tokens: String,
    completion_tokens: String,
    media_units: String,
    latency_us: String,
    cost_microusd: String,
    cache_status: String,
}

#[derive(Debug, Serialize)]
struct PolicyDto {
    epoch: String,
    sha256: String,
}

pub(crate) fn decode_model_proposal(
    exact_event_wire: &[u8],
) -> Result<DecodedModelProposal, ModelProposalDecodeError> {
    let untrusted = EventEnvelope::decode(exact_event_wire).map_err(|_| invalid())?;
    if untrusted.event_type != MODEL_PROPOSAL_RUN_EVENT_TYPE
        || untrusted.schema_version != MODEL_PROPOSAL_RUN_SCHEMA_VERSION
        || untrusted
            .payload
            .as_ref()
            .map(|payload| payload.type_url.as_str())
            != Some(MODEL_PROPOSAL_RUN_TYPE_URL)
    {
        return Err(ModelProposalDecodeError::NotModelProposal);
    }
    let registrations = [model_proposal_run_schema_registration()];
    let admission = SchemaAdmission::new(&registrations).map_err(|_| invalid())?;
    let validated = admission.decode(exact_event_wire).map_err(|_| invalid())?;
    let event = validated.event();
    validate_event_shape(event)?;

    let payload = Struct::decode(event.payload.as_ref().ok_or_else(invalid)?.value.as_slice())
        .map_err(|_| invalid())?;
    let field = |name| string_field(&payload, name);
    let durable_disposition = field("disposition")?.to_owned();
    let batch: RawBatch =
        serde_json::from_str(field("proposal_batch_json")?).map_err(|_| invalid())?;
    validate_batch(&batch, event)?;

    let sampling_parameters = json_object(field("sampling_parameters_json")?)?;
    let safety_filters = json_object(field("safety_filters_json")?)?;
    let event_id = uuid_v7(&event.event_id)?;
    let source_actor_id = uuid_v7(&event.source_actor_id)?;
    let source_event_id = uuid_text_v7(&batch.source_event_id)?;
    let model_registry_id = uuid_text_v7(&batch.model_registry_id)?;
    let observed_at_ns = exact_ns(event.observed_at.as_ref().ok_or_else(invalid)?)?;
    let recorded_at_ns = exact_ns(event.recorded_at.as_ref().ok_or_else(invalid)?)?;
    let privacy_class = PrivacyClass::try_from(event.privacy_class)
        .map_err(|_| invalid())?
        .as_str_name()
        .to_owned();
    RetentionClass::try_from(event.retention_class).map_err(|_| invalid())?;

    let claims = project_claims(batch.claims)?;

    Ok(DecodedModelProposal {
        run: ModelRunDto {
            event_id,
            source_actor_id,
            observed_at_ns,
            recorded_at_ns,
            trace_id: lower_hex(&event.trace_id)?,
            content_blake3: lower_hex_32(&event.content_hash)?,
            input_sha256: batch.input_sha256,
            privacy_class,
        },
        durable_disposition,
        model: ModelDto {
            registry_id: model_registry_id,
            model_id: batch.model_id,
            version: batch.model_version,
            model_sha256: batch.model_sha256,
            vision_projector_sha256: batch.vision_projector_sha256,
            content_sha256: batch.model_content_sha256,
            serving_runtime: field("serving_runtime")?.to_owned(),
            calibration_domain: field("calibration_domain")?.to_owned(),
        },
        prompt: PromptDto {
            run_contract_version: field("contract_version")?.to_owned(),
            output_contract_version: batch.contract_version,
            event_schema_version: event.schema_version.clone(),
            template_id: field("prompt_template_id")?.to_owned(),
            prompt_sha256: batch.prompt_sha256,
            schema_sha256: batch.schema_sha256,
            sampling_parameters,
        },
        output: OutputDto {
            sha256: batch.output_sha256,
            claims,
        },
        source_event_id,
        evidence_reference_ordinal: batch.evidence_reference_ordinal,
        usage: UsageDto {
            prompt_tokens: field("prompt_tokens")?.to_owned(),
            completion_tokens: field("completion_tokens")?.to_owned(),
            media_units: field("media_units")?.to_owned(),
            latency_us: field("latency_us")?.to_owned(),
            cost_microusd: field("cost_microusd")?.to_owned(),
            cache_status: field("cache_status")?.to_owned(),
        },
        safety_filters,
        policy: PolicyDto {
            epoch: field("domain_policy_epoch")?.to_owned(),
            sha256: field("domain_policy_sha256")?.to_owned(),
        },
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBatch {
    contract_version: String,
    disposition: String,
    source_event_id: String,
    evidence_reference_ordinal: u8,
    model_registry_id: String,
    model_id: String,
    model_version: String,
    model_sha256: String,
    vision_projector_sha256: String,
    model_content_sha256: String,
    input_sha256: String,
    prompt_sha256: String,
    schema_sha256: String,
    output_sha256: String,
    claims: Vec<RawClaim>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawClaim {
    subject_entity_id: String,
    predicate: String,
    object_entity_id: String,
    confidence_ppm: u32,
    alternatives: Vec<RawAlternative>,
    evidence_region: RawEvidenceRegion,
    status: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAlternative {
    object_entity_id: String,
    confidence_ppm: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEvidenceRegion {
    #[serde(rename = "x_min_ppm")]
    x_min: u32,
    #[serde(rename = "y_min_ppm")]
    y_min: u32,
    #[serde(rename = "x_max_ppm")]
    x_max: u32,
    #[serde(rename = "y_max_ppm")]
    y_max: u32,
}

fn project_claims(
    claims: Vec<RawClaim>,
) -> Result<Vec<ProposalClaimDto>, ModelProposalDecodeError> {
    claims
        .into_iter()
        .map(|claim| {
            Ok(ProposalClaimDto {
                subject_entity_id: uuid_text_v7(&claim.subject_entity_id)?,
                predicate: claim.predicate,
                object_entity_id: uuid_text_v7(&claim.object_entity_id)?,
                confidence_ppm: claim.confidence_ppm,
                alternatives: claim
                    .alternatives
                    .into_iter()
                    .map(|alternative| {
                        Ok(AlternativeDto {
                            object_entity_id: uuid_text_v7(&alternative.object_entity_id)?,
                            confidence_ppm: alternative.confidence_ppm,
                        })
                    })
                    .collect::<Result<Vec<_>, ModelProposalDecodeError>>()?,
                evidence_region: EvidenceRegionDto {
                    x_min: claim.evidence_region.x_min,
                    y_min: claim.evidence_region.y_min,
                    x_max: claim.evidence_region.x_max,
                    y_max: claim.evidence_region.y_max,
                },
                status: claim.status,
            })
        })
        .collect()
}

fn validate_event_shape(event: &EventEnvelope) -> Result<(), ModelProposalDecodeError> {
    if !event.robot_id.is_empty()
        || !event.robot_boot_id.is_empty()
        || event.source_sequence.is_some()
        || event.causal_parent_ids.len() != 1
        || !event.evidence_refs.is_empty()
        || event.trace_id.len() != 16
        || event.content_hash.len() != 32
        || event.observed_at.is_none()
        || event.recorded_at.is_none()
    {
        return Err(invalid());
    }
    uuid_v7(&event.event_id)?;
    uuid_v7(&event.tenant_id)?;
    uuid_v7(&event.site_id)?;
    uuid_v7(&event.source_actor_id)?;
    uuid_v7(&event.causal_parent_ids[0])?;
    Ok(())
}

fn validate_batch(batch: &RawBatch, event: &EventEnvelope) -> Result<(), ModelProposalDecodeError> {
    if batch.contract_version != "engram.vlm-proposal-batch/v1"
        || batch.disposition != "PROPOSED_ONLY"
        || batch.claims.len() > 1
        || !valid_token(&batch.model_id, 256)
        || !valid_token(&batch.model_version, 256)
        || uuid_text_v7(&batch.source_event_id)?.as_bytes() != event.causal_parent_ids[0].as_slice()
        || !valid_digest(&batch.model_sha256)
        || !valid_digest(&batch.vision_projector_sha256)
        || !valid_digest(&batch.model_content_sha256)
        || !valid_digest(&batch.input_sha256)
        || !valid_digest(&batch.prompt_sha256)
        || !valid_digest(&batch.schema_sha256)
        || !valid_digest(&batch.output_sha256)
        || artifact_set_digest(&batch.model_sha256, &batch.vision_projector_sha256)?
            != batch.model_content_sha256
        || output_digest(&batch.claims)? != batch.output_sha256
    {
        return Err(invalid());
    }
    uuid_text_v7(&batch.model_registry_id)?;
    for claim in &batch.claims {
        let subject = uuid_text_v7(&claim.subject_entity_id)?;
        let object = uuid_text_v7(&claim.object_entity_id)?;
        if claim.status != "PROPOSED"
            || subject == object
            || !valid_token(&claim.predicate, 256)
            || claim.confidence_ppm > 1_000_000
            || !claim.alternatives.is_empty()
            || claim.evidence_region.x_min != 0
            || claim.evidence_region.y_min != 0
            || claim.evidence_region.x_max != 1_000_000
            || claim.evidence_region.y_max != 1_000_000
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn artifact_set_digest(
    model_sha256: &str,
    projector_sha256: &str,
) -> Result<String, ModelProposalDecodeError> {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-artifact-set/v1\0");
    hasher.update(digest_bytes(model_sha256)?);
    hasher.update(digest_bytes(projector_sha256)?);
    lower_hex(&hasher.finalize())
}

fn output_digest(claims: &[RawClaim]) -> Result<String, ModelProposalDecodeError> {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-output/v1\0");
    hasher.update(
        u64::try_from(claims.len())
            .map_err(|_| invalid())?
            .to_be_bytes(),
    );
    for claim in claims {
        hasher.update(uuid_text_v7(&claim.subject_entity_id)?.as_bytes());
        hasher.update(
            u64::try_from(claim.predicate.len())
                .map_err(|_| invalid())?
                .to_be_bytes(),
        );
        hasher.update(claim.predicate.as_bytes());
        hasher.update(uuid_text_v7(&claim.object_entity_id)?.as_bytes());
        hasher.update(claim.confidence_ppm.to_be_bytes());
        hasher.update(
            u64::try_from(claim.alternatives.len())
                .map_err(|_| invalid())?
                .to_be_bytes(),
        );
        for alternative in &claim.alternatives {
            hasher.update(uuid_text_v7(&alternative.object_entity_id)?.as_bytes());
            hasher.update(alternative.confidence_ppm.to_be_bytes());
        }
        for coordinate in [
            claim.evidence_region.x_min,
            claim.evidence_region.y_min,
            claim.evidence_region.x_max,
            claim.evidence_region.y_max,
        ] {
            hasher.update(coordinate.to_be_bytes());
        }
    }
    lower_hex(&hasher.finalize())
}

fn digest_bytes(value: &str) -> Result<[u8; 32], ModelProposalDecodeError> {
    if !valid_digest(value) {
        return Err(invalid());
    }
    let mut bytes = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = std::str::from_utf8(chunk).map_err(|_| invalid())?;
        bytes[index] = u8::from_str_radix(text, 16).map_err(|_| invalid())?;
    }
    Ok(bytes)
}

fn string_field<'a>(payload: &'a Struct, name: &str) -> Result<&'a str, ModelProposalDecodeError> {
    payload
        .fields
        .get(name)
        .and_then(|value| value.kind.as_ref())
        .and_then(|kind| match kind {
            Kind::StringValue(value) => Some(value.as_str()),
            _ => None,
        })
        .ok_or_else(invalid)
}

fn json_object(value: &str) -> Result<Value, ModelProposalDecodeError> {
    let value: Value = serde_json::from_str(value).map_err(|_| invalid())?;
    matches!(&value, Value::Object(object) if object.len() <= 256)
        .then_some(value)
        .ok_or_else(invalid)
}

fn uuid_text_v7(value: &str) -> Result<Uuid, ModelProposalDecodeError> {
    let uuid = Uuid::parse_str(value).map_err(|_| invalid())?;
    (uuid.get_version_num() == 7)
        .then_some(uuid)
        .ok_or_else(invalid)
}

fn uuid_v7(value: &[u8]) -> Result<Uuid, ModelProposalDecodeError> {
    let uuid = Uuid::from_slice(value).map_err(|_| invalid())?;
    (uuid.get_version_num() == 7)
        .then_some(uuid)
        .ok_or_else(invalid)
}

fn exact_ns(timestamp: &prost_types::Timestamp) -> Result<String, ModelProposalDecodeError> {
    if !(0..=999_999_999).contains(&timestamp.nanos) {
        return Err(invalid());
    }
    Ok((i128::from(timestamp.seconds) * 1_000_000_000 + i128::from(timestamp.nanos)).to_string())
}

fn valid_token(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
        && value.as_bytes().first() != Some(&b' ')
        && value.as_bytes().last() != Some(&b' ')
}

fn valid_printable_ascii(value: &str, maximum: usize) -> bool {
    value.len() <= maximum && value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn lower_hex_32(value: &[u8]) -> Result<String, ModelProposalDecodeError> {
    (value.len() == 32)
        .then(|| lower_hex(value))
        .transpose()?
        .ok_or_else(invalid)
}

fn lower_hex(value: &[u8]) -> Result<String, ModelProposalDecodeError> {
    use std::fmt::Write as _;

    let mut output = String::with_capacity(value.len() * 2);
    for byte in value {
        write!(&mut output, "{byte:02x}").map_err(|_| invalid())?;
    }
    Ok(output)
}

const fn invalid() -> ModelProposalDecodeError {
    ModelProposalDecodeError::InvalidStoredState
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use engram_core::proto::{EventEnvelope, HybridLogicalClock, PrivacyClass, RetentionClass};
    use prost::Message as _;
    use prost_types::{value::Kind, Any, Struct, Timestamp, Value as ProtoValue};
    use serde_json::Value;

    use super::{decode_model_proposal, ModelProposalDecodeError, SourceEvidenceDto};

    const RECORDED_BATCH: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/model/smolvlm-red-mug-proposal.json"
    ));

    #[test]
    fn exact_model_run_decodes_trace_output_and_truth_boundary_inputs() {
        let decoded = decode_model_proposal(&model_run_event()).expect("valid model run");

        assert_eq!(
            decoded.run.event_id.to_string(),
            "019c8f20-0000-7000-8000-000000000021"
        );
        assert_eq!(decoded.durable_disposition, "PROPOSED");
        assert_eq!(decoded.model.model_id, "smolvlm-local");
        assert_eq!(decoded.prompt.template_id, "vlm-claim-proposals-v1");
        assert_eq!(decoded.output.claims.len(), 1);
        assert_eq!(decoded.output.claims[0].status, "PROPOSED");
        assert_eq!(decoded.output.claims[0].confidence_ppm, 1);
        assert!(decoded.output.claims[0].alternatives.is_empty());
        assert_eq!(
            decoded.source_event_id().to_string(),
            "019c8f20-0000-7000-8000-000000000020"
        );
        assert_eq!(decoded.evidence_reference_ordinal(), 0);
        assert_eq!(decoded.usage.latency_us, "125000");

        let envelope = decoded.into_envelope(
            "engram.local-memory-inspector-capability/v1",
            source_evidence(),
        );
        let value = serde_json::to_value(envelope).expect("serializable envelope");
        assert_eq!(value["truth_boundary"]["model_output_kind"], "PROPOSAL");
        assert_eq!(value["truth_boundary"]["belief_status"], "NOT_A_BELIEF");
        assert_eq!(
            value["truth_boundary"]["direct_belief_materialization_allowed"],
            false
        );
        assert_eq!(
            value["truth_boundary"]["claim_materialization"],
            "PROPOSED_CLAIM_MATERIALIZATION_NOT_VERIFIED"
        );
        assert_eq!(value["run"]["content_blake3"], "55".repeat(32));
        assert!(value["run"].get("content_sha256").is_none());
        assert_eq!(
            value["model"]["content_sha256"],
            "639bc0add778b4e962c208683ef890347c46340687b2dcae8076aaebdb878e1d"
        );
        assert_eq!(
            value["output"]["sha256"],
            "26d7235e1f1ca4d25decb01538b44d5f808a6a482c0d047ff42fa487fff2050f"
        );
        assert_eq!(value["evidence"]["exact_mcap_available"], true);
        assert_eq!(value["output"]["claims"][0]["status"], "PROPOSED");
    }

    #[test]
    fn proposed_model_run_with_empty_output_is_legal_and_reports_no_candidate_claims() {
        let mut batch: Value = serde_json::from_slice(RECORDED_BATCH).expect("batch fixture");
        batch["claims"] = Value::Array(Vec::new());
        batch["output_sha256"] = Value::String(
            "9d47c499fb94a94e2ec0f60db2d46f5658aee26f2079711fbd65149a002c8d09".to_owned(),
        );

        let decoded = decode_model_proposal(&model_run_event_with_batch(&batch))
            .expect("empty model output is legal");
        let value = serde_json::to_value(decoded.into_envelope(
            "engram.local-memory-inspector-capability/v1",
            source_evidence(),
        ))
        .expect("serializable envelope");

        assert!(value["output"]["claims"]
            .as_array()
            .expect("claims array")
            .is_empty());
        assert_eq!(
            value["truth_boundary"]["claim_materialization"],
            "NO_CANDIDATE_CLAIMS"
        );
    }

    #[test]
    fn quarantined_model_run_reports_no_claim_even_when_output_contains_candidates() {
        let batch: Value = serde_json::from_slice(RECORDED_BATCH).expect("batch fixture");
        let decoded = decode_model_proposal(&model_run_event_with_disposition(
            &batch,
            "QUARANTINED_CALIBRATION_DOMAIN",
        ))
        .expect("quarantined model run");
        let value = serde_json::to_value(decoded.into_envelope(
            "engram.local-memory-inspector-capability/v1",
            source_evidence(),
        ))
        .expect("serializable envelope");

        assert_eq!(
            value["durable_disposition"],
            "QUARANTINED_CALIBRATION_DOMAIN"
        );
        assert_eq!(value["output"]["claims"].as_array().unwrap().len(), 1);
        assert_eq!(
            value["truth_boundary"]["claim_materialization"],
            "QUARANTINED_NO_CLAIM"
        );
    }

    #[test]
    fn stored_model_run_with_mismatched_output_digest_fails_closed() {
        let mut batch: Value = serde_json::from_slice(RECORDED_BATCH).expect("batch fixture");
        batch["output_sha256"] = Value::String("00".repeat(32));

        assert_eq!(
            decode_model_proposal(&model_run_event_with_batch(&batch))
                .expect_err("mismatched output digest must fail closed"),
            ModelProposalDecodeError::InvalidStoredState
        );
    }

    #[test]
    fn stored_model_run_receipts_with_257_properties_fail_closed() {
        let batch: Value = serde_json::from_slice(RECORDED_BATCH).expect("batch fixture");
        let oversized = oversized_json_object(257);
        let normal_sampling = r#"{"temperature":0}"#;
        let normal_safety = r#"{"enabled":true}"#;

        for field in ["sampling_parameters_json", "safety_filters_json"] {
            let (sampling_parameters, safety_filters) = if field == "sampling_parameters_json" {
                (oversized.as_str(), normal_safety)
            } else {
                (normal_sampling, oversized.as_str())
            };
            assert!(
                matches!(
                    decode_model_proposal(&model_run_event_with_receipts(
                        &batch,
                        sampling_parameters,
                        safety_filters,
                    )),
                    Err(ModelProposalDecodeError::InvalidStoredState)
                ),
                "{field} must be bounded by property count"
            );
        }
    }

    fn model_run_event() -> Vec<u8> {
        let batch: Value = serde_json::from_slice(RECORDED_BATCH).expect("batch fixture");
        model_run_event_with_batch(&batch)
    }

    fn model_run_event_with_batch(batch: &Value) -> Vec<u8> {
        model_run_event_with_disposition(batch, "PROPOSED")
    }

    fn model_run_event_with_disposition(batch: &Value, disposition: &str) -> Vec<u8> {
        model_run_event_with_receipts_and_disposition(
            batch,
            disposition,
            r#"{"temperature":0}"#,
            r#"{"enabled":true}"#,
        )
    }

    fn model_run_event_with_receipts(
        batch: &Value,
        sampling_parameters: &str,
        safety_filters: &str,
    ) -> Vec<u8> {
        model_run_event_with_receipts_and_disposition(
            batch,
            "PROPOSED",
            sampling_parameters,
            safety_filters,
        )
    }

    fn model_run_event_with_receipts_and_disposition(
        batch: &Value,
        disposition: &str,
        sampling_parameters: &str,
        safety_filters: &str,
    ) -> Vec<u8> {
        let payload = Struct {
            fields: BTreeMap::from([
                string_value("contract_version", "engram.model-proposal-run/v1"),
                string_value(
                    "proposal_batch_json",
                    &serde_json::to_string(&batch).expect("batch JSON"),
                ),
                string_value("calibration_domain", "visual-relation-demo"),
                string_value("domain_policy_epoch", "1"),
                string_value(
                    "domain_policy_sha256",
                    "a3138468c29488980e99a19cd74172cad11d499cb857dbc0170d1839dce38ee0",
                ),
                string_value("serving_runtime", "llama.cpp-b10567"),
                string_value("prompt_template_id", "vlm-claim-proposals-v1"),
                string_value("sampling_parameters_json", sampling_parameters),
                string_value("latency_us", "125000"),
                string_value("cost_microusd", "0"),
                string_value("prompt_tokens", "128"),
                string_value("completion_tokens", "32"),
                string_value("media_units", "1"),
                string_value("cache_status", "MISS"),
                string_value("safety_filters_json", safety_filters),
                string_value("disposition", disposition),
            ]),
        };
        EventEnvelope {
            event_id: uuid("019c8f20-0000-7000-8000-000000000021"),
            tenant_id: uuid("019c8f20-0000-7000-8000-000000000030"),
            site_id: uuid("019c8f20-0000-7000-8000-000000000031"),
            source_actor_id: uuid("019c8f20-0000-7000-8000-000000000032"),
            robot_id: vec![],
            robot_boot_id: vec![],
            source_sequence: None,
            observed_at: Some(Timestamp {
                seconds: 1_787_321_600,
                nanos: 123_000_000,
            }),
            recorded_at: Some(Timestamp {
                seconds: 1_787_321_601,
                nanos: 456_000_000,
            }),
            clock_uncertainty_ms: 0,
            hlc: Some(HybridLogicalClock {
                physical_time_ms: 1_787_321_600_123,
                logical_counter: 0,
                node_id: b"model-proposer".to_vec(),
                source_clock_uncertainty_ms: 0,
            }),
            event_type: "engram.model.proposal.recorded".to_owned(),
            schema_version: "draft-0001".to_owned(),
            payload: Some(Any {
                type_url: "type.googleapis.com/google.protobuf.Struct".to_owned(),
                value: payload.encode_to_vec(),
            }),
            causal_parent_ids: vec![uuid("019c8f20-0000-7000-8000-000000000020")],
            evidence_refs: vec![],
            trace_id: vec![0x44; 16],
            content_hash: vec![0x55; 32],
            signature: None,
            privacy_class: PrivacyClass::SiteInternal as i32,
            retention_class: RetentionClass::AuditRequired as i32,
        }
        .encode_to_vec()
    }

    fn oversized_json_object(properties: usize) -> String {
        let mut object = serde_json::Map::new();
        for index in 0..properties {
            object.insert(format!("key{index}"), Value::Bool(true));
        }
        serde_json::to_string(&Value::Object(object)).expect("oversized JSON object")
    }

    fn source_evidence() -> SourceEvidenceDto {
        SourceEvidenceDto {
            event_id: uuid::Uuid::parse_str("019c8f20-0000-7000-8000-000000000020")
                .expect("source Event ID"),
            reference_ordinal: 0,
            evidence_id: "019c8f20-0000-7000-8000-000000000040".to_owned(),
            start_time_ns: Some("1787321600000000000".to_owned()),
            end_time_ns: Some("1787321601000000000".to_owned()),
            frame_start: Some("0".to_owned()),
            frame_end: Some("29".to_owned()),
            coordinate_frame: "camera_optical".to_owned(),
            channel_or_topic: "/camera/rgb".to_owned(),
            transcript_span: String::new(),
            exact_mcap_available: true,
            rerun_available: true,
        }
    }

    fn string_value(key: &str, value: &str) -> (String, ProtoValue) {
        (
            key.to_owned(),
            ProtoValue {
                kind: Some(Kind::StringValue(value.to_owned())),
            },
        )
    }

    fn uuid(value: &str) -> Vec<u8> {
        uuid::Uuid::parse_str(value)
            .expect("UUID")
            .as_bytes()
            .to_vec()
    }
}
