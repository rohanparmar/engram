//! Explicit local registrar ownership. A binding is immutable model provenance,
//! not model activation, calibration, source permission or Claim acceptance.

use std::fmt::{self, Debug, Display, Formatter};

use engram_core::claim::{ModelId, ModelProvenance, ProposerVersion, Sha256Digest};
use engram_core::entity::ScopeValue;
use engram_core::event::{EventSchemaRegistration, SchemaAdmission};
use engram_core::homewalk_admission::{
    candidate_assessment_schema_registration, candidate_batch_schema_registration,
};
use engram_core::homewalk_ingest::decode_candidate_assessment;
use engram_core::homewalk_operations::decode_candidate_batch;
use engram_core::model_binding::{decode_model_binding, model_binding_schema_registration};
use engram_core::proto::{EventEnvelope, HomewalkModelBinding, PrivacyClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use crate::events::{
    append_local_candidate_event_in_transaction, encode_integrity_receipt, encode_schema_receipt,
    encode_source_policy_receipt, require_current_local_candidate, scope_transaction,
    EventAppendDisposition, SiteEventContext, SiteEventLedger,
};

/// Stable, redacted failures. No submitted model metadata appears in errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelBindingError {
    InvalidConfiguration,
    Denied,
    Conflict,
    NotFound,
    InvalidStoredState,
    Database,
}
impl Display for ModelBindingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidConfiguration => "invalid local model registrar configuration",
            Self::Denied => "model binding denied",
            Self::Conflict => "immutable model binding conflict",
            Self::NotFound => "model binding unavailable",
            Self::InvalidStoredState => "invalid retained model binding",
            Self::Database => "model binding storage unavailable",
        })
    }
}
impl std::error::Error for ModelBindingError {}
type Error = ModelBindingError;

/// Trusted local composition, never an HTTP/request body or review credential.
#[derive(Clone)]
pub struct LocalModelBindingContext {
    tenant: Uuid,
    site: Uuid,
    registrar: Uuid,
    registrar_type: String,
    purpose: ScopeValue,
    privacy: PrivacyClass,
    fingerprint: [u8; 32],
}
impl Debug for LocalModelBindingContext {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("LocalModelBindingContext([REDACTED])")
    }
}
impl LocalModelBindingContext {
    /// Decode explicit operator configuration. No actors, keys or grants are created.
    ///
    /// # Errors
    /// Rejects unknown fields, non-local scope, MODEL registrars and invalid IDs.
    pub fn decode_profile(wire: &[u8]) -> Result<Self, Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Profile {
            contract_version: String,
            admission_scope: String,
            tenant_id: String,
            site_id: String,
            registrar_actor_id: String,
            registrar_actor_type: String,
            purpose: String,
            privacy_class: String,
        }
        if wire.is_empty() || wire.len() > 4096 {
            return Err(Error::InvalidConfiguration);
        }
        let p: Profile = serde_json::from_slice(wire).map_err(|_| Error::InvalidConfiguration)?;
        if p.contract_version != "engram.local-model-registrar/v1"
            || p.admission_scope != "local-development-only"
            || !matches!(p.registrar_actor_type.as_str(), "HUMAN" | "SERVICE")
            || p.purpose == "*"
        {
            return Err(Error::InvalidConfiguration);
        }
        let parse = |value: &str| {
            let id = Uuid::parse_str(value).map_err(|_| Error::InvalidConfiguration)?;
            if id.to_string() != value
                || id.get_version_num() != 7
                || id.get_variant() != uuid::Variant::RFC4122
            {
                return Err(Error::InvalidConfiguration);
            }
            Ok(id)
        };
        let privacy = PrivacyClass::from_str_name(&p.privacy_class)
            .filter(|p| *p != PrivacyClass::Unspecified)
            .ok_or(Error::InvalidConfiguration)?;
        Ok(Self {
            tenant: parse(&p.tenant_id)?,
            site: parse(&p.site_id)?,
            registrar: parse(&p.registrar_actor_id)?,
            registrar_type: p.registrar_actor_type,
            purpose: ScopeValue::new(p.purpose).map_err(|_| Error::InvalidConfiguration)?,
            privacy,
            fingerprint: Sha256::digest(wire).into(),
        })
    }
    fn event_context(&self) -> Result<SiteEventContext, Error> {
        SiteEventContext::new(
            self.tenant,
            self.site,
            self.registrar,
            self.purpose.as_str(),
        )
        .map_err(|_| Error::InvalidConfiguration)
    }
}

