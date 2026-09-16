//! Durable operational grants. Every effect must recheck the bearer while
//! holding the same transaction lock used by revocation; a returned snapshot
//! alone is never an action permit.

use std::collections::BTreeSet;
use std::fmt::{self, Debug, Formatter};
use std::time::Duration;

use chrono::{DateTime, Utc};
use engram_core::entity::ScopeValue;
use engram_core::event::{
    evidence_object_schema_registration, EventSchemaRegistration, SchemaAdmission,
};
use engram_core::homewalk_admission::{
    candidate_assessment_schema_registration, candidate_batch_schema_registration,
    review_schema_registration, source_verification_schema_registration,
};
use engram_core::homewalk_review_inputs::{
    review_input_schema_registrations, reviewed_source_schema_registrations,
};
use engram_core::proto::{EventEnvelope, PrivacyClass};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

use super::{CapabilityKind, CapabilitySecret, HomewalkAdmissionError as Error, SourceRole};
use crate::events::{
    append_local_candidate_event_in_transaction, scope_transaction, EventAppendDisposition,
    EventAppendResult, SiteEventContext, SiteEventLedger, SiteEventLedgerError,
};

/// Trusted local composition dimensions, never accepted from an HTTP body.
#[derive(Clone)]
pub struct LocalHomewalkContext {
    pub(super) tenant: Uuid,
    pub(super) site: Uuid,
    pub(super) operator: Uuid,
    pub(super) purpose: ScopeValue,
    pub(super) producer: ScopeValue,
    pub(super) privacy: PrivacyClass,
    simulated_robots: BTreeSet<Uuid>,
    pub(super) fingerprint: [u8; 32],
}

impl Debug for LocalHomewalkContext {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("LocalHomewalkContext([REDACTED])")
    }
}

