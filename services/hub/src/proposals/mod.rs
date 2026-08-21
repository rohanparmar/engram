//! Translation from a constrained VLM response into immutable model Claims.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as _};

use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints, ModelId,
    ModelProvenance, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, Sha256Digest, StructuredValue, WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use prost_types::{value::Kind, ListValue, Struct, Value};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

const CONTRACT_VERSION: &str = "engram.vlm-proposal-batch/v1";
const DISPOSITION: &str = "PROPOSED_ONLY";
const MAX_BATCH_BYTES: usize = 1024 * 1024;
const MAX_CLAIMS: usize = 1;
const MAX_ALLOWED_ENTITIES: usize = 64;
const MAX_ALLOWED_PREDICATES: usize = 32;

/// Trusted request dimensions that an untrusted model batch cannot broaden.
#[derive(Clone, Eq, PartialEq)]
pub struct ProposalRequestContract {
    source_event_id: EventId,
    evidence_reference_ordinal: u8,
    schema_sha256: Sha256Digest,
    allowed_entities: BTreeSet<EntityId>,
    allowed_predicates: BTreeSet<Predicate>,
    expected_model_run: ExpectedModelRun,
}

/// Trusted model-run identity supplied by the local orchestration boundary.
#[derive(Clone, Eq, PartialEq)]
pub struct ExpectedModelRun {
    model_registry_id: ModelId,
    model_name: String,
    model_version: ProposerVersion,
    model_sha256: Sha256Digest,
    vision_projector_sha256: Sha256Digest,
    input_sha256: Sha256Digest,
    prompt_sha256: Sha256Digest,
}

/// Trusted scope and world-valid time applied to one proposal batch.
#[derive(Clone, Eq, PartialEq)]
pub struct ProposalIngestContext {
    tenant_id: ScopeId,
    site_id: SiteId,
    actor_id: ActorId,
    purpose: ScopeValue,
    privacy: PrivacyClass,
    valid_time: WorldValidInterval,
    request_contract: ProposalRequestContract,
}

impl ProposalIngestContext {
    #[must_use]
    pub const fn new(
        tenant_id: ScopeId,
        site_id: SiteId,
        actor_id: ActorId,
        purpose: ScopeValue,
        privacy: PrivacyClass,
        valid_time: WorldValidInterval,
        request_contract: ProposalRequestContract,
    ) -> Self {
        Self {
            tenant_id,
            site_id,
            actor_id,
            purpose,
            privacy,
            valid_time,
            request_contract,
        }
    }
}

/// Stable, value-free failure at the proposal-ingestion boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalIngestError {
    InvalidBatch,
}

impl Display for ProposalIngestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("VLM proposal batch is invalid")
    }
}

impl Error for ProposalIngestError {}

impl ProposalRequestContract {
    /// Binds model output to the exact admitted Evidence request and allowlists.
    ///
    /// These values must come from trusted request construction, never from the
    /// proposal batch being checked.
    ///
    /// # Errors
    ///
    /// Rejects empty, duplicate, or over-budget Entity and predicate allowlists.
    pub fn new(
        source_event_id: EventId,
        evidence_reference_ordinal: u8,
        schema_sha256: Sha256Digest,
        entities: Vec<EntityId>,
        predicates: Vec<Predicate>,
        expected_model_run: ExpectedModelRun,
    ) -> Result<Self, ProposalIngestError> {
        let entity_count = entities.len();
        let allowed_entities: BTreeSet<_> = entities.into_iter().collect();
        let predicate_count = predicates.len();
        let allowed_predicates: BTreeSet<_> = predicates.into_iter().collect();
        if !(2..=MAX_ALLOWED_ENTITIES).contains(&entity_count)
            || allowed_entities.len() != entity_count
            || !(1..=MAX_ALLOWED_PREDICATES).contains(&predicate_count)
            || allowed_predicates.len() != predicate_count
        {
            return Err(ProposalIngestError::InvalidBatch);
        }
        Ok(Self {
            source_event_id,
            evidence_reference_ordinal,
            schema_sha256,
            allowed_entities,
            allowed_predicates,
            expected_model_run,
        })
    }
}