/// Historical registration identity only; never a capability or activation receipt.
#[derive(Clone, Eq, PartialEq)]
pub struct ModelBindingReceipt {
    pub binding_event_id: Uuid,
    pub model_id: Uuid,
    pub proposer_version: String,
    pub proposing_actor_id: Uuid,
    pub model_artifact_sha256: [u8; 32],
    pub manifest_wire_sha256: [u8; 32],
}
impl Debug for ModelBindingReceipt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("ModelBindingReceipt([REDACTED])")
    }
}

/// Exact current-policy-checked provenance. No Claim confidence, qualification,
/// evidence permission, activation or reusable authorization is implied.
pub struct ResolvedModelBinding {
    registration: ModelBindingReceipt,
    provenance: ModelProvenance,
}
impl Debug for ResolvedModelBinding {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("ResolvedModelBinding([REDACTED])")
    }
}
impl ResolvedModelBinding {
    #[must_use]
    pub const fn registration(&self) -> &ModelBindingReceipt {
        &self.registration
    }
    #[must_use]
    pub const fn provenance(&self) -> &ModelProvenance {
        &self.provenance
    }
}

/// Immutable local registration owner. `PostgreSQL` never crosses the public seam.
pub struct LocalModelBindingStore {
    ledger: SiteEventLedger<'static>,
    context: LocalModelBindingContext,
}
impl Debug for LocalModelBindingStore {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("LocalModelBindingStore([REDACTED])")
    }
}
fn registrations() -> &'static [EventSchemaRegistration<'static>] {
    static REGISTRY: std::sync::LazyLock<[EventSchemaRegistration<'static>; 1]> =
        std::sync::LazyLock::new(|| [model_binding_schema_registration()]);
    REGISTRY.as_slice()
}
impl LocalModelBindingStore {
    /// Resolve an already-admitted assessment and its immutable model binding.
    /// This read performs no Event append, even on corrupt or missing indexes.
    ///
    /// # Errors
    /// Rejects missing/unattributed sources, wrong actor/scope, stale policy,
    /// corrupt exact admission/index bytes or inconsistent model provenance.
    pub async fn resolve(
        &mut self,
        assessment_event_id: Uuid,
    ) -> Result<ResolvedModelBinding, Error> {
        let tx = self.ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| Error::Database)?;
        let resolved = resolve_in_transaction(
            &tx,
            &self.context,
            self.ledger.local_candidate.as_ref().ok_or(Error::Denied)?,
            assessment_event_id,
        )
        .await?;
        tx.commit().await.map_err(database)?;
        Ok(resolved)
    }
    /// Open a pinned explicit local profile; no production fallback or policy rotation.
    ///
    /// # Errors
    /// Rejects non-local databases, missing registrar role, changed profile/policy or storage errors.
    pub async fn open_local_candidate(
        database_url: &str,
        context: LocalModelBindingContext,
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        let mut ledger = SiteEventLedger::open_local_candidate(
            database_url,
            context.event_context()?,
            registrations(),
            policy,
        )
        .await
        .map_err(|_| Error::InvalidConfiguration)?;
        let tx = ledger.client.transaction().await.map_err(database)?;
        scope_transaction(&tx, &ledger.context)
            .await
            .map_err(|_| Error::Database)?;
        require_actor(&tx, &context, context.registrar, &context.registrar_type).await?;
        tx.execute("INSERT INTO engram.homewalk_model_registrar_profiles
            (tenant_id,site_id,purpose,purpose_scope,profile_sha256,registrar_actor_id,registrar_actor_type)
            VALUES($1,$2,$3,ARRAY[$3::text],$4,$5,$6) ON CONFLICT DO NOTHING",
            &[&context.tenant,&context.site,&context.purpose.as_str(),&context.fingerprint.as_slice(),&context.registrar,&context.registrar_type])
            .await.map_err(database)?;
        require_profile(&tx, &context).await?;
        tx.commit().await.map_err(database)?;
        Ok(Self { ledger, context })
    }

    /// Admit exact signed registrar bytes and index the model/version atomically.
    /// Returns the same historical receipt for an exact committed retry.
    ///
    /// # Errors
    /// Denies role/scope/signature/policy mismatch or immutable identity conflict;
    /// every failed operation rolls back its Event, admission, outbox and index.
    pub async fn register_exact(&mut self, wire: &[u8]) -> Result<ModelBindingReceipt, Error> {
        let policy = self.ledger.local_candidate.as_ref().ok_or(Error::Denied)?;
        let validated = self
            .ledger
            .schema_admission
            .decode(wire)
            .map_err(|_| Error::Denied)?;
        let matched = policy.evaluate(validated).map_err(|_| Error::Denied)?;
        let event = matched.event();
        validate_scope(&self.context, event, self.context.registrar)?;
        if !event.causal_parent_ids.is_empty() || !event.evidence_refs.is_empty() {
            return Err(Error::Denied);
        }
        let payload = event.payload.as_ref().ok_or(Error::Denied)?;
        let binding = decode_model_binding(&payload.value).map_err(|_| Error::Denied)?;
        let receipt = receipt(event, &binding)?;
        let payload_hash: [u8; 32] = Sha256::digest(&payload.value).into();
        let manifest = binding.manifest.as_ref().ok_or(Error::Denied)?;
        if !manifest
            .allowed_privacy_classes
            .contains(&(self.context.privacy as i32))
        {
            return Err(Error::Denied);
        }
        // The model/version lock serializes writers. After waiting, each
        // statement must see the preceding commit, even when the connection's
        // default isolation would retain a pre-lock snapshot.
        let tx = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(database)?;
        scope_transaction(&tx, &self.ledger.context)
            .await
            .map_err(|_| Error::Database)?;
        require_current_local_candidate(&tx, &self.ledger.context, policy)
            .await
            .map_err(|_| Error::Denied)?;
        require_profile(&tx, &self.context).await?;
        require_actor(&tx, &self.context, receipt.proposing_actor_id, "MODEL").await?;
        // Serialize both exact and conflicting registrations of a model/version.
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&format!(
                "engram.homewalk-model-binding/v1:{}:{}:{}:{}",
                self.context.tenant, self.context.site, receipt.model_id, receipt.proposer_version
            )],
        )
        .await
        .map_err(database)?;
        let result = append_local_candidate_event_in_transaction(
            &tx,
            &self.ledger.schema_admission,
            policy,
            &self.ledger.context,
            wire,
        )
        .await
        .map_err(|_| Error::Denied)?;
        if !matches!(
            result.disposition,
            EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
        ) {
            return Err(Error::Denied);
        }
        tx.execute("INSERT INTO engram.homewalk_model_bindings
            (tenant_id,site_id,purpose,purpose_scope,profile_sha256,event_id,model_id,proposer_version,
             proposing_actor_id,proposing_actor_type,payload_sha256,manifest_wire_sha256)
            VALUES($1,$2,$3,ARRAY[$3::text],$4,$5,$6,$7,$8,'MODEL',$9,$10) ON CONFLICT DO NOTHING",
            &[&self.context.tenant,&self.context.site,&self.context.purpose.as_str(),&self.context.fingerprint.as_slice(),
            &receipt.binding_event_id,&receipt.model_id,&receipt.proposer_version,&receipt.proposing_actor_id,
            &payload_hash.as_slice(),&receipt.manifest_wire_sha256.as_slice()]).await.map_err(database)?;
        let row=tx.query_opt("SELECT event_id,payload_sha256,manifest_wire_sha256,proposing_actor_id,profile_sha256
            FROM engram.homewalk_model_bindings WHERE tenant_id=$1 AND site_id=$2 AND model_id=$3 AND proposer_version=$4 AND purpose=$5",
            &[&self.context.tenant,&self.context.site,&receipt.model_id,&receipt.proposer_version,&self.context.purpose.as_str()])
            .await.map_err(database)?.ok_or(Error::Conflict)?;
        if row.get::<_, Uuid>(0) != receipt.binding_event_id
            || row.get::<_, Vec<u8>>(1) != payload_hash
            || row.get::<_, Vec<u8>>(2) != receipt.manifest_wire_sha256
            || row.get::<_, Uuid>(3) != receipt.proposing_actor_id
            || row.get::<_, Vec<u8>>(4) != self.context.fingerprint
        {
            return Err(Error::Conflict);
        }
        require_current_local_candidate(&tx, &self.ledger.context, policy)
            .await
            .map_err(|_| Error::Denied)?;
        tx.commit().await.map_err(database)?;
        Ok(receipt)
    }
}