impl LocalHomewalkContext {
    /// Trusted installed source-profile scope; not caller-supplied authorization.
    #[must_use]
    pub const fn tenant_id(&self) -> Uuid {
        self.tenant
    }
    /// Trusted installed source-profile scope; not caller-supplied authorization.
    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site
    }
    /// Trusted installed source-profile scope; not caller-supplied authorization.
    #[must_use]
    pub const fn operator_actor_id(&self) -> Uuid {
        self.operator
    }
    /// Trusted installed source-profile scope; not caller-supplied authorization.
    #[must_use]
    pub fn purpose(&self) -> &str {
        self.purpose.as_str()
    }
    pub(crate) fn producer_namespace(&self) -> &str {
        self.producer.as_str()
    }
    /// Trusted installed source-profile scope; not caller-supplied authorization.
    #[must_use]
    pub const fn privacy_class(&self) -> PrivacyClass {
        self.privacy
    }
    pub(crate) const fn profile_sha256(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    /// Parse a bounded, closed operator-owned profile. This constrains execution
    /// to simulated identities; it does not assert that capture evidence itself
    /// is simulated or qualified, and never registers an actor or signing key.
    ///
    /// # Errors
    /// Rejects unknown fields, ambiguous/invalid scope and non-simulation modes.
    pub fn decode_profile(wire: &[u8]) -> Result<Self, Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Profile {
            contract_version: String,
            admission_scope: String,
            execution_mode: String,
            tenant_id: String,
            site_id: String,
            operator_actor_id: String,
            purpose: String,
            producer_namespace: String,
            privacy_class: String,
            simulated_robot_ids: Vec<String>,
        }
        if wire.is_empty() || wire.len() > 65_536 {
            return Err(Error::InvalidConfiguration);
        }
        let profile: Profile =
            serde_json::from_slice(wire).map_err(|_| Error::InvalidConfiguration)?;
        if profile.contract_version != "engram.homewalk-source-profile/v1"
            || profile.admission_scope != "local-development-only"
            || profile.execution_mode != "SIMULATION_ONLY"
            || profile.simulated_robot_ids.len() > 64
        {
            return Err(Error::InvalidConfiguration);
        }
        let parse = |text: &str| {
            let id = Uuid::parse_str(text).map_err(|_| Error::InvalidConfiguration)?;
            if id.to_string() != text {
                return Err(Error::InvalidConfiguration);
            }
            Ok(id)
        };
        let robots = profile
            .simulated_robot_ids
            .iter()
            .map(|id| parse(id))
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(
            parse(&profile.tenant_id)?,
            parse(&profile.site_id)?,
            parse(&profile.operator_actor_id)?,
            &profile.purpose,
            &profile.producer_namespace,
            PrivacyClass::from_str_name(&profile.privacy_class)
                .ok_or(Error::InvalidConfiguration)?,
            &robots,
        )
    }

    /// Verify that an additive route belongs to the running Hub's trusted site,
    /// operator and purpose. It never imports the Hub's legacy robot identity.
    #[must_use]
    pub fn matches_hub_scope(&self, scope: &crate::append::TrustedEventScope) -> bool {
        self.tenant == scope.tenant_id()
            && self.site == scope.site_id()
            && self.operator == scope.principal_id()
            && self.purpose.as_str() == scope.purpose()
            && !self.simulated_robots.contains(&scope.robot_id())
    }

    /// Construct explicit local-development scope. Empty simulation allowlists
    /// prohibit every robot identity, including otherwise registered hardware.
    ///
    /// # Errors
    /// Rejects invalid UUIDs, wildcard/unbounded purpose, duplicates and unknown privacy.
    pub fn new(
        tenant: Uuid,
        site: Uuid,
        operator: Uuid,
        purpose: &str,
        producer: &str,
        privacy: PrivacyClass,
        simulated_robots: &[Uuid],
    ) -> Result<Self, Error> {
        if [tenant, site, operator].iter().any(|id| !uuid7(*id))
            || purpose == "*"
            || privacy == PrivacyClass::Unspecified
            || simulated_robots.len() > 64
            || simulated_robots.iter().any(|id| !uuid7(*id))
        {
            return Err(Error::InvalidConfiguration);
        }
        let purpose = ScopeValue::new(purpose).map_err(|_| Error::InvalidConfiguration)?;
        let producer = ScopeValue::new(producer).map_err(|_| Error::InvalidConfiguration)?;
        let robots: BTreeSet<_> = simulated_robots.iter().copied().collect();
        if robots.len() != simulated_robots.len() {
            return Err(Error::InvalidConfiguration);
        }
        let mut hash = Sha256::new();
        hash.update(b"ENGRAM\0HOMEWALK_LOCAL_SCOPE\0V1\0");
        for id in [tenant, site, operator] {
            hash.update(id.as_bytes());
        }
        for value in [&purpose, &producer] {
            hash.update((value.as_str().len() as u64).to_be_bytes());
            hash.update(value.as_str().as_bytes());
        }
        hash.update((privacy as i32).to_be_bytes());
        hash.update((robots.len() as u64).to_be_bytes());
        for id in &robots {
            hash.update(id.as_bytes());
        }
        Ok(Self {
            tenant,
            site,
            operator,
            purpose,
            producer,
            privacy,
            simulated_robots: robots,
            fingerprint: hash.finalize().into(),
        })
    }

    pub(super) fn event_context(&self, actor: Uuid) -> Result<SiteEventContext, Error> {
        SiteEventContext::new(self.tenant, self.site, actor, self.purpose.as_str())
            .map_err(|_| Error::InvalidConfiguration)
    }
}

/// One-time operator result. Secret material is never part of a durable receipt.
pub struct IssuedCapability {
    id: Uuid,
    secret: CapabilitySecret,
    expires_at: DateTime<Utc>,
}

impl Debug for IssuedCapability {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("IssuedCapability([REDACTED])")
    }
}

impl IssuedCapability {
    /// Nonsecret immutable grant identity for operator revocation.
    #[must_use]
    pub const fn grant_id(&self) -> Uuid {
        self.id
    }
    /// Explicit access solely for a private credential file or request header.
    #[must_use]
    pub const fn secret(&self) -> &CapabilitySecret {
        &self.secret
    }
    /// Server-stamped expiry, not client-supplied current time.
    #[must_use]
    pub const fn expires_at(&self) -> DateTime<Utc> {
        self.expires_at
    }
}