impl ExpectedModelRun {
    /// Retains the exact authenticated model, artifacts, input, and prompt.
    ///
    /// # Errors
    ///
    /// Rejects a non-graphic or over-budget local model name.
    #[allow(
        clippy::too_many_arguments,
        reason = "each independent model-run provenance axis is explicit"
    )]
    pub fn new(
        model_registry_id: ModelId,
        model_name: String,
        model_version: ProposerVersion,
        model_sha256: Sha256Digest,
        vision_projector_sha256: Sha256Digest,
        input_sha256: Sha256Digest,
        prompt_sha256: Sha256Digest,
    ) -> Result<Self, ProposalIngestError> {
        if !valid_token(&model_name, 256) {
            return Err(ProposalIngestError::InvalidBatch);
        }
        Ok(Self {
            model_registry_id,
            model_name,
            model_version,
            model_sha256,
            vision_projector_sha256,
            input_sha256,
            prompt_sha256,
        })
    }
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
    evidence_region: RawRegion,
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
struct RawRegion {
    #[serde(rename = "x_min_ppm")]
    x_min: u32,
    #[serde(rename = "y_min_ppm")]
    y_min: u32,
    #[serde(rename = "x_max_ppm")]
    x_max: u32,
    #[serde(rename = "y_max_ppm")]
    y_max: u32,
}

/// Converts one exact constrained-model receipt into canonical append content.
///
/// The caller still owns authentication and durable append. This seam never
/// creates a Belief or authority receipt.
///
/// # Errors
///
/// Rejects malformed, oversized, non-proposal, inconsistent-provenance, or
/// semantically invalid model output.
#[allow(
    clippy::too_many_lines,
    reason = "one trust-boundary pass validates and translates every proposal field"
)]
pub fn prepare_proposal_batch(
    context: &ProposalIngestContext,
    input: &[u8],
) -> Result<Vec<NewClaim>, ProposalIngestError> {
    if input.is_empty() || input.len() > MAX_BATCH_BYTES {
        return Err(ProposalIngestError::InvalidBatch);
    }
    let batch: RawBatch =
        serde_json::from_slice(input).map_err(|_| ProposalIngestError::InvalidBatch)?;
    if batch.contract_version != CONTRACT_VERSION
        || batch.disposition != DISPOSITION
        || batch.claims.len() > MAX_CLAIMS
        || !valid_token(&batch.model_id, 256)
    {
        return Err(ProposalIngestError::InvalidBatch);
    }

    let source_event_id = event_id(&batch.source_event_id)?;
    let model_id = model_id(&batch.model_registry_id)?;
    let model_version = ProposerVersion::new(batch.model_version.clone())
        .map_err(|_| ProposalIngestError::InvalidBatch)?;
    let model_sha256 = digest(&batch.model_sha256)?;
    let vision_projector_sha256 = digest(&batch.vision_projector_sha256)?;
    let model_content_sha256 = digest(&batch.model_content_sha256)?;
    let input_sha256 = digest(&batch.input_sha256)?;
    let prompt_sha256 = digest(&batch.prompt_sha256)?;
    let schema_sha256 = digest(&batch.schema_sha256)?;
    let output_sha256 = digest(&batch.output_sha256)?;
    let expected = &context.request_contract.expected_model_run;
    if source_event_id != context.request_contract.source_event_id
        || batch.evidence_reference_ordinal != context.request_contract.evidence_reference_ordinal
        || Sha256Digest::from_bytes(schema_sha256) != context.request_contract.schema_sha256
        || model_id != expected.model_registry_id
        || batch.model_id != expected.model_name
        || model_version != expected.model_version
        || Sha256Digest::from_bytes(model_sha256) != expected.model_sha256
        || Sha256Digest::from_bytes(vision_projector_sha256) != expected.vision_projector_sha256
        || Sha256Digest::from_bytes(input_sha256) != expected.input_sha256
        || Sha256Digest::from_bytes(prompt_sha256) != expected.prompt_sha256
        || model_content_sha256 != model_artifact_set_digest(model_sha256, vision_projector_sha256)
        || output_sha256 != model_output_digest(&batch.claims)?
    {
        return Err(ProposalIngestError::InvalidBatch);
    }
    let model_provenance = ModelProvenance::new(
        model_id,
        model_version.clone(),
        Sha256Digest::from_bytes(model_content_sha256),
        Sha256Digest::from_bytes(input_sha256),
        Sha256Digest::from_bytes(prompt_sha256),
    );
    let claim_scope = ClaimScope::new(
        context.site_id,
        ScopeDimensions::new(context.tenant_id, None, None, None, None, None),
        context.purpose.clone(),
        None,
        vec![],
        context.privacy,
    )
    .map_err(|_| ProposalIngestError::InvalidBatch)?;

    let mut propositions = BTreeSet::new();
    batch
        .claims
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            if raw.status != "PROPOSED"
                || raw.confidence_ppm > 1_000_000
                || !raw.alternatives.is_empty()
                || raw.evidence_region.x_min != 0
                || raw.evidence_region.y_min != 0
                || raw.evidence_region.x_max != 1_000_000
                || raw.evidence_region.y_max != 1_000_000
            {
                return Err(ProposalIngestError::InvalidBatch);
            }
            let subject = entity_id(&raw.subject_entity_id)?;
            let object = entity_id(&raw.object_entity_id)?;
            let predicate = Predicate::new(raw.predicate.clone())
                .map_err(|_| ProposalIngestError::InvalidBatch)?;
            if subject == object
                || !context.request_contract.allowed_entities.contains(&subject)
                || !context.request_contract.allowed_entities.contains(&object)
                || !context
                    .request_contract
                    .allowed_predicates
                    .contains(&predicate)
                || !propositions.insert((subject, raw.predicate.clone(), object))
            {
                return Err(ProposalIngestError::InvalidBatch);
            }
            let claim_id = derived_claim_id(
                source_event_id,
                batch.evidence_reference_ordinal,
                model_id,
                &batch.model_id,
                &model_version,
                input_sha256,
                model_content_sha256,
                prompt_sha256,
                schema_sha256,
                output_sha256,
                index,
                subject,
                &raw.predicate,
                object,
            )?;
            let metadata = proposal_metadata(
                &batch,
                raw,
                model_sha256,
                vision_projector_sha256,
                schema_sha256,
                output_sha256,
            )?;
            NewClaim::new(
                claim_id,
                ClaimProposition::new(subject, predicate, ScalarValue::Entity(object), None),
                context.valid_time,
                ClaimProvenance::new(
                    source_event_id,
                    context.actor_id,
                    Proposer::Model(model_provenance.clone()),
                ),
                claim_scope.clone(),
                EmbodimentConstraints::new(vec![])
                    .map_err(|_| ProposalIngestError::InvalidBatch)?,
                None,
                Probability::new(f64::from(raw.confidence_ppm) / 1_000_000.0)
                    .map_err(|_| ProposalIngestError::InvalidBatch)?,
                ClaimStatus::Proposed,
                metadata,
            )
            .map_err(|_| ProposalIngestError::InvalidBatch)
        })
        .collect()
}