/// Caller-owned transaction seam for staged import. Caller must install the
/// same exact scope and separately check current operational grant/evidence.
/// Does not install scope or append any canonical fact.
pub(crate) async fn resolve_in_transaction(
    tx: &Transaction<'_>,
    context: &LocalModelBindingContext,
    policy: &SourceAdmissionPolicySnapshot,
    assessment_id: Uuid,
) -> Result<ResolvedModelBinding, Error> {
    require_current_local_candidate(tx, &context.event_context()?, policy)
        .await
        .map_err(|_| Error::Denied)?;
    require_profile(tx, context).await?;
    let assessment_event = read_admitted(
        tx,
        context,
        policy,
        assessment_id,
        candidate_assessment_schema_registration(),
    )
    .await?;
    let assessment = decode_candidate_assessment(
        &assessment_event
            .payload
            .as_ref()
            .ok_or(Error::InvalidStoredState)?
            .value,
    )
    .map_err(|_| Error::InvalidStoredState)?;
    let actor = uuid(&assessment_event.source_actor_id)?;
    require_actor(tx, context, actor, "MODEL").await?;
    let batch_event = read_admitted(
        tx,
        context,
        policy,
        uuid(&assessment.candidate_batch_event_id)?,
        candidate_batch_schema_registration(),
    )
    .await?;
    validate_scope(context, &batch_event, actor)?;
    let batch_wire = &batch_event
        .payload
        .as_ref()
        .ok_or(Error::InvalidStoredState)?
        .value;
    let batch = decode_candidate_batch(batch_wire).map_err(|_| Error::InvalidStoredState)?;
    let candidate = batch
        .candidates
        .iter()
        .find(|c| c.external_candidate_id == assessment.external_candidate_id)
        .ok_or(Error::Denied)?;
    if assessment.candidate_batch_sha256 != Sha256::digest(batch_wire).as_slice()
        || assessment.candidate_sha256 != Sha256::digest(candidate.encode_to_vec()).as_slice()
    {
        return Err(Error::Denied);
    }
    let binding_event = read_admitted(
        tx,
        context,
        policy,
        uuid(&assessment.model_binding_event_id)?,
        model_binding_schema_registration(),
    )
    .await?;
    validate_scope(context, &binding_event, context.registrar)?;
    let payload = &binding_event
        .payload
        .as_ref()
        .ok_or(Error::InvalidStoredState)?
        .value;
    let binding = decode_model_binding(payload).map_err(|_| Error::InvalidStoredState)?;
    let registration = receipt(&binding_event, &binding)?;
    verify_binding_index(tx, context, &registration, payload).await?;
    let manifest = binding.manifest.as_ref().ok_or(Error::InvalidStoredState)?;
    if registration.proposing_actor_id != actor
        || assessment.canonical_model_id != registration.model_id.as_bytes()
        || assessment.proposer_version != registration.proposer_version
        || !manifest
            .allowed_privacy_classes
            .contains(&(context.privacy as i32))
    {
        return Err(Error::Denied);
    }
    let provenance = provenance_for_binding(&registration, &batch)?;
    require_current_local_candidate(tx, &context.event_context()?, policy)
        .await
        .map_err(|_| Error::Denied)?;
    Ok(ResolvedModelBinding {
        registration,
        provenance,
    })
}