/// Point-in-time capability check, not a reusable action/revocation permit.
pub struct AuthorizedSource {
    actor: Uuid,
    role: SourceRole,
    grant: Uuid,
}

impl Debug for AuthorizedSource {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("AuthorizedSource([REDACTED])")
    }
}

impl AuthorizedSource {
    /// Authenticated actor; subsequent effects must still recheck their grant.
    #[must_use]
    pub const fn actor_id(&self) -> Uuid {
        self.actor
    }
    /// Current immutable registered actor role.
    #[must_use]
    pub const fn role(&self) -> SourceRole {
        self.role
    }
    /// Nonsecret grant identity.
    #[must_use]
    pub const fn grant_id(&self) -> Uuid {
        self.grant
    }
}

/// The local owner of durable operational grants and signed-source admission.
pub struct HomewalkAdmissionStore<'registry> {
    pub(super) ledger: SiteEventLedger<'registry>,
    pub(super) context: LocalHomewalkContext,
    pub(super) evidence: Option<std::sync::Arc<dyn super::imports::ImportEvidenceVerifier>>,
}

impl Debug for HomewalkAdmissionStore<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("HomewalkAdmissionStore([REDACTED])")
    }
}

impl<'registry> HomewalkAdmissionStore<'registry> {
    /// Open only the existing explicit local candidate, preserving its append-once
    /// source-policy digest/epoch. No production authority fallback is introduced.
    ///
    /// # Errors
    /// Rejects invalid scope, nonlocal DB, incompatible source policy or storage failures.
    pub async fn open_local_candidate(
        database_url: &str,
        context: LocalHomewalkContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, Error> {
        Self::open_local_candidate_typed(database_url, context, registry, policy)
            .await
            .map_err(|_| Error::InvalidConfiguration)
    }

    /// Preserve canonical construction errors for explicit local operator output.
    /// The original public constructor retains its existing failure mapping.
    pub(crate) async fn open_local_candidate_typed(
        database_url: &str,
        context: LocalHomewalkContext,
        registry: &'registry [EventSchemaRegistration<'registry>],
        policy: SourceAdmissionPolicySnapshot,
    ) -> Result<Self, SiteEventLedgerError> {
        let ledger = SiteEventLedger::open_local_candidate(
            database_url,
            context
                .event_context(context.operator)
                .map_err(|_| SiteEventLedgerError::InvalidContext)?,
            registry,
            policy,
        )
        .await?;
        Ok(Self {
            ledger,
            context,
            evidence: None,
        })
    }

