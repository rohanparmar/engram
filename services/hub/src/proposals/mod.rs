//! Translation from a constrained VLM response into immutable model Claims.

mod postgres;

pub use postgres::{
    ProposalAppendReceipt, ProposalAppendStatus, ProposalStore, ProposalStoreError,
};

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as _};

use engram_core::claim::{
    ClaimProposition, ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints, ModelId,
    ModelProvenance, NewClaim, Predicate, PrivacyClass, Proposer, ProposerVersion, ScalarValue,
    ScopeDimensions, ScopeId, Sha256Digest, StructuredValue, WorldValidInterval,
};
use engram_core::claim_edge::{
    EdgeId, EdgeProvenance, EdgeScope, EventEvidenceReferenceKey, EvidenceRelationKind,
    NewClaimEvidenceRelation,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::event::{model_proposal_run_schema_registration, SchemaAdmission};
use engram_core::proto::PrivacyClass as ProtoPrivacyClass;
use prost::Message;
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
const MAX_CALIBRATION_DOMAINS: usize = 32;
const MODEL_RUN_CONTRACT_VERSION: &str = "engram.model-proposal-run/v1";
const DOMAIN_POLICY_PROFILE: &str = "engram.model-proposal-domain-policy/v1";
const DOMAIN_POLICY_STATUS: &str = "draft-candidate-not-approved";
const MAX_DOMAIN_POLICY_BYTES: usize = 64 * 1024;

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

/// Trusted model calibration and Evidence-privacy boundary.
#[derive(Clone, Eq, PartialEq)]
pub struct ProposalDomainPolicy {
    exact_bytes: Box<[u8]>,
    sha256: [u8; 32],
    policy_epoch: u64,
    calibration_domains: BTreeSet<String>,
    privacy_classes: Vec<PrivacyClass>,
}

/// Durable disposition derived from trusted policy, never from model output alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProposalRunDisposition {
    Proposed,
    QuarantinedCalibrationDomain,
    QuarantinedPrivacyDomain,
}

impl ProposalRunDisposition {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "PROPOSED",
            Self::QuarantinedCalibrationDomain => "QUARANTINED_CALIBRATION_DOMAIN",
            Self::QuarantinedPrivacyDomain => "QUARANTINED_PRIVACY_DOMAIN",
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
struct ProposalRunMetadata {
    domain_policy_epoch: u64,
    domain_policy_sha256: [u8; 32],
    calibration_domain: String,
    serving_runtime: String,
    prompt_template_id: String,
    sampling_parameters_json: String,
    latency_us: String,
    cost_microusd: String,
    prompt_tokens: String,
    completion_tokens: String,
    media_units: String,
    cache_status: String,
    safety_filters_json: String,
    disposition: ProposalRunDisposition,
}

/// Schema-valid model-run Event plus all immutable Claim and Evidence append content.
pub struct ProposalRunCandidate {
    context: ProposalIngestContext,
    exact_event_wire: Box<[u8]>,
    event_id: EventId,
    disposition: ProposalRunDisposition,
    claims: Vec<NewClaim>,
    evidence_relations: Vec<NewClaimEvidenceRelation>,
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

    #[must_use]
    pub const fn tenant_id(&self) -> ScopeId {
        self.tenant_id
    }

    #[must_use]
    pub const fn site_id(&self) -> SiteId {
        self.site_id
    }

    #[must_use]
    pub const fn actor_id(&self) -> ActorId {
        self.actor_id
    }

    #[must_use]
    pub const fn privacy(&self) -> PrivacyClass {
        self.privacy
    }