fn provenance_for_binding(
    registration: &ModelBindingReceipt,
    batch: &engram_core::proto::HomewalkCandidateBatch,
) -> Result<ModelProvenance, Error> {
    // The closed batch contract requires exactly MODEL,RUNTIME,PROMPT,TOOL_SCHEMA,CANDIDATE_SCHEMA in order.
    let model = batch.model_artifacts[0]
        .artifact
        .as_ref()
        .ok_or(Error::InvalidStoredState)?;
    let prompt = batch.model_artifacts[2]
        .artifact
        .as_ref()
        .ok_or(Error::InvalidStoredState)?;
    if model.version != registration.proposer_version
        || model.content_hash != registration.model_artifact_sha256
    {
        return Err(Error::Denied);
    }
    Ok(ModelProvenance::new(
        ModelId::from_bytes(*registration.model_id.as_bytes())
            .map_err(|_| Error::InvalidStoredState)?,
        ProposerVersion::new(registration.proposer_version.clone())
            .map_err(|_| Error::InvalidStoredState)?,
        Sha256Digest::from_bytes(registration.model_artifact_sha256),
        digest(&batch.model_input_sha256)?,
        digest(&prompt.content_hash)?,
    ))
}

async fn verify_binding_index(
    tx: &Transaction<'_>,
    context: &LocalModelBindingContext,
    receipt: &ModelBindingReceipt,
    payload: &[u8],
) -> Result<(), Error> {
    let row=tx.query_opt("SELECT model_id,proposer_version,proposing_actor_id,payload_sha256,manifest_wire_sha256,profile_sha256
        FROM engram.homewalk_model_bindings WHERE tenant_id=$1 AND site_id=$2 AND event_id=$3 AND purpose=$4",
        &[&context.tenant,&context.site,&receipt.binding_event_id,&context.purpose.as_str()]).await.map_err(database)?.ok_or(Error::NotFound)?;
    if row.get::<_, Uuid>(0) != receipt.model_id
        || row.get::<_, String>(1) != receipt.proposer_version
        || row.get::<_, Uuid>(2) != receipt.proposing_actor_id
        || row.get::<_, Vec<u8>>(3) != Sha256::digest(payload).as_slice()
        || row.get::<_, Vec<u8>>(4) != receipt.manifest_wire_sha256
        || row.get::<_, Vec<u8>>(5) != context.fingerprint
    {
        return Err(Error::InvalidStoredState);
    }
    Ok(())
}