    /// Trusted local operator issuance; deliberately not an HTTP/client operation.
    /// Each call mints independent entropy and persists only its one-way digest.
    ///
    /// # Errors
    /// Rejects role spoofing, missing/scoped-out actors, robot allowlist escapes,
    /// unsupported roles and nonintegral/out-of-range millisecond TTLs (1 ms..24 h).
    pub async fn issue(
        &mut self,
        actor: Uuid,
        role: SourceRole,
        kind: CapabilityKind,
        ttl: Duration,
    ) -> Result<IssuedCapability, Error> {
        if !uuid7(actor) || !kind.allows_role(role) {
            return Err(Error::AccessDenied);
        }
        if role == SourceRole::Simulator && !self.context.simulated_robots.contains(&actor) {
            return Err(Error::AccessDenied);
        }
        let ttl_ms = i64::try_from(ttl.as_millis()).map_err(|_| Error::InvalidConfiguration)?;
        if !(1..=86_400_000).contains(&ttl_ms) || !ttl.subsec_nanos().is_multiple_of(1_000_000) {
            return Err(Error::InvalidConfiguration);
        }
        let secret = CapabilitySecret::generate()?;
        let digest = secret.fingerprint();
        let id = Uuid::now_v7();
        let transaction = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(
            &transaction,
            &self.context.event_context(self.context.operator)?,
        )
        .await
        .map_err(|_| Error::Database)?;
        let actor_exists = transaction.query_opt("SELECT 1 FROM engram.actors WHERE tenant_id=$1 AND site_id=$2 AND actor_id=$3 AND actor_type=$4",
            &[&self.context.tenant, &self.context.site, &actor, &role.actor_type()]).await.map_err(|_| Error::Database)?.is_some();
        if !actor_exists {
            return Err(Error::AccessDenied);
        }
        let row = transaction.query_one(
            "WITH stamp AS MATERIALIZED (SELECT clock_timestamp() AS at)
             INSERT INTO engram.homewalk_capability_grants
               (grant_id,tenant_id,site_id,actor_id,actor_type,source_role,capability_kind,
                token_sha256,profile_sha256,producer_namespace,purpose,purpose_scope,issuer_actor_id,issued_at,expires_at)
             SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,ARRAY[$11]::text[],$12,at,at+($13::bigint*interval '1 millisecond') FROM stamp
             RETURNING expires_at",
            &[&id,&self.context.tenant,&self.context.site,&actor,&role.actor_type(),&role.as_str(),&kind.as_str(),
              &&digest[..],&&self.context.fingerprint[..],&self.context.producer.as_str(),&self.context.purpose.as_str(),&self.context.operator,&ttl_ms]
        ).await.map_err(|_| Error::Database)?;
        let expires_at = row.get(0);
        transaction.commit().await.map_err(|_| Error::Database)?;
        Ok(IssuedCapability {
            id,
            secret,
            expires_at,
        })
    }

    /// Recheck current durable grant/role/expiry/revocation for a read boundary.
    /// This snapshot cannot authorize a later write or bypass a current Decision.
    ///
    /// # Errors
    /// Missing, expired, revoked or differently scoped/purposed grants are denied.
    pub async fn authorize(
        &mut self,
        secret: &CapabilitySecret,
        kind: CapabilityKind,
    ) -> Result<AuthorizedSource, Error> {
        let transaction = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(
            &transaction,
            &self.context.event_context(self.context.operator)?,
        )
        .await
        .map_err(|_| Error::Database)?;
        let source = authorize_in_transaction(&transaction, &self.context, secret, kind).await?;
        transaction.commit().await.map_err(|_| Error::Database)?;
        Ok(source)
    }

    /// Append one exact signed source Event under its current durable grant.
    /// This records source provenance only: no candidate becomes an accepted
    /// Claim, identity, Belief or permission through this admission boundary.
    /// Authentication precedes body interpretation; revocation and append use
    /// one READ COMMITTED transaction and hold the same lock through commit.
    ///
    /// # Errors
    /// Rejects revoked/expired grants, actor/role/scope/privacy mismatches,
    /// unsupported payload identities, invalid signatures and all hardware IDs.
    pub async fn append_source(
        &mut self,
        secret: &CapabilitySecret,
        kind: CapabilityKind,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.append_profiled_source(secret, kind, wire, SourceProfile::Original)
            .await
    }

    /// Admit an exact signed Event through the explicit additive nine-entry
    /// source profile. Historical five-entry receipts and v1 ingress are unchanged.
    /// Mapping-effect receipts are generated only by the canonical identity owner,
    /// never accepted as caller commands on this seam.
    ///
    /// # Errors
    /// Rejects invalid source roles, revoked grants, forbidden effects, changed
    /// exact bytes, unavailable current policy and invalid signed wire.
    pub async fn append_reviewed_source(
        &mut self,
        secret: &CapabilitySecret,
        kind: CapabilityKind,
        wire: &[u8],
    ) -> Result<EventAppendResult, Error> {
        self.append_profiled_source(secret, kind, wire, SourceProfile::Reviewed)
            .await
    }