    #[must_use]
    pub fn purpose(&self) -> &ScopeValue {
        &self.purpose
    }
}

impl ProposalDomainPolicy {
    /// Compiles one exact, immutable model-domain policy snapshot.
    ///
    /// # Errors
    ///
    /// Rejects malformed, unsupported, empty, duplicate, or over-budget policy.
    pub fn compile(exact_bytes: Box<[u8]>) -> Result<Self, ProposalIngestError> {
        if exact_bytes.is_empty() || exact_bytes.len() > MAX_DOMAIN_POLICY_BYTES {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let document: ProposalDomainPolicyDocument =
            serde_json::from_slice(&exact_bytes).map_err(|_| ProposalIngestError::InvalidBatch)?;
        if document.profile != DOMAIN_POLICY_PROFILE
            || document.status != DOMAIN_POLICY_STATUS
            || document.policy_epoch == 0
        {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let domain_count = document.calibration_domains.len();
        let domains = document
            .calibration_domains
            .into_iter()
            .collect::<BTreeSet<_>>();
        let privacy_classes = document
            .privacy_classes
            .iter()
            .map(|value| privacy(value))
            .collect::<Result<Vec<_>, _>>()?;
        let privacy_count = privacy_classes.len();
        let privacy_set = privacy_classes
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        if !(1..=MAX_CALIBRATION_DOMAINS).contains(&domain_count)
            || domains.len() != domain_count
            || domains.iter().any(|value| !valid_token(value, 128))
            || privacy_count == 0
            || privacy_set.len() != privacy_count
        {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let sha256 = Sha256::digest(&exact_bytes).into();
        Ok(Self {
            exact_bytes,
            sha256,
            policy_epoch: document.policy_epoch,
            calibration_domains: domains,
            privacy_classes,
        })
    }

    /// Exact bytes whose digest identifies this compiled snapshot.
    #[must_use]
    pub fn exact_bytes(&self) -> &[u8] {
        &self.exact_bytes
    }

    /// SHA-256 of the exact policy bytes.
    #[must_use]
    pub const fn sha256(&self) -> &[u8; 32] {
        &self.sha256
    }

    /// Monotonic epoch declared by the exact policy bytes.
    #[must_use]
    pub const fn policy_epoch(&self) -> u64 {
        self.policy_epoch
    }

    fn disposition(
        &self,
        calibration_domain: &str,
        privacy: PrivacyClass,
    ) -> ProposalRunDisposition {
        if !self.calibration_domains.contains(calibration_domain) {
            ProposalRunDisposition::QuarantinedCalibrationDomain
        } else if !self.privacy_classes.contains(&privacy) {
            ProposalRunDisposition::QuarantinedPrivacyDomain
        } else {
            ProposalRunDisposition::Proposed
        }
    }
}

impl fmt::Debug for ProposalDomainPolicy {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProposalDomainPolicy")
            .field("exact_bytes", &"[REDACTED]")
            .field("sha256", &"[REDACTED]")
            .field("policy_epoch", &self.policy_epoch)
            .field("calibration_domain_count", &self.calibration_domains.len())
            .field("privacy_class_count", &self.privacy_classes.len())
            .finish()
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

impl ProposalRunCandidate {
    /// Decodes one signed model-run Event and derives its complete append set.
    ///
    /// This stage validates schema and duplicated provenance but does not verify
    /// Event integrity/source policy or touch persistence. Those remain the
    /// responsibility of [`ProposalStore`](crate::proposals::ProposalStore).
    ///
    /// # Errors
    ///
    /// Rejects mismatched Scope/Actor/privacy/parent facts, self-attested model
    /// provenance, malformed run receipts, or a disposition that disagrees with
    /// the trusted calibration/privacy policy.
    pub fn decode(
        exact_event_wire: Vec<u8>,
        context: ProposalIngestContext,
        policy: &ProposalDomainPolicy,
    ) -> Result<Self, ProposalIngestError> {
        let registrations = [model_proposal_run_schema_registration()];
        let admission =
            SchemaAdmission::new(&registrations).map_err(|_| ProposalIngestError::InvalidBatch)?;
        let validated = admission
            .decode(&exact_event_wire)
            .map_err(|_| ProposalIngestError::InvalidBatch)?;
        let event = validated.event();
        let event_id = EventId::from_bytes(
            event
                .event_id
                .as_slice()
                .try_into()
                .map_err(|_| ProposalIngestError::InvalidBatch)?,
        )
        .map_err(|_| ProposalIngestError::InvalidBatch)?;
        if event.tenant_id.as_slice() != context.tenant_id.as_bytes()
            || event.site_id.as_slice() != context.site_id.as_bytes()
            || event.source_actor_id.as_slice() != context.actor_id.as_bytes()
            || event.robot_id.len() + event.robot_boot_id.len() != 0
            || event.source_sequence.is_some()
            || event.causal_parent_ids.as_slice()
                != [context
                    .request_contract
                    .source_event_id
                    .as_bytes()
                    .as_slice()]
            || !event.evidence_refs.is_empty()
            || proto_privacy(event.privacy_class)? != context.privacy
        {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let payload = Struct::decode(
            event
                .payload
                .as_ref()
                .ok_or(ProposalIngestError::InvalidBatch)?
                .value
                .as_slice(),
        )
        .map_err(|_| ProposalIngestError::InvalidBatch)?;
        let field = |name| string_field(&payload, name);
        if field("contract_version")? != MODEL_RUN_CONTRACT_VERSION {
            return Err(ProposalIngestError::InvalidBatch);
        }
        if field("domain_policy_epoch")? != policy.policy_epoch.to_string()
            || field("domain_policy_sha256")? != hex(policy.sha256)
        {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let declared_disposition = disposition(field("disposition")?)?;
        let calibration_domain = field("calibration_domain")?.to_owned();
        let expected_disposition = policy.disposition(&calibration_domain, context.privacy);
        if declared_disposition != expected_disposition {
            return Err(ProposalIngestError::InvalidBatch);
        }
        let metadata = ProposalRunMetadata {
            domain_policy_epoch: policy.policy_epoch,
            domain_policy_sha256: policy.sha256,
            calibration_domain,
            serving_runtime: field("serving_runtime")?.to_owned(),
            prompt_template_id: field("prompt_template_id")?.to_owned(),
            sampling_parameters_json: field("sampling_parameters_json")?.to_owned(),
            latency_us: field("latency_us")?.to_owned(),
            cost_microusd: field("cost_microusd")?.to_owned(),
            prompt_tokens: field("prompt_tokens")?.to_owned(),
            completion_tokens: field("completion_tokens")?.to_owned(),
            media_units: field("media_units")?.to_owned(),
            cache_status: field("cache_status")?.to_owned(),
            safety_filters_json: field("safety_filters_json")?.to_owned(),
            disposition: declared_disposition,
        };
        let batch = field("proposal_batch_json")?.as_bytes();
        let prepared = prepare_proposal_batch_internal(&context, batch, event_id, Some(&metadata))?;
        let (claims, evidence_relations) =
            if declared_disposition == ProposalRunDisposition::Proposed {
                let evidence_relations = prepared
                    .iter()
                    .map(|claim| evidence_relation(claim, &context, event_id))
                    .collect::<Result<Vec<_>, _>>()?;
                (prepared, evidence_relations)
            } else {
                (Vec::new(), Vec::new())
            };
        Ok(Self {
            context,
            exact_event_wire: exact_event_wire.into_boxed_slice(),
            event_id,
            disposition: declared_disposition,
            claims,
            evidence_relations,
        })
    }

    #[must_use]
    pub const fn context(&self) -> &ProposalIngestContext {
        &self.context
    }

    #[must_use]
    pub fn exact_event_wire(&self) -> &[u8] {
        &self.exact_event_wire
    }

    #[must_use]
    pub const fn event_id(&self) -> EventId {
        self.event_id
    }

    #[must_use]
    pub const fn disposition(&self) -> ProposalRunDisposition {
        self.disposition
    }

    #[must_use]
    pub fn claims(&self) -> &[NewClaim] {
        &self.claims
    }

    #[must_use]
    pub fn evidence_relations(&self) -> &[NewClaimEvidenceRelation] {
        &self.evidence_relations
    }
}

fn string_field<'a>(payload: &'a Struct, name: &str) -> Result<&'a str, ProposalIngestError> {
    payload
        .fields
        .get(name)
        .and_then(|value| value.kind.as_ref())
        .and_then(|kind| match kind {
            Kind::StringValue(value) => Some(value.as_str()),
            _ => None,
        })
        .ok_or(ProposalIngestError::InvalidBatch)
}

fn disposition(value: &str) -> Result<ProposalRunDisposition, ProposalIngestError> {
    match value {
        "PROPOSED" => Ok(ProposalRunDisposition::Proposed),
        "QUARANTINED_CALIBRATION_DOMAIN" => {
            Ok(ProposalRunDisposition::QuarantinedCalibrationDomain)
        }
        "QUARANTINED_PRIVACY_DOMAIN" => Ok(ProposalRunDisposition::QuarantinedPrivacyDomain),
        _ => Err(ProposalIngestError::InvalidBatch),
    }
}

fn proto_privacy(value: i32) -> Result<PrivacyClass, ProposalIngestError> {
    match ProtoPrivacyClass::try_from(value).ok() {
        Some(ProtoPrivacyClass::Public) => Ok(PrivacyClass::Public),
        Some(ProtoPrivacyClass::SiteInternal) => Ok(PrivacyClass::SiteInternal),
        Some(ProtoPrivacyClass::Personal) => Ok(PrivacyClass::Personal),
        Some(ProtoPrivacyClass::SensitivePersonal) => Ok(PrivacyClass::SensitivePersonal),
        Some(ProtoPrivacyClass::RestrictedOperational) => Ok(PrivacyClass::RestrictedOperational),
        Some(ProtoPrivacyClass::SafetyCritical) => Ok(PrivacyClass::SafetyCritical),
        Some(ProtoPrivacyClass::Unspecified) | None => Err(ProposalIngestError::InvalidBatch),
    }
}

fn privacy(value: &str) -> Result<PrivacyClass, ProposalIngestError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(ProposalIngestError::InvalidBatch),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposalDomainPolicyDocument {
    profile: String,
    status: String,
    policy_epoch: u64,
    calibration_domains: Vec<String>,
    privacy_classes: Vec<String>,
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
    prepare_proposal_batch_internal(
        context,
        input,
        context.request_contract.source_event_id,
        None,
    )
}

#[allow(
    clippy::too_many_lines,
    reason = "one trust-boundary pass validates and translates every proposal field"
)]
fn prepare_proposal_batch_internal(
    context: &ProposalIngestContext,
    input: &[u8],
    claim_source_event_id: EventId,
    run_metadata: Option<&ProposalRunMetadata>,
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
                claim_source_event_id,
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
                run_metadata,
            )?;
            NewClaim::new(
                claim_id,
                ClaimProposition::new(subject, predicate, ScalarValue::Entity(object), None),
                context.valid_time,
                ClaimProvenance::new(
                    claim_source_event_id,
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
    run_metadata: Option<&ProposalRunMetadata>,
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
    let mut fields = BTreeMap::from([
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
    ]);
    if let Some(run) = run_metadata {
        fields.insert(
            "domain_policy_epoch".to_owned(),
            string(run.domain_policy_epoch.to_string()),
        );
        fields.insert(
            "domain_policy_sha256".to_owned(),
            string(hex(run.domain_policy_sha256)),
        );
        for (key, value) in [
            ("run_contract_version", MODEL_RUN_CONTRACT_VERSION),
            ("calibration_domain", run.calibration_domain.as_str()),
            ("serving_runtime", run.serving_runtime.as_str()),
            ("prompt_template_id", run.prompt_template_id.as_str()),
            (
                "sampling_parameters_json",
                run.sampling_parameters_json.as_str(),
            ),
            ("latency_us", run.latency_us.as_str()),
            ("cost_microusd", run.cost_microusd.as_str()),
            ("prompt_tokens", run.prompt_tokens.as_str()),
            ("completion_tokens", run.completion_tokens.as_str()),
            ("media_units", run.media_units.as_str()),
            ("cache_status", run.cache_status.as_str()),
            ("safety_filters_json", run.safety_filters_json.as_str()),
            ("proposal_disposition", run.disposition.as_str()),
        ] {
            fields.insert(key.to_owned(), string(value.to_owned()));
        }
    }
    StructuredValue::new(Struct { fields }).map_err(|_| ProposalIngestError::InvalidBatch)
}

#[allow(
    clippy::too_many_arguments,
    reason = "the deterministic identity explicitly binds each proposition and provenance input"
)]
fn derived_claim_id(
    claim_source_event_id: EventId,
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
    if claim_source_event_id == source_event_id {
        hasher.update(b"engram.vlm-claim-id/v1\0");
    } else {
        hasher.update(b"engram.vlm-claim-id/v2\0");
        hasher.update(claim_source_event_id.as_bytes());
    }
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
    bytes[..6].copy_from_slice(&claim_source_event_id.as_bytes()[..6]);
    bytes[6] = 0x70 | (digest[0] & 0x0f);
    bytes[7] = digest[1];
    bytes[8] = 0x80 | (digest[2] & 0x3f);
    bytes[9..].copy_from_slice(&digest[3..10]);
    ClaimId::from_bytes(bytes).map_err(|_| ProposalIngestError::InvalidBatch)
}

fn evidence_relation(
    claim: &NewClaim,
    context: &ProposalIngestContext,
    model_event_id: EventId,
) -> Result<NewClaimEvidenceRelation, ProposalIngestError> {
    let reference = EventEvidenceReferenceKey::new(
        context.request_contract.source_event_id,
        u32::from(context.request_contract.evidence_reference_ordinal),
    )
    .map_err(|_| ProposalIngestError::InvalidBatch)?;
    let edge_id = derived_evidence_edge_id(model_event_id, claim.claim_id(), reference)?;
    Ok(NewClaimEvidenceRelation::new(
        edge_id,
        claim.claim_id(),
        reference,
        EvidenceRelationKind::DerivedFrom,
        EdgeProvenance::new(claim.provenance().clone(), None),
        EdgeScope::new(context.tenant_id, context.site_id, context.purpose.clone()),
        StructuredValue::empty(),
    ))
}

fn derived_evidence_edge_id(
    model_event_id: EventId,
    claim_id: ClaimId,
    reference: EventEvidenceReferenceKey,
) -> Result<EdgeId, ProposalIngestError> {
    let mut hasher = Sha256::new();
    hasher.update(b"engram.vlm-evidence-edge-id/v1\0");
    hasher.update(model_event_id.as_bytes());
    hasher.update(claim_id.as_bytes());
    hasher.update(reference.event_id().as_bytes());
    hasher.update(reference.reference_ordinal().to_be_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes[..6].copy_from_slice(&model_event_id.as_bytes()[..6]);
    bytes[6] = 0x70 | (digest[0] & 0x0f);
    bytes[7] = digest[1];
    bytes[8] = 0x80 | (digest[2] & 0x3f);
    bytes[9..].copy_from_slice(&digest[3..10]);
    EdgeId::from_bytes(bytes).map_err(|_| ProposalIngestError::InvalidBatch)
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