async fn read_admitted(
    tx: &Transaction<'_>,
    context: &LocalModelBindingContext,
    policy: &SourceAdmissionPolicySnapshot,
    id: Uuid,
    expected: EventSchemaRegistration<'_>,
) -> Result<EventEnvelope, Error> {
    let row=tx.query_opt("SELECT a.protobuf,a.schema_receipt,a.integrity_profile,a.integrity_receipt,
        a.source_policy_profile,a.source_policy_receipt,a.policy_snapshot_sha256,a.policy_epoch::text,
        a.payload_type_url,a.admission_scope,e.event_type,e.schema_version,e.payload,e.source_actor_id,e.content_hash,
        e.privacy_class::text,e.purpose_scope,a.purpose_scope
        FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id)
        WHERE a.tenant_id=$1 AND a.site_id=$2 AND a.event_id=$3",
        &[&context.tenant,&context.site,&id]).await.map_err(database)?.ok_or(Error::NotFound)?;
    let wire: Vec<u8> = row.get(0);
    let is_binding = expected.event_type == model_binding_schema_registration().event_type;
    let validated = if is_binding {
        SchemaAdmission::new(registrations())
            .map_err(|_| Error::InvalidStoredState)?
            .decode(&wire)
            .map_err(|_| Error::InvalidStoredState)?
    } else {
        super::admission::decode_retained_source(&wire, &row.get::<_, Vec<u8>>(1))
            .map_err(|_| Error::InvalidStoredState)?
    };
    let matched = policy.evaluate(validated).map_err(|_| Error::Denied)?;
    let event = matched.event();
    validate_scope(context, event, uuid(&event.source_actor_id)?)?;
    let payload = event.payload.as_ref().ok_or(Error::InvalidStoredState)?;
    let purposes = vec![context.purpose.as_str().to_owned()];
    if uuid(&event.event_id)? != id
        || event.event_type != expected.event_type
        || event.schema_version != expected.schema_version
        || payload.type_url != expected.payload_type_url
        || row.get::<_, Vec<u8>>(1) != encode_schema_receipt(matched.schema_receipt())
        || row.get::<_, String>(2) != matched.integrity_receipt().profile()
        || row.get::<_, Vec<u8>>(3) != encode_integrity_receipt(matched.integrity_receipt())
        || row.get::<_, String>(4) != matched.source_policy_match_receipt().profile()
        || row.get::<_, Vec<u8>>(5)
            != encode_source_policy_receipt(matched.source_policy_match_receipt())
        || row.get::<_, Vec<u8>>(6) != policy.sha256()
        || row.get::<_, String>(7) != policy.policy_epoch().to_string()
        || row.get::<_, String>(8) != payload.type_url
        || row.get::<_, String>(9) != "local-development-only"
        || row.get::<_, String>(10) != event.event_type
        || row.get::<_, String>(11) != event.schema_version
        || row.get::<_, Vec<u8>>(12) != payload.encode_to_vec()
        || row.get::<_, Uuid>(13) != uuid(&event.source_actor_id)?
        || row.get::<_, Vec<u8>>(14) != event.content_hash
        || row.get::<_, String>(15)
            != context
                .privacy
                .as_str_name()
                .trim_start_matches("PRIVACY_CLASS_")
        || row.get::<_, Vec<String>>(16) != purposes
        || row.get::<_, Vec<String>>(17) != purposes
    {
        return Err(Error::InvalidStoredState);
    }
    if !is_binding {
        // Do not adopt an unattributed legacy Event as a Homewalk MODEL source.
        let source=tx.query_opt("SELECT s.wire_sha256,g.actor_id FROM engram.homewalk_source_admissions s
            JOIN engram.homewalk_capability_grants g ON (s.tenant_id,s.site_id,s.grant_id,s.purpose,s.profile_sha256,s.producer_namespace)
              =(g.tenant_id,g.site_id,g.grant_id,g.purpose,g.profile_sha256,g.producer_namespace)
            WHERE s.tenant_id=$1 AND s.site_id=$2 AND s.event_id=$3 AND s.purpose=$4
              AND g.source_role='MODEL' AND g.actor_type='MODEL' AND g.capability_kind='IMPORT'",
            &[&context.tenant,&context.site,&id,&context.purpose.as_str()]).await.map_err(database)?.ok_or(Error::Denied)?;
        if source.get::<_, Vec<u8>>(0) != Sha256::digest(&wire).as_slice()
            || source.get::<_, Uuid>(1) != uuid(&event.source_actor_id)?
        {
            return Err(Error::Denied);
        }
    }
    Ok(event.clone())
}