fn proposal_metadata(
    batch: &RawBatch,
    claim: &RawClaim,
    model_sha256: [u8; 32],
    vision_projector_sha256: [u8; 32],
    schema_sha256: [u8; 32],
    output_sha256: [u8; 32],
) -> Result<StructuredValue, ProposalIngestError> {
    let region = Struct {
        fields: BTreeMap::from([
            ("x_min_ppm".to_owned(), number(claim.evidence_region.x_min)),
            ("y_min_ppm".to_owned(), number(claim.evidence_region.y_min)),
            ("x_max_ppm".to_owned(), number(claim.evidence_region.x_max)),
            ("y_max_ppm".to_owned(), number(claim.evidence_region.y_max)),
        ]),
    };
    let alternatives = claim
        .alternatives
        .iter()
        .map(|alternative| Value {
            kind: Some(Kind::StructValue(Struct {
                fields: BTreeMap::from([
                    (
                        "object_entity_id".to_owned(),
                        string(alternative.object_entity_id.clone()),
                    ),
                    (
                        "confidence_ppm".to_owned(),
                        number(alternative.confidence_ppm),
                    ),
                ]),
            })),
        })
        .collect();
    StructuredValue::new(Struct {
        fields: BTreeMap::from([
            (
                "contract_version".to_owned(),
                string(batch.contract_version.clone()),
            ),
            ("model_id".to_owned(), string(batch.model_id.clone())),
            ("model_sha256".to_owned(), string(hex(model_sha256))),
            (
                "vision_projector_sha256".to_owned(),
                string(hex(vision_projector_sha256)),
            ),
            ("schema_sha256".to_owned(), string(hex(schema_sha256))),
            ("output_sha256".to_owned(), string(hex(output_sha256))),
            (
                "evidence_reference_ordinal".to_owned(),
                number(u32::from(batch.evidence_reference_ordinal)),
            ),
            (
                "evidence_region".to_owned(),
                Value {
                    kind: Some(Kind::StructValue(region)),
                },
            ),
            (
                "alternatives".to_owned(),
                Value {
                    kind: Some(Kind::ListValue(ListValue {
                        values: alternatives,
                    })),
                },
            ),
        ]),
    })
    .map_err(|_| ProposalIngestError::InvalidBatch)
}