    #[allow(
        clippy::too_many_lines,
        reason = "retain the ordered current authorization and exact source admission transaction across explicit profiles"
    )]
    pub(super) async fn append_profiled_source(
        &mut self,
        secret: &CapabilitySecret,
        kind: CapabilityKind,
        wire: &[u8],
        profile: SourceProfile,
    ) -> Result<EventAppendResult, Error> {
        if !matches!(kind, CapabilityKind::Import | CapabilityKind::Review) {
            return Err(Error::AccessDenied);
        }
        let transaction = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(
            &transaction,
            &self.context.event_context(self.context.operator)?,
        )
        .await
        .map_err(|_| Error::Database)?;
        let source = authorize_in_transaction(&transaction, &self.context, secret, kind).await?;
        // E-13 must durably bind simulation provenance and the exact adapter
        // execution before generic robot/outcome payloads can enter this route.
        // An allowlist alone is not that proof; keep this branch unavailable.
        if source.role == SourceRole::Simulator {
            return Err(Error::AccessDenied);
        }
        let reviewed_admission = matches!(profile, SourceProfile::Reviewed)
            .then(|| SchemaAdmission::new(reviewed_source_schema_registrations()))
            .transpose()
            .map_err(|_| Error::InvalidConfiguration)?;
        let admission = reviewed_admission
            .as_ref()
            .unwrap_or(&self.ledger.schema_admission);
        let validated = admission.decode(wire).map_err(|_| Error::InvalidEnvelope)?;
        let event = validated.event();
        if event.source_actor_id.as_slice() != source.actor.as_bytes()
            || event.tenant_id.as_slice() != self.context.tenant.as_bytes()
            || event.site_id.as_slice() != self.context.site.as_bytes()
            || event.privacy_class != self.context.privacy as i32
        {
            return Err(Error::AccessDenied);
        }
        // Non-simulator sources never borrow a robot identity.
        if !event.robot_id.is_empty()
            || !event.robot_boot_id.is_empty()
            || event.source_sequence.is_some()
        {
            return Err(Error::AccessDenied);
        }
        let allowed = match profile {
            SourceProfile::Original => allows_source_payload(source.role, kind, event),
            SourceProfile::Reviewed => allows_reviewed_source_payload(source.role, kind, event),
            SourceProfile::HumanTeaching => {
                super::human_teaching::allows_payload(source.role, kind, event)
            }
            SourceProfile::ImageTeaching => {
                super::image_teaching::allows_payload(source.role, kind, event)
            }
            SourceProfile::ImageIdentity => {
                super::image_identity::allows_payload(source.role, kind, event)
            }
            SourceProfile::ImageCorrection => {
                super::image_correction::allows_payload(source.role, kind, event)
            }
            SourceProfile::Aa9Verification => {
                super::aa9_source::allows_payload(source.role, kind, event)
            }
            SourceProfile::AppVerification => {
                super::app_source::allows_payload(source.role, kind, event)
            }
        };
        if !allowed {
            return Err(Error::AccessDenied);
        }
        if matches!(profile, SourceProfile::HumanTeaching) {
            super::human_teaching::require_scope(&self.context, event)?;
        }
        if matches!(profile, SourceProfile::ImageTeaching) {
            super::image_teaching::require_scope(&self.context, event)?;
        }
        if matches!(profile, SourceProfile::ImageIdentity) {
            super::image_identity::require_scope(&self.context, event)?;
        }
        if matches!(profile, SourceProfile::ImageCorrection) {
            super::image_correction::require_scope(&self.context, event)?;
        }
        let context = self.context.event_context(source.actor)?;
        scope_transaction(&transaction, &context)
            .await
            .map_err(|_| Error::Database)?;
        let result = append_local_candidate_event_in_transaction(
            &transaction,
            admission,
            self.ledger
                .local_candidate
                .as_ref()
                .ok_or(Error::InvalidConfiguration)?,
            &context,
            wire,
        )
        .await
        .map_err(|_| Error::Database)?;
        if matches!(
            profile,
            SourceProfile::HumanTeaching
                | SourceProfile::ImageTeaching
                | SourceProfile::ImageCorrection
                | SourceProfile::ImageIdentity
        ) && matches!(
            result.disposition,
            EventAppendDisposition::Rejected(crate::events::EventAppendReason::IdentityConflict)
        ) {
            return Err(Error::Conflict);
        }
        if !matches!(
            result.disposition,
            EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
        ) {
            return Err(Error::InvalidEnvelope);
        }
        bind_source(&transaction, &self.context, source.grant, &result, wire).await?;
        // Canonical Event/outbox writes may have waited behind storage locks.
        // Expiry is checked again at the final authorization boundary; failure
        // rolls back every write. This is not a reusable post-commit permit.
        authorize_in_transaction(&transaction, &self.context, secret, kind).await?;
        transaction.commit().await.map_err(|_| Error::Database)?;
        Ok(result)
    }

    /// Append an irreversible local grant revocation; exact retries are harmless.
    /// Trusted operator only, not an unguarded public route.
    ///
    /// # Errors
    /// Denies hidden/unknown/profile-mismatched grants; storage failures are bounded.
    pub async fn revoke(&mut self, grant: Uuid) -> Result<(), Error> {
        let transaction = self
            .ledger
            .client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(|_| Error::Database)?;
        scope_transaction(
            &transaction,
            &self.context.event_context(self.context.operator)?,
        )
        .await
        .map_err(|_| Error::Database)?;
        let row = transaction.query_opt("SELECT token_sha256 FROM engram.homewalk_capability_grants WHERE grant_id=$1 AND profile_sha256=$2",
            &[&grant,&&self.context.fingerprint[..]]).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        let digest: Vec<u8> = row.get(0);
        lock(&transaction, &digest).await?;
        transaction.execute("INSERT INTO engram.homewalk_capability_revocations (grant_id,tenant_id,site_id,purpose,purpose_scope,revoked_by_actor_id)
            VALUES ($1,$2,$3,$4,ARRAY[$4]::text[],$5) ON CONFLICT (grant_id) DO NOTHING",
            &[&grant,&self.context.tenant,&self.context.site,&self.context.purpose.as_str(),&self.context.operator]).await.map_err(|_| Error::Database)?;
        transaction.commit().await.map_err(|_| Error::Database)
    }
}