fn digest(bytes: &[u8]) -> Result<Sha256Digest, Error> {
    Ok(Sha256Digest::from_bytes(
        bytes.try_into().map_err(|_| Error::InvalidStoredState)?,
    ))
}

fn database(_: tokio_postgres::Error) -> Error {
    Error::Database
}
fn uuid(bytes: &[u8]) -> Result<Uuid, Error> {
    Uuid::from_slice(bytes).map_err(|_| Error::InvalidStoredState)
}
fn receipt(
    event: &EventEnvelope,
    binding: &HomewalkModelBinding,
) -> Result<ModelBindingReceipt, Error> {
    let manifest = binding.manifest.as_ref().ok_or(Error::InvalidStoredState)?;
    Ok(ModelBindingReceipt {
        binding_event_id: uuid(&event.event_id)?,
        model_id: uuid(&manifest.model_id)?,
        proposer_version: manifest.version.clone(),
        proposing_actor_id: uuid(&binding.proposing_actor_id)?,
        model_artifact_sha256: manifest
            .content_hash
            .as_slice()
            .try_into()
            .map_err(|_| Error::InvalidStoredState)?,
        // Closed known-wire equality guarantees nested bytes equal this encoding.
        manifest_wire_sha256: Sha256::digest(manifest.encode_to_vec()).into(),
    })
}
fn validate_scope(
    context: &LocalModelBindingContext,
    event: &EventEnvelope,
    actor: Uuid,
) -> Result<(), Error> {
    if event.tenant_id != context.tenant.as_bytes()
        || event.site_id != context.site.as_bytes()
        || event.source_actor_id != actor.as_bytes()
        || event.privacy_class != context.privacy as i32
        || !event.robot_id.is_empty()
        || !event.robot_boot_id.is_empty()
        || event.source_sequence.is_some()
    {
        return Err(Error::Denied);
    }
    Ok(())
}
async fn require_actor(
    tx: &Transaction<'_>,
    context: &LocalModelBindingContext,
    actor: Uuid,
    role: &str,
) -> Result<(), Error> {
    tx.query_opt("SELECT 1 FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 AND actor_id=$3 AND actor_type=$4",
        &[&context.tenant,&context.site,&actor,&role]).await.map_err(database)?.ok_or(Error::Denied)?;
    Ok(())
}
async fn require_profile(
    tx: &Transaction<'_>,
    context: &LocalModelBindingContext,
) -> Result<(), Error> {
    let row=tx.query_opt("SELECT profile_sha256,registrar_actor_id,registrar_actor_type FROM engram.homewalk_model_registrar_profiles
        WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3",&[&context.tenant,&context.site,&context.purpose.as_str()])
        .await.map_err(database)?.ok_or(Error::Denied)?;
    if row.get::<_, Vec<u8>>(0) != context.fingerprint
        || row.get::<_, Uuid>(1) != context.registrar
        || row.get::<_, String>(2) != context.registrar_type
    {
        return Err(Error::Denied);
    }
    require_actor(tx, context, context.registrar, &context.registrar_type).await
}