#[allow(
    clippy::too_many_arguments,
    reason = "the deterministic identity explicitly binds each proposition and provenance input"
)]
fn derived_claim_id(
    source_event_id: EventId,
    evidence_reference_ordinal: u8,
    model_registry_id: ModelId,
    model_name: &str,
    model_version: &ProposerVersion,
    input_sha256: [u8; 32],
    model_content_sha256: [u8; 32],
    prompt_sha256: [u8; 32],
    schema_sha256: [u8; 32],
    output_sha256: [u8; 32],
    index: usize,
    subject: EntityId,
    predicate: &str,
    object: EntityId,
) -> Result<ClaimId, ProposalIngestError> {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-claim-id/v1\0");
    hasher.update(source_event_id.as_bytes());
    hasher.update([evidence_reference_ordinal]);
    hasher.update(model_registry_id.as_bytes());
    update_token(&mut hasher, model_name)?;
    update_token(&mut hasher, model_version.as_str())?;
    hasher.update(input_sha256);
    hasher.update(model_content_sha256);
    hasher.update(prompt_sha256);
    hasher.update(schema_sha256);
    hasher.update(output_sha256);
    hasher.update(
        u64::try_from(index)
            .map_err(|_| ProposalIngestError::InvalidBatch)?
            .to_be_bytes(),
    );
    hasher.update(subject.as_bytes());
    hasher.update(predicate.as_bytes());
    hasher.update(object.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes[..6].copy_from_slice(&source_event_id.as_bytes()[..6]);
    bytes[6] = 0x70 | (digest[0] & 0x0f);
    bytes[7] = digest[1];
    bytes[8] = 0x80 | (digest[2] & 0x3f);
    bytes[9..].copy_from_slice(&digest[3..10]);
    ClaimId::from_bytes(bytes).map_err(|_| ProposalIngestError::InvalidBatch)
}

fn update_token(hasher: &mut Sha256, value: &str) -> Result<(), ProposalIngestError> {
    hasher.update(
        u64::try_from(value.len())
            .map_err(|_| ProposalIngestError::InvalidBatch)?
            .to_be_bytes(),
    );
    hasher.update(value.as_bytes());
    Ok(())
}

fn model_artifact_set_digest(model: [u8; 32], projector: [u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-artifact-set/v1\0");
    hasher.update(model);
    hasher.update(projector);
    hasher.finalize().into()
}

fn model_output_digest(claims: &[RawClaim]) -> Result<[u8; 32], ProposalIngestError> {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-output/v1\0");
    hasher.update(
        u64::try_from(claims.len())
            .map_err(|_| ProposalIngestError::InvalidBatch)?
            .to_be_bytes(),
    );
    for claim in claims {
        hasher.update(parse_uuid(&claim.subject_entity_id)?);
        update_token(&mut hasher, &claim.predicate)?;
        hasher.update(parse_uuid(&claim.object_entity_id)?);
        hasher.update(claim.confidence_ppm.to_be_bytes());
        hasher.update(
            u64::try_from(claim.alternatives.len())
                .map_err(|_| ProposalIngestError::InvalidBatch)?
                .to_be_bytes(),
        );
        for alternative in &claim.alternatives {
            hasher.update(parse_uuid(&alternative.object_entity_id)?);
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
    Ok(hasher.finalize().into())
}

fn digest(value: &str) -> Result<[u8; 32], ProposalIngestError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    {
        return Err(ProposalIngestError::InvalidBatch);
    }
    let mut output = [0_u8; 32];
    for (index, chunk) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = std::str::from_utf8(chunk).map_err(|_| ProposalIngestError::InvalidBatch)?;
        output[index] =
            u8::from_str_radix(text, 16).map_err(|_| ProposalIngestError::InvalidBatch)?;
    }
    Ok(output)
}

fn parse_uuid(value: &str) -> Result<[u8; 16], ProposalIngestError> {
    Uuid::parse_str(value)
        .map(|value| *value.as_bytes())
        .map_err(|_| ProposalIngestError::InvalidBatch)
}

fn event_id(value: &str) -> Result<EventId, ProposalIngestError> {
    EventId::from_bytes(parse_uuid(value)?).map_err(|_| ProposalIngestError::InvalidBatch)
}

fn model_id(value: &str) -> Result<ModelId, ProposalIngestError> {
    ModelId::from_bytes(parse_uuid(value)?).map_err(|_| ProposalIngestError::InvalidBatch)
}

fn entity_id(value: &str) -> Result<EntityId, ProposalIngestError> {
    EntityId::from_bytes(parse_uuid(value)?).map_err(|_| ProposalIngestError::InvalidBatch)
}

fn valid_token(value: &str, maximum: usize) -> bool {
    !value.is_empty() && value.len() <= maximum && value.as_bytes().iter().all(u8::is_ascii_graphic)
}

fn string(value: String) -> Value {
    Value {
        kind: Some(Kind::StringValue(value)),
    }
}

fn number(value: u32) -> Value {
    Value {
        kind: Some(Kind::NumberValue(f64::from(value))),
    }
}

fn hex(bytes: [u8; 32]) -> String {
    let mut output = String::with_capacity(64);
    for byte in bytes {
        write!(output, "{byte:02x}").expect("writing to String cannot fail");
    }
    output
}