async fn bind_source(
    transaction: &Transaction<'_>,
    context: &LocalHomewalkContext,
    grant: Uuid,
    result: &EventAppendResult,
    wire: &[u8],
) -> Result<(), Error> {
    let event_id = result.event_id.ok_or(Error::Database)?;
    let wire_sha256 = Sha256::digest(wire);
    if matches!(result.disposition, EventAppendDisposition::Accepted(_)) {
        transaction.execute("INSERT INTO engram.homewalk_source_admissions
            (event_id,tenant_id,site_id,grant_id,purpose,purpose_scope,profile_sha256,producer_namespace,wire_sha256)
            VALUES ($1,$2,$3,$4,$5,ARRAY[$5]::text[],$6,$7,$8)",
            &[&event_id,&context.tenant,&context.site,&grant,&context.purpose.as_str(),
              &&context.fingerprint[..],&context.producer.as_str(),&&wire_sha256[..]])
            .await.map_err(|_| Error::Database)?;
    } else {
        // Absence preserves the legacy DUPLICATE receipt without inventing
        // attribution. A present binding must still match this producer.
        let bound = transaction.query_opt("SELECT profile_sha256=$2 AND producer_namespace=$3 AND purpose=$4 AND wire_sha256=$5
            FROM engram.homewalk_source_admissions WHERE event_id=$1",
            &[&event_id,&&context.fingerprint[..],&context.producer.as_str(),&context.purpose.as_str(),&&wire_sha256[..]])
            .await.map_err(|_| Error::Database)?;
        if bound.is_some_and(|row| !row.get::<_, bool>(0)) {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}

/// Private selection; public constructors retain independently closed registries.
#[derive(Clone, Copy)]
pub(super) enum SourceProfile {
    Original,
    Reviewed,
    HumanTeaching,
    ImageTeaching,
    ImageCorrection,
    ImageIdentity,
    Aa9Verification,
    AppVerification,
}

// One closed role ceiling for new ingress and retained source reads. This does
// not include the independently controlled model-registration owner.
pub(super) fn allows_source_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &EventEnvelope,
) -> bool {
    let allowed = match (role, kind) {
        (SourceRole::Capture, CapabilityKind::Import) => {
            vec![evidence_object_schema_registration()]
        }
        (SourceRole::Model, CapabilityKind::Import) => vec![
            candidate_batch_schema_registration(),
            candidate_assessment_schema_registration(),
        ],
        (SourceRole::Bridge, CapabilityKind::Import) => {
            vec![source_verification_schema_registration()]
        }
        (SourceRole::Human, CapabilityKind::Review) => vec![review_schema_registration()],
        _ => return false,
    };
    allowed.iter().any(|r| {
        event.event_type == r.event_type
            && event.schema_version == r.schema_version
            && event
                .payload
                .as_ref()
                .is_some_and(|p| p.type_url == r.payload_type_url)
    })
}

// The new wire profile is explicit; it never changes the five-entry v1 ceiling.
// Immutable SERVICE/HUMAN Actor identity and exact actor/key/event-type permission
// are still independently checked by the grant and current source-policy owners.
pub(super) fn allows_reviewed_source_payload(
    role: SourceRole,
    kind: CapabilityKind,
    event: &EventEnvelope,
) -> bool {
    if allows_source_payload(role, kind, event) {
        return true;
    }
    let registrations = review_input_schema_registrations();
    let allowed = match (role, kind) {
        (SourceRole::Bridge, CapabilityKind::Import) => {
            [Some(&registrations[0]), Some(&registrations[3])]
        }
        (SourceRole::Human, CapabilityKind::Review) => [Some(&registrations[2]), None],
        _ => return false,
    };
    allowed.into_iter().flatten().any(|registration| {
        event.event_type == registration.event_type
            && event.schema_version == registration.schema_version
            && event
                .payload
                .as_ref()
                .is_some_and(|payload| payload.type_url == registration.payload_type_url)
    })
}

pub(super) async fn authorize_in_transaction(
    transaction: &Transaction<'_>,
    context: &LocalHomewalkContext,
    secret: &CapabilitySecret,
    kind: CapabilityKind,
) -> Result<AuthorizedSource, Error> {
    let digest = secret.fingerprint();
    lock(transaction, &digest).await?;
    let row = transaction.query_opt(
        "SELECT g.actor_id,g.source_role,g.grant_id FROM engram.homewalk_capability_grants g
         JOIN engram.actors a ON (a.tenant_id,a.site_id,a.actor_id,a.actor_type)=(g.tenant_id,g.site_id,g.actor_id,g.actor_type)
         WHERE g.token_sha256=$1 AND g.profile_sha256=$2 AND g.capability_kind=$3
           AND g.producer_namespace=$4 AND g.purpose=$5 AND g.issued_at<=clock_timestamp() AND g.expires_at>clock_timestamp()
           AND NOT EXISTS (SELECT 1 FROM engram.homewalk_capability_revocations r WHERE r.grant_id=g.grant_id)",
        &[&&digest[..],&&context.fingerprint[..],&kind.as_str(),&context.producer.as_str(),&context.purpose.as_str()]
    ).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
    let role = SourceRole::from_str(row.get(1)).ok_or(Error::AccessDenied)?;
    let actor = row.get(0);
    if !kind.allows_role(role)
        || (role == SourceRole::Simulator && !context.simulated_robots.contains(&actor))
    {
        return Err(Error::AccessDenied);
    }
    Ok(AuthorizedSource {
        actor,
        role,
        grant: row.get(2),
    })
}

pub(super) async fn lock(transaction: &Transaction<'_>, digest: &[u8]) -> Result<(), Error> {
    let prefix: [u8; 8] = digest
        .get(..8)
        .ok_or(Error::Database)?
        .try_into()
        .map_err(|_| Error::Database)?;
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock($1::bigint)",
            &[&i64::from_be_bytes(prefix)],
        )
        .await
        .map_err(|_| Error::Database)?;
    Ok(())
}

fn uuid7(id: Uuid) -> bool {
    id.get_version_num() == 7 && id.get_variant() == uuid::Variant::RFC4122
}
