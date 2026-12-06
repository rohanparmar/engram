//! Concrete `PostgreSQL` Claim-store adapter.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use engram_core::claim::{
    AuthorityEpoch, AuthorityId, AuthorityReceipt, Capability, Claim, ClaimProposition,
    ClaimProvenance, ClaimScope, ClaimStatus, EmbodimentConstraints, EmbodimentRequirement,
    ExactDuration, ExactTimestamp, FiniteFloat, GeometryValue, ModelId, ModelProvenance, NewClaim,
    Predicate, PrivacyClass, Proposer, ProposerVersion, RecordedTime, Region2DValue, Region3DValue,
    ScalarBytes, ScalarKind, ScalarText, ScalarValue, ScopeDimensions, ScopeId, SpatialPoseValue,
    StructuredValue, Unit, WorldValidInterval,
};
use engram_core::entity::{ActorId, ClaimId, EntityId, EventId, Probability, ScopeValue, SiteId};
use engram_core::proto::{
    geometry, scalar_value, EmbodimentRequirement as ProtoEmbodimentRequirement,
    ScalarValue as ProtoScalarValue,
};
use prost::Message;
use prost_types::{value::Kind, ListValue, Struct, Value};
use serde_json::{Number as JsonNumber, Value as JsonValue};
use sha2::{Digest, Sha256};
use tokio_postgres::config::Host;
use tokio_postgres::error::SqlState;
use tokio_postgres::{Client, Config, NoTls, Row, Transaction};
use uuid::Uuid;

#[allow(
    unused_imports,
    reason = "the M2-008 correction module consumes this crate-internal Postgres seam"
)]
pub(crate) use super::edges::{
    append_claim_evidence_relation_in_transaction, append_claim_relation_in_transaction,
};

use super::{
    CanonicalClaimPage, ClaimAppendReceipt, ClaimAppendStatus, ClaimCursor, ClaimStoreContext,
    ClaimStoreError, PageLimit,
};

macro_rules! canonical_claim_select_columns {
    () => {
        "claim_contract_version, claim_id, tenant_id, site_id,
            subject_entity_id, predicate, value_kind::text, value_protobuf,
            value_sha256, unit, valid_from_seconds, valid_from_nanos,
            valid_until_seconds, valid_until_nanos, source_event_id,
            proposed_by_actor_id, proposer_type, proposer_version, model_id,
            model_content_hash, input_hash, prompt_hash, initial_confidence,
            organization_scope_id, household_scope_id, user_scope_id,
            robot_scope_id, task_scope_id, purpose_scope,
            scope_valid_from_seconds, scope_valid_from_nanos,
            scope_valid_until_seconds, scope_valid_until_nanos,
            visibility_groups, privacy_class::text, status::text, metadata,
            embodiment_requirement_protobufs, embodiment_requirement_sha256s,
            authority_id, authority_epoch::text, append_request_sha256,
            recorded_at_seconds, recorded_at_nanos,
            object_entity_id, scalar_text, scalar_integer, scalar_float,
            scalar_boolean, scalar_timestamp,
            CASE WHEN scalar_duration IS NULL THEN NULL
                 ELSE round(extract(epoch FROM scalar_duration) * 1000000)::text END,
            CASE WHEN scalar_geometry IS NULL THEN NULL
                 ELSE public.ST_AsBinary(scalar_geometry, 'XDR') END,
            extension_value, scalar_bytes"
    };
}

pub(crate) use canonical_claim_select_columns;

/// Exact ordered row projection consumed by [`canonical_claim_from_row`].
///
/// Transaction-local adapters may embed this projection in a scoped query and
/// reuse the canonical v1 decoder without paging through [`ClaimStore`].
pub const CANONICAL_CLAIM_SELECT_COLUMNS: &str = canonical_claim_select_columns!();

const GET_CLAIM_SQL: &str = concat!(
    "SELECT ",
    canonical_claim_select_columns!(),
    "
     FROM engram.claims
     WHERE claim_id = $1
       AND tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()"
);

const LIST_CLAIMS_SQL: &str = concat!(
    "SELECT ",
    canonical_claim_select_columns!(),
    "
     FROM engram.claims
     WHERE tenant_id = engram.current_tenant_id()
       AND site_id = engram.current_site_id()
       AND claim_contract_version = 1
       AND ($1::uuid IS NULL OR claim_id > $1)
     ORDER BY claim_id
     LIMIT $2"
);

const INSERT_CLAIM_SQL: &str = "INSERT INTO engram.claims (
        claim_id, tenant_id, site_id, subject_entity_id, predicate,
        value_kind, value_protobuf, value_sha256, object_entity_id,
        scalar_text, scalar_integer, scalar_float, scalar_boolean,
        scalar_timestamp, scalar_duration, scalar_geometry, extension_value,
        scalar_bytes, unit, valid_time, source_event_id,
        proposed_by_actor_id, proposer_type, proposer_version, model_id,
        model_content_hash, input_hash, prompt_hash, initial_confidence,
        organization_scope_id,
        household_scope_id, user_scope_id, robot_scope_id, task_scope_id,
        purpose_scope, scope_time, visibility_groups, privacy_class, status,
        metadata, embodiment_requirement_protobufs,
        embodiment_requirement_sha256s, authority_id, authority_epoch,
        append_request_sha256, claim_contract_version,
        valid_from_seconds, valid_from_nanos, valid_until_seconds,
        valid_until_nanos, scope_valid_from_seconds, scope_valid_from_nanos,
        scope_valid_until_seconds, scope_valid_until_nanos
     ) VALUES (
        $1, $2, $3, $4, $5,
        $6::text::engram.claim_value_kind, $7, $8, $9,
        $10, $11, $12, $13,
        CASE WHEN $14::bigint IS NULL THEN NULL
             ELSE engram.protobuf_timestamp_projection($14, $15) END,
        CASE WHEN $16::text IS NULL THEN NULL ELSE $16::interval END,
        CASE WHEN $17::text IS NULL THEN NULL
             ELSE public.ST_GeomFromText($17::text) END,
        $18, $19, $20,
        tstzrange(
            engram.protobuf_timestamp_projection($21, $22),
            CASE WHEN $23::bigint IS NULL THEN NULL
                 ELSE engram.protobuf_timestamp_upper_projection($23, $24) END,
            '[)'
        ),
        $25, $26, $27, $28, $29, $30, $31, $32, $33,
        $34, $35, $36, $37, $38, $39,
        CASE WHEN $40::bigint IS NULL THEN NULL ELSE tstzrange(
            engram.protobuf_timestamp_projection($40, $41),
            CASE WHEN $42::bigint IS NULL THEN NULL
                 ELSE engram.protobuf_timestamp_upper_projection($42, $43) END,
            '[)'
        ) END,
        $44, $45::text::engram.privacy_class,
        $46::text::engram.claim_status,
        $47, $48, $49, $50, $51::text::numeric, $52, 1,
        $21, $22, $23, $24, $40, $41, $42, $43
     )
     ON CONFLICT (claim_id) DO NOTHING
     RETURNING recorded_at_seconds, recorded_at_nanos, append_request_sha256";

/// Persistent append-only Claim store.
pub struct ClaimStore {
    pub(crate) client: Client,
    pub(crate) context: ClaimStoreContext,
}

impl ClaimStore {
    /// Opens the explicit no-TLS local-development candidate.
    ///
    /// # Errors
    ///
    /// Rejects non-loopback database endpoints and connection failures.
    pub async fn open_local_candidate(
        database_url: &str,
        context: ClaimStoreContext,
    ) -> Result<Self, ClaimStoreError> {
        let config = local_database_config(database_url)?;
        let (client, connection) = config
            .connect(NoTls)
            .await
            .map_err(|_| ClaimStoreError::Database)?;
        tokio::spawn(async move {
            let _ = connection.await;
        });
        Ok(Self { client, context })
    }

    /// Appends one immutable Claim or returns the original receipt for an exact retry.
    ///
    /// # Errors
    ///
    /// Rejects cross-scope input, hidden or stale parents, and Claim-ID reuse
    /// with different content without exposing identifiers or values.
    pub async fn append_claim(
        &mut self,
        candidate: &NewClaim,
    ) -> Result<ClaimAppendReceipt, ClaimStoreError> {
        let context = self.context.clone();
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &context).await?;
        let receipt = Self::append_claim_in_transaction(&transaction, &context, candidate).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(receipt)
    }

    /// Appends one immutable Claim inside an already scoped caller-owned transaction.
    ///
    /// The caller owns transaction isolation and commit/rollback.
    ///
    /// # Errors
    ///
    /// Returns the same failures as [`Self::append_claim`].
    #[allow(
        clippy::too_many_lines,
        reason = "one transaction binds every normalized v1 Claim field atomically"
    )]
    pub(crate) async fn append_claim_in_transaction(
        transaction: &Transaction<'_>,
        context: &ClaimStoreContext,
        candidate: &NewClaim,
    ) -> Result<ClaimAppendReceipt, ClaimStoreError> {
        Self::require_candidate_context(context, candidate)?;
        let expected_digest = candidate.append_fingerprint().into_bytes();
        let claim_id = claim_uuid(candidate.claim_id());
        lock_scoped_claim_id(transaction, context.tenant_id, context.site_id, claim_id).await?;

        // Retry classification deliberately precedes current Entity guards: a
        // once-valid endpoint may have been merged after the original append.
        if let Some(receipt) = classify_existing(transaction, claim_id, expected_digest).await? {
            return Ok(receipt);
        }

        let scope = candidate.scope();
        let site_id = site_uuid(scope.site_id());
        let source_event_id = event_uuid(candidate.provenance().source_event_id());
        let proposer_actor_id = actor_uuid(candidate.provenance().proposed_by_actor_id());
        require_visible_ids(transaction, ScopedParent::Site, &BTreeSet::from([site_id])).await?;
        let event_ids = BTreeSet::from([source_event_id]);
        require_visible_ids(transaction, ScopedParent::Event, &event_ids).await?;
        require_visible_ids(transaction, ScopedParent::EventAdmission, &event_ids).await?;
        require_visible_ids(
            transaction,
            ScopedParent::Actor,
            &BTreeSet::from([proposer_actor_id]),
        )
        .await?;
        let proposition = candidate.proposition();
        let mut entity_ids = BTreeSet::from([entity_uuid(proposition.subject())]);
        if let ScalarValue::Entity(object) = proposition.value() {
            entity_ids.insert(entity_uuid(*object));
        }
        require_visible_ids(transaction, ScopedParent::CurrentEntity, &entity_ids).await?;

        let projection = ScalarProjection::from_value(proposition.value())?;
        let value_kind = projection.kind;
        let value_protobuf = projection.protobuf;
        let value_sha256 = projection.sha256;
        let object_entity_id = projection.entity_id;
        let scalar_text = projection.text;
        let scalar_integer = projection.integer;
        let scalar_float = projection.float;
        let scalar_boolean = projection.boolean;
        let scalar_timestamp_seconds = projection.timestamp_seconds;
        let scalar_timestamp_nanos = projection.timestamp_nanos;
        let scalar_duration = projection.duration;
        let scalar_geometry = projection.geometry_wkt;
        let extension_value = projection.json;
        let scalar_bytes = projection.bytes;
        let unit = proposition.unit().map(|value| value.as_str().to_owned());
        let valid_time = candidate.valid_time();
        let valid_from_seconds = valid_time.start().seconds();
        let valid_from_nanos = timestamp_nanos(valid_time.start())?;
        let valid_until_seconds = valid_time.end().map(ExactTimestamp::seconds);
        let valid_until_nanos = valid_time.end().map(timestamp_nanos).transpose()?;
        let proposer = candidate.provenance().proposer();
        let proposer_type = proposer.proposer_type().as_str();
        let proposer_version = proposer.version().as_str();
        let model_id = proposer
            .model()
            .map(|model| Uuid::from_bytes(model.model_id().into_bytes()).to_string());
        let model_content_hash = proposer
            .model()
            .map(|model| model.content_hash().into_bytes().to_vec());
        let input_hash = proposer
            .model()
            .map(|model| model.input_hash().into_bytes().to_vec());
        let prompt_hash = proposer
            .model()
            .map(|model| model.prompt_hash().into_bytes().to_vec());
        let initial_confidence = candidate.initial_confidence().get();
        let dimensions = scope.dimensions();
        let tenant_id = scope_uuid(scope.tenant_id());
        let organization_scope_id = dimensions.organization_id().map(scope_uuid);
        let household_scope_id = dimensions.household_id().map(scope_uuid);
        let user_scope_id = dimensions.user_id().map(scope_uuid);
        let robot_scope_id = dimensions.robot_id().map(scope_uuid);
        let task_scope_id = dimensions.task_id().map(scope_uuid);
        let purpose_scope = vec![scope.purpose().as_str().to_owned()];
        let scope_valid_from_seconds = scope.valid_time().map(|value| value.start().seconds());
        let scope_valid_from_nanos = scope
            .valid_time()
            .map(|value| timestamp_nanos(value.start()))
            .transpose()?;
        let scope_valid_until_seconds = scope
            .valid_time()
            .and_then(WorldValidInterval::end)
            .map(ExactTimestamp::seconds);
        let scope_valid_until_nanos = scope
            .valid_time()
            .and_then(WorldValidInterval::end)
            .map(timestamp_nanos)
            .transpose()?;
        let visibility_groups = scope
            .visibility_groups()
            .map(|value| value.as_str().to_owned())
            .collect::<Vec<_>>();
        let privacy_class = scope.privacy().as_str();
        let status = candidate.status().as_str();
        let metadata = struct_to_json(candidate.metadata().as_struct());
        let embodiment_requirement_protobufs = candidate
            .embodiment_constraints()
            .requirements()
            .map(EmbodimentRequirement::draft_protobuf_bytes)
            .collect::<Vec<_>>();
        let embodiment_requirement_sha256s = embodiment_requirement_protobufs
            .iter()
            .map(|wire| Sha256::digest(wire).to_vec())
            .collect::<Vec<_>>();
        let authority_receipt = candidate.authority_receipt();
        let authority_id = authority_receipt.map(|value| authority_uuid(value.authority_id()));
        let authority_epoch = authority_receipt.map(|value| value.epoch().get().to_string());
        let append_request_sha256 = expected_digest.to_vec();
        let inserted = transaction
            .query_opt(
                INSERT_CLAIM_SQL,
                &[
                    &claim_id,
                    &tenant_id,
                    &site_id,
                    &entity_uuid(proposition.subject()),
                    &proposition.predicate().as_str(),
                    &value_kind,
                    &value_protobuf,
                    &value_sha256,
                    &object_entity_id,
                    &scalar_text,
                    &scalar_integer,
                    &scalar_float,
                    &scalar_boolean,
                    &scalar_timestamp_seconds,
                    &scalar_timestamp_nanos,
                    &scalar_duration,
                    &scalar_geometry,
                    &extension_value,
                    &scalar_bytes,
                    &unit,
                    &valid_from_seconds,
                    &valid_from_nanos,
                    &valid_until_seconds,
                    &valid_until_nanos,
                    &source_event_id,
                    &proposer_actor_id,
                    &proposer_type,
                    &proposer_version,
                    &model_id,
                    &model_content_hash,
                    &input_hash,
                    &prompt_hash,
                    &initial_confidence,
                    &organization_scope_id,
                    &household_scope_id,
                    &user_scope_id,
                    &robot_scope_id,
                    &task_scope_id,
                    &purpose_scope,
                    &scope_valid_from_seconds,
                    &scope_valid_from_nanos,
                    &scope_valid_until_seconds,
                    &scope_valid_until_nanos,
                    &visibility_groups,
                    &privacy_class,
                    &status,
                    &metadata,
                    &embodiment_requirement_protobufs,
                    &embodiment_requirement_sha256s,
                    &authority_id,
                    &authority_epoch,
                    &append_request_sha256,
                ],
            )
            .await
            .map_err(map_db_error)?;

        let receipt = if let Some(row) = inserted {
            let recorded_at = recorded_time_from_columns(&row, 0, 1)?;
            let stored_digest = digest_from_row(&row, 2)?;
            if stored_digest != expected_digest {
                return Err(ClaimStoreError::InvalidStoredState);
            }
            ClaimAppendReceipt::new(
                ClaimAppendStatus::Accepted,
                Claim::record(candidate.clone(), recorded_at),
                stored_digest,
            )
        } else {
            classify_existing(transaction, claim_id, expected_digest)
                .await?
                .ok_or(ClaimStoreError::Conflict)?
        };
        Ok(receipt)
    }

    /// Retrieves one v1 Claim visible in the authenticated transaction scope.
    /// A visible legacy-v0 ID fails closed because no exact typed value exists.
    ///
    /// # Errors
    ///
    /// Fails closed for malformed or legacy stored state.
    pub async fn get_canonical_claim(
        &mut self,
        claim_id: ClaimId,
    ) -> Result<Option<Claim>, ClaimStoreError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let claim = Self::get_canonical_claim_in_transaction(&transaction, claim_id).await?;
        transaction.commit().await.map_err(map_db_error)?;
        Ok(claim)
    }

    /// Retrieves one visible canonical-v1 Claim in a caller-owned scoped transaction.
    ///
    /// Hidden and absent rows remain indistinguishable as `None`; visible
    /// legacy-v0 or malformed rows fail closed. The caller owns transaction
    /// isolation and commit/rollback.
    ///
    /// # Errors
    ///
    /// Returns the same malformed-state and database failures as
    /// [`Self::get_canonical_claim`].
    pub(crate) async fn get_canonical_claim_in_transaction(
        transaction: &Transaction<'_>,
        claim_id: ClaimId,
    ) -> Result<Option<Claim>, ClaimStoreError> {
        let row = transaction
            .query_opt(GET_CLAIM_SQL, &[&claim_uuid(claim_id)])
            .await
            .map_err(map_db_error)?;
        row.as_ref().map(claim_from_row).transpose()
    }

    /// Lists one deterministic bounded page of canonical v1 Claims in Claim-ID order.
    /// Legacy-v0 rows are intentionally excluded instead of being synthesized.
    ///
    /// # Errors
    ///
    /// Fails closed if any visible row cannot be rehydrated exactly.
    pub async fn list_canonical_claims(
        &mut self,
        cursor: Option<ClaimCursor>,
        limit: PageLimit,
    ) -> Result<CanonicalClaimPage, ClaimStoreError> {
        let transaction = self.client.transaction().await.map_err(map_db_error)?;
        scope_transaction(&transaction, &self.context).await?;
        let cursor = cursor.map(|value| claim_uuid(value.0));
        let fetch_limit = i64::from(limit.get()) + 1;
        let mut rows = transaction
            .query(LIST_CLAIMS_SQL, &[&cursor, &fetch_limit])
            .await
            .map_err(map_db_error)?;
        let has_next_page = rows.len() > usize::from(limit.get());
        if has_next_page {
            rows.truncate(usize::from(limit.get()));
        }
        let claims = rows
            .iter()
            .map(claim_from_row)
            .collect::<Result<Vec<Claim>, _>>()?;
        let next_cursor = if has_next_page {
            claims
                .last()
                .map(|claim: &Claim| ClaimCursor::new(claim.claim_id()))
        } else {
            None
        };
        transaction.commit().await.map_err(map_db_error)?;
        Ok(CanonicalClaimPage::new(claims, next_cursor))
    }

    fn require_candidate_context(
        context: &ClaimStoreContext,
        candidate: &NewClaim,
    ) -> Result<(), ClaimStoreError> {
        let scope = candidate.scope();
        if scope_uuid(scope.tenant_id()) != context.tenant_id
            || site_uuid(scope.site_id()) != context.site_id
            || actor_uuid(candidate.provenance().proposed_by_actor_id()) != context.actor_id
            || scope.purpose().as_str() != context.purpose
            || structured_contains_negative_zero(candidate.metadata().as_struct())
        {
            return Err(ClaimStoreError::InvalidRequest);
        }
        Ok(())
    }
}

pub(crate) async fn scope_transaction(
    transaction: &Transaction<'_>,
    context: &ClaimStoreContext,
) -> Result<(), ClaimStoreError> {
    transaction
        .batch_execute("SET LOCAL ROLE engram_app")
        .await
        .map_err(map_db_error)?;
    transaction
        .query_one(
            "SELECT
                set_config('engram.tenant_id', $1, true),
                set_config('engram.site_id', $2, true),
                set_config('engram.actor_id', $3, true),
                set_config('engram.purpose', $4, true)",
            &[
                &context.tenant_id.to_string(),
                &context.site_id.to_string(),
                &context.actor_id.to_string(),
                &context.purpose,
            ],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

async fn lock_scoped_claim_id(
    transaction: &Transaction<'_>,
    tenant_id: Uuid,
    site_id: Uuid,
    claim_id: Uuid,
) -> Result<(), ClaimStoreError> {
    transaction
        .query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended(
                $1::uuid::text || ':' || $2::uuid::text || ':' || $3::uuid::text,
                0
            ))",
            &[&tenant_id, &site_id, &claim_id],
        )
        .await
        .map_err(map_db_error)?;
    Ok(())
}

/// Parses a local database connection string and validates every host before dialing.
/// # Errors
/// Rejects invalid configuration and non-local plaintext endpoints.
pub fn local_database_config(database_url: &str) -> Result<Config, ClaimStoreError> {
    let config = Config::from_str(database_url).map_err(|_| ClaimStoreError::Database)?;
    let hosts_are_local = !config.get_hosts().is_empty()
        && config.get_hosts().iter().all(|host| match host {
            Host::Tcp(hostname) => hostname
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback()),
            #[cfg(unix)]
            Host::Unix(_) => true,
        });
    let addresses_are_local = config.get_hostaddrs().iter().all(IpAddr::is_loopback);
    if !hosts_are_local || !addresses_are_local {
        return Err(ClaimStoreError::LocalDatabaseRequired);
    }
    Ok(config)
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "map_err requires ownership while diagnostics remain deliberately redacted"
)]
pub(crate) fn map_db_error(error: tokio_postgres::Error) -> ClaimStoreError {
    match error.code() {
        Some(&SqlState::UNIQUE_VIOLATION) => ClaimStoreError::Conflict,
        Some(
            &SqlState::FOREIGN_KEY_VIOLATION
            | &SqlState::CHECK_VIOLATION
            | &SqlState::NOT_NULL_VIOLATION,
        ) => ClaimStoreError::InvalidRequest,
        _ => ClaimStoreError::Database,
    }
}

#[derive(Clone, Copy)]
pub(super) enum ScopedParent {
    Actor,
    CanonicalClaim,
    CurrentEntity,
    Event,
    EventAdmission,
    Site,
}

impl ScopedParent {
    const fn query(self) -> &'static str {
        match self {
            Self::Actor => {
                "SELECT actor_id FROM engram.actors
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND actor_id = ANY($1::uuid[])"
            }
            Self::CanonicalClaim => {
                "SELECT claim_id FROM engram.claims
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND claim_id = ANY($1::uuid[])
                   AND claim_contract_version = 1
                 ORDER BY claim_id"
            }
            Self::CurrentEntity => {
                "SELECT entity_id FROM engram.entities
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND entity_id = ANY($1::uuid[])
                   AND status <> 'MERGED'
                 ORDER BY entity_id
                 FOR SHARE"
            }
            Self::Event => {
                "SELECT event_id FROM engram.events
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = ANY($1::uuid[])"
            }
            Self::EventAdmission => {
                "SELECT event_id FROM engram.event_admission_records
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND event_id = ANY($1::uuid[])"
            }
            Self::Site => {
                "SELECT site_id FROM engram.sites
                 WHERE tenant_id = engram.current_tenant_id()
                   AND site_id = engram.current_site_id()
                   AND site_id = ANY($1::uuid[])
                   AND retired_at IS NULL"
            }
        }
    }
}

pub(super) async fn require_visible_ids(
    transaction: &Transaction<'_>,
    parent: ScopedParent,
    expected: &BTreeSet<Uuid>,
) -> Result<(), ClaimStoreError> {
    if expected.is_empty() {
        return Ok(());
    }
    let requested = expected.iter().copied().collect::<Vec<_>>();
    let visible = transaction
        .query(parent.query(), &[&requested])
        .await
        .map_err(map_db_error)?
        .iter()
        .map(|row| {
            row.try_get::<_, Uuid>(0)
                .map_err(|_| ClaimStoreError::InvalidStoredState)
        })
        .collect::<Result<BTreeSet<_>, _>>()?;
    if &visible == expected {
        Ok(())
    } else {
        Err(ClaimStoreError::NotFound)
    }
}

async fn classify_existing(
    transaction: &Transaction<'_>,
    claim_id: Uuid,
    expected_digest: [u8; 32],
) -> Result<Option<ClaimAppendReceipt>, ClaimStoreError> {
    let Some(row) = transaction
        .query_opt(GET_CLAIM_SQL, &[&claim_id])
        .await
        .map_err(map_db_error)?
    else {
        return Ok(None);
    };
    let version = row
        .try_get::<_, i16>(0)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    if version != 1 {
        return Err(ClaimStoreError::Conflict);
    }
    let stored_digest = digest_from_row(&row, 41)?;
    if stored_digest != expected_digest {
        return Err(ClaimStoreError::Conflict);
    }
    let claim = claim_from_row(&row)?;
    if claim.append_fingerprint().as_bytes() != &stored_digest {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    Ok(Some(ClaimAppendReceipt::new(
        ClaimAppendStatus::Duplicate,
        claim,
        stored_digest,
    )))
}

#[allow(
    clippy::too_many_lines,
    reason = "rehydration validates every normalized v1 Claim field and receipt"
)]
pub(crate) fn claim_from_row(row: &Row) -> Result<Claim, ClaimStoreError> {
    if row
        .try_get::<_, i16>(0)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        != 1
    {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let claim_id = row_uuid(row, 1).and_then(core_claim_id)?;
    let tenant_id = row_uuid(row, 2).and_then(core_scope_id)?;
    let site_id = row_uuid(row, 3).and_then(core_site_id)?;
    let subject = row_uuid(row, 4).and_then(core_entity_id)?;
    let predicate = row
        .try_get::<_, String>(5)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| Predicate::new(value).map_err(|_| ClaimStoreError::InvalidStoredState))?;
    let stored_kind = row
        .try_get::<_, String>(6)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let value_protobuf = row
        .try_get::<_, Vec<u8>>(7)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let value = decode_scalar_value(&value_protobuf)?;
    if stored_kind != scalar_kind_name(value.kind()) {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let value_digest = digest_from_row(row, 8)?;
    if value.sha256().as_bytes() != &value_digest {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    validate_scalar_projection(row, &value)?;
    let unit = row
        .try_get::<_, Option<String>>(9)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(Unit::new)
        .transpose()
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let valid_time = required_interval_from_columns(row, 10, 11, 12, 13)?;
    let source_event_id = row_uuid(row, 14).and_then(core_event_id)?;
    let proposed_by_actor_id = row_uuid(row, 15).and_then(core_actor_id)?;
    let proposer_type = row
        .try_get::<_, String>(16)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let proposer_version = row
        .try_get::<_, String>(17)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| {
            ProposerVersion::new(value).map_err(|_| ClaimStoreError::InvalidStoredState)
        })?;
    let model_id = row
        .try_get::<_, Option<String>>(18)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let model_content_hash = optional_digest_from_row(row, 19)?;
    let input_hash = optional_digest_from_row(row, 20)?;
    let prompt_hash = optional_digest_from_row(row, 21)?;
    let proposer = proposer_from_columns(
        &proposer_type,
        proposer_version,
        model_id,
        model_content_hash,
        input_hash,
        prompt_hash,
    )?;
    let initial_confidence = row
        .try_get::<_, f64>(22)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| {
            Probability::new(value).map_err(|_| ClaimStoreError::InvalidStoredState)
        })?;
    let dimensions = ScopeDimensions::new(
        tenant_id,
        optional_scope_id_from_row(row, 23)?,
        optional_scope_id_from_row(row, 24)?,
        optional_scope_id_from_row(row, 25)?,
        optional_scope_id_from_row(row, 26)?,
        optional_scope_id_from_row(row, 27)?,
    );
    let purposes = row
        .try_get::<_, Vec<String>>(28)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let [purpose]: [String; 1] = purposes
        .try_into()
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let purpose = ScopeValue::new(purpose).map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let scope_valid_time = optional_interval_from_columns(row, 29, 30, 31, 32)?;
    let visibility_groups = row
        .try_get::<_, Vec<String>>(33)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .into_iter()
        .map(|value| ScopeValue::new(value).map_err(|_| ClaimStoreError::InvalidStoredState))
        .collect::<Result<Vec<_>, _>>()?;
    let privacy = row
        .try_get::<_, String>(34)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| parse_privacy_class(&value))?;
    let status = row
        .try_get::<_, String>(35)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(|value| parse_claim_status(&value))?;
    let metadata = row
        .try_get::<_, JsonValue>(36)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
        .and_then(json_to_struct)
        .and_then(|value| {
            StructuredValue::new(value).map_err(|_| ClaimStoreError::InvalidStoredState)
        })?;
    let embodiment_requirement_protobufs = row
        .try_get::<_, Vec<Vec<u8>>>(37)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let embodiment_requirement_sha256s = row
        .try_get::<_, Vec<Vec<u8>>>(38)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let embodiment_constraints = decode_embodiment_constraints(
        embodiment_requirement_protobufs,
        embodiment_requirement_sha256s,
    )?;
    let authority_id = row
        .try_get::<_, Option<Uuid>>(39)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let authority_epoch = row
        .try_get::<_, Option<String>>(40)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let authority_receipt = match (authority_id, authority_epoch) {
        (None, None) => None,
        (Some(authority_id), Some(authority_epoch)) => Some(AuthorityReceipt::new(
            core_authority_id(authority_id)?,
            AuthorityEpoch::new(
                authority_epoch
                    .parse::<u64>()
                    .map_err(|_| ClaimStoreError::InvalidStoredState)?,
            ),
        )),
        _ => return Err(ClaimStoreError::InvalidStoredState),
    };
    let append_request_sha256 = digest_from_row(row, 41)?;
    let recorded_at = recorded_time_from_columns(row, 42, 43)?;
    let proposition = ClaimProposition::new(subject, predicate, value, unit);
    let provenance = ClaimProvenance::new(source_event_id, proposed_by_actor_id, proposer);
    let scope = ClaimScope::new(
        site_id,
        dimensions,
        purpose,
        scope_valid_time,
        visibility_groups,
        privacy,
    )
    .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let append_content = NewClaim::new(
        claim_id,
        proposition,
        valid_time,
        provenance,
        scope,
        embodiment_constraints,
        authority_receipt,
        initial_confidence,
        status,
        metadata,
    )
    .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    if append_content.append_fingerprint().as_bytes() != &append_request_sha256 {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    Ok(Claim::record(append_content, recorded_at))
}

/// Rehydrates one exact canonical-v1 Claim from
/// [`CANONICAL_CLAIM_SELECT_COLUMNS`] in its declared order.
///
/// # Errors
///
/// Fails closed when the row is legacy, malformed, lossy, or inconsistent
/// with its canonical typed projections and receipts.
pub fn canonical_claim_from_row(row: &Row) -> Result<Claim, ClaimStoreError> {
    claim_from_row(row)
}

fn validate_scalar_projection(row: &Row, value: &ScalarValue) -> Result<(), ClaimStoreError> {
    let entity = row
        .try_get::<_, Option<Uuid>>(44)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let text = row
        .try_get::<_, Option<String>>(45)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let integer = row
        .try_get::<_, Option<i64>>(46)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let float = row
        .try_get::<_, Option<f64>>(47)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let boolean = row
        .try_get::<_, Option<bool>>(48)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let timestamp = row
        .try_get::<_, Option<DateTime<Utc>>>(49)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let duration_microseconds = row
        .try_get::<_, Option<String>>(50)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(|value| {
            value
                .parse::<i64>()
                .map_err(|_| ClaimStoreError::InvalidStoredState)
        })
        .transpose()?;
    let geometry = row
        .try_get::<_, Option<Vec<u8>>>(51)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let json = row
        .try_get::<_, Option<JsonValue>>(52)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let bytes = row
        .try_get::<_, Option<Vec<u8>>>(53)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let populated = [
        entity.is_some(),
        text.is_some(),
        integer.is_some(),
        float.is_some(),
        boolean.is_some(),
        timestamp.is_some(),
        duration_microseconds.is_some(),
        geometry.is_some(),
        json.is_some(),
        bytes.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    let matches = match value {
        ScalarValue::Entity(value) => populated == 1 && entity == Some(entity_uuid(*value)),
        ScalarValue::String(value) => populated == 1 && text.as_deref() == Some(value.as_str()),
        ScalarValue::Integer(value) => populated == 1 && integer == Some(*value),
        ScalarValue::Float(value) => {
            populated == 1 && float.is_some_and(|stored| stored.to_bits() == value.to_bits())
        }
        ScalarValue::Boolean(value) => populated == 1 && boolean == Some(*value),
        ScalarValue::Timestamp(value) => {
            populated == 1 && timestamp == Some(timestamp_projection(*value)?)
        }
        ScalarValue::Duration(value) => {
            populated == 1
                && duration_microseconds == Some(duration_projection_microseconds(*value)?)
        }
        ScalarValue::SpatialPose(_) => populated == 0,
        ScalarValue::Json(value) => {
            populated == 1 && json == Some(struct_to_json(value.as_struct()))
        }
        ScalarValue::Bytes(value) => populated == 1 && bytes.as_deref() == Some(value.as_slice()),
        ScalarValue::Geometry(value) => {
            populated == 1
                && geometry
                    .as_ref()
                    .is_some_and(|stored| geometry_projection_matches(value, stored))
        }
    };
    if matches {
        Ok(())
    } else {
        Err(ClaimStoreError::InvalidStoredState)
    }
}

pub(super) fn timestamp_projection(
    value: ExactTimestamp,
) -> Result<DateTime<Utc>, ClaimStoreError> {
    DateTime::from_timestamp(value.seconds(), value.nanos() / 1_000 * 1_000)
        .ok_or(ClaimStoreError::InvalidStoredState)
}

fn duration_projection_microseconds(value: ExactDuration) -> Result<i64, ClaimStoreError> {
    value
        .seconds()
        .checked_mul(1_000_000)
        .and_then(|seconds| seconds.checked_add(i64::from(value.nanos() / 1_000)))
        .ok_or(ClaimStoreError::InvalidStoredState)
}

fn geometry_projection_matches(value: &GeometryValue, stored: &[u8]) -> bool {
    let mut wire = BigEndianWkb::new(stored);
    if wire.byte_order() != Some(0) {
        return false;
    }
    let matches = match value {
        GeometryValue::Region2D(value) => {
            let [x, y, width, height] = value.values();
            let maximum_x = x + width;
            let maximum_y = y + height;
            wire.u32() == Some(3)
                && wire.u32() == Some(1)
                && wire.u32() == Some(5)
                && wire.point(&[x, y])
                && wire.point(&[maximum_x, y])
                && wire.point(&[maximum_x, maximum_y])
                && wire.point(&[x, maximum_y])
                && wire.point(&[x, y])
        }
        GeometryValue::Region3D(value) => {
            let geometry_type = wire.u32();
            matches!(geometry_type, Some(1002 | 0x8000_0002))
                && wire.u32() == Some(2)
                && wire.point(&value.minimum_m())
                && wire.point(&value.maximum_m())
        }
    };
    matches && wire.is_empty()
}

struct BigEndianWkb<'a> {
    remaining: &'a [u8],
}

impl<'a> BigEndianWkb<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { remaining: bytes }
    }

    fn byte_order(&mut self) -> Option<u8> {
        let (&value, remaining) = self.remaining.split_first()?;
        self.remaining = remaining;
        Some(value)
    }

    fn u32(&mut self) -> Option<u32> {
        let (bytes, remaining) = self.remaining.split_at_checked(4)?;
        self.remaining = remaining;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    }

    fn f64(&mut self) -> Option<f64> {
        let (bytes, remaining) = self.remaining.split_at_checked(8)?;
        self.remaining = remaining;
        Some(f64::from_bits(u64::from_be_bytes(bytes.try_into().ok()?)))
    }

    #[allow(
        clippy::float_cmp,
        reason = "PostGIS coordinates use numeric equality; canonical protobuf retains signed-zero bits"
    )]
    fn point(&mut self, expected: &[f64]) -> bool {
        expected
            .iter()
            .all(|expected| self.f64().is_some_and(|stored| stored == *expected))
    }

    const fn is_empty(&self) -> bool {
        self.remaining.is_empty()
    }
}

pub(super) fn proposer_from_columns(
    proposer_type: &str,
    proposer_version: ProposerVersion,
    model_id: Option<String>,
    model_content_hash: Option<[u8; 32]>,
    input_hash: Option<[u8; 32]>,
    prompt_hash: Option<[u8; 32]>,
) -> Result<Proposer, ClaimStoreError> {
    match (
        proposer_type,
        model_id,
        model_content_hash,
        input_hash,
        prompt_hash,
    ) {
        ("HUMAN", None, None, None, None) => Ok(Proposer::Human(proposer_version)),
        ("ROBOT", None, None, None, None) => Ok(Proposer::Robot(proposer_version)),
        ("SERVICE", None, None, None, None) => Ok(Proposer::Service(proposer_version)),
        ("EXTERNAL_SYSTEM", None, None, None, None) => {
            Ok(Proposer::ExternalSystem(proposer_version))
        }
        (
            "MODEL",
            Some(model_id),
            Some(model_content_hash),
            Some(input_hash),
            Some(prompt_hash),
        ) => {
            let model_id = Uuid::parse_str(&model_id)
                .map_err(|_| ClaimStoreError::InvalidStoredState)
                .and_then(core_model_id)?;
            Ok(Proposer::Model(ModelProvenance::new(
                model_id,
                proposer_version,
                engram_core::claim::Sha256Digest::from_bytes(model_content_hash),
                engram_core::claim::Sha256Digest::from_bytes(input_hash),
                engram_core::claim::Sha256Digest::from_bytes(prompt_hash),
            )))
        }
        _ => Err(ClaimStoreError::InvalidStoredState),
    }
}

fn parse_privacy_class(value: &str) -> Result<PrivacyClass, ClaimStoreError> {
    match value {
        "PUBLIC" => Ok(PrivacyClass::Public),
        "SITE_INTERNAL" => Ok(PrivacyClass::SiteInternal),
        "PERSONAL" => Ok(PrivacyClass::Personal),
        "SENSITIVE_PERSONAL" => Ok(PrivacyClass::SensitivePersonal),
        "RESTRICTED_OPERATIONAL" => Ok(PrivacyClass::RestrictedOperational),
        "SAFETY_CRITICAL" => Ok(PrivacyClass::SafetyCritical),
        _ => Err(ClaimStoreError::InvalidStoredState),
    }
}

fn parse_claim_status(value: &str) -> Result<ClaimStatus, ClaimStoreError> {
    match value {
        "RAW" => Ok(ClaimStatus::Raw),
        "PROPOSED" => Ok(ClaimStatus::Proposed),
        "PROVISIONAL" => Ok(ClaimStatus::Provisional),
        "CORROBORATED" => Ok(ClaimStatus::Corroborated),
        "DISPUTED" => Ok(ClaimStatus::Disputed),
        "REJECTED" => Ok(ClaimStatus::Rejected),
        "STALE" => Ok(ClaimStatus::Stale),
        "SUPERSEDED" => Ok(ClaimStatus::Superseded),
        "REDACTED" => Ok(ClaimStatus::Redacted),
        _ => Err(ClaimStoreError::InvalidStoredState),
    }
}

fn required_interval_from_columns(
    row: &Row,
    start_seconds_index: usize,
    start_nanos_index: usize,
    end_seconds_index: usize,
    end_nanos_index: usize,
) -> Result<WorldValidInterval, ClaimStoreError> {
    let start_seconds = row
        .try_get::<_, i64>(start_seconds_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let start_nanos = row
        .try_get::<_, i32>(start_nanos_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    interval_from_parts(
        start_seconds,
        start_nanos,
        row.try_get::<_, Option<i64>>(end_seconds_index)
            .map_err(|_| ClaimStoreError::InvalidStoredState)?,
        row.try_get::<_, Option<i32>>(end_nanos_index)
            .map_err(|_| ClaimStoreError::InvalidStoredState)?,
    )
}

fn optional_interval_from_columns(
    row: &Row,
    start_seconds_index: usize,
    start_nanos_index: usize,
    end_seconds_index: usize,
    end_nanos_index: usize,
) -> Result<Option<WorldValidInterval>, ClaimStoreError> {
    let start_seconds = row
        .try_get::<_, Option<i64>>(start_seconds_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let start_nanos = row
        .try_get::<_, Option<i32>>(start_nanos_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let end_seconds = row
        .try_get::<_, Option<i64>>(end_seconds_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let end_nanos = row
        .try_get::<_, Option<i32>>(end_nanos_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    match (start_seconds, start_nanos, end_seconds, end_nanos) {
        (None, None, None, None) => Ok(None),
        (Some(start_seconds), Some(start_nanos), end_seconds, end_nanos) => {
            interval_from_parts(start_seconds, start_nanos, end_seconds, end_nanos).map(Some)
        }
        _ => Err(ClaimStoreError::InvalidStoredState),
    }
}

fn interval_from_parts(
    start_seconds: i64,
    start_nanos: i32,
    end_seconds: Option<i64>,
    end_nanos: Option<i32>,
) -> Result<WorldValidInterval, ClaimStoreError> {
    let start = exact_timestamp(start_seconds, start_nanos)?;
    let end = match (end_seconds, end_nanos) {
        (None, None) => None,
        (Some(seconds), Some(nanos)) => Some(exact_timestamp(seconds, nanos)?),
        _ => return Err(ClaimStoreError::InvalidStoredState),
    };
    WorldValidInterval::new(start, end).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn recorded_time_from_columns(
    row: &Row,
    seconds_index: usize,
    nanos_index: usize,
) -> Result<RecordedTime, ClaimStoreError> {
    let seconds = row
        .try_get::<_, i64>(seconds_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    let nanos = row
        .try_get::<_, i32>(nanos_index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?;
    exact_timestamp(seconds, nanos).map(RecordedTime::new)
}

fn exact_timestamp(seconds: i64, nanos: i32) -> Result<ExactTimestamp, ClaimStoreError> {
    let nanos = u32::try_from(nanos).map_err(|_| ClaimStoreError::InvalidStoredState)?;
    ExactTimestamp::new(seconds, nanos).map_err(|_| ClaimStoreError::InvalidStoredState)
}

fn timestamp_nanos(timestamp: ExactTimestamp) -> Result<i32, ClaimStoreError> {
    i32::try_from(timestamp.nanos()).map_err(|_| ClaimStoreError::InvalidRequest)
}

pub(super) fn digest_from_row(row: &Row, index: usize) -> Result<[u8; 32], ClaimStoreError> {
    row.try_get::<_, Vec<u8>>(index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .try_into()
        .map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn optional_digest_from_row(
    row: &Row,
    index: usize,
) -> Result<Option<[u8; 32]>, ClaimStoreError> {
    row.try_get::<_, Option<Vec<u8>>>(index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(|value| {
            value
                .try_into()
                .map_err(|_| ClaimStoreError::InvalidStoredState)
        })
        .transpose()
}

fn optional_scope_id_from_row(row: &Row, index: usize) -> Result<Option<ScopeId>, ClaimStoreError> {
    row.try_get::<_, Option<Uuid>>(index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)?
        .map(core_scope_id)
        .transpose()
}

pub(super) fn row_uuid(row: &Row, index: usize) -> Result<Uuid, ClaimStoreError> {
    row.try_get(index)
        .map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn claim_uuid(value: ClaimId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

fn entity_uuid(value: EntityId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn event_uuid(value: EventId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn actor_uuid(value: ActorId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn site_uuid(value: SiteId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn scope_uuid(value: ScopeId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn authority_uuid(value: AuthorityId) -> Uuid {
    Uuid::from_bytes(value.into_bytes())
}

pub(super) fn core_claim_id(value: Uuid) -> Result<ClaimId, ClaimStoreError> {
    ClaimId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

fn core_entity_id(value: Uuid) -> Result<EntityId, ClaimStoreError> {
    EntityId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_event_id(value: Uuid) -> Result<EventId, ClaimStoreError> {
    EventId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_actor_id(value: Uuid) -> Result<ActorId, ClaimStoreError> {
    ActorId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_site_id(value: Uuid) -> Result<SiteId, ClaimStoreError> {
    SiteId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_scope_id(value: Uuid) -> Result<ScopeId, ClaimStoreError> {
    ScopeId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_model_id(value: Uuid) -> Result<ModelId, ClaimStoreError> {
    ModelId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

pub(super) fn core_authority_id(value: Uuid) -> Result<AuthorityId, ClaimStoreError> {
    AuthorityId::from_bytes(*value.as_bytes()).map_err(|_| ClaimStoreError::InvalidStoredState)
}

struct ScalarProjection {
    kind: &'static str,
    protobuf: Vec<u8>,
    sha256: Vec<u8>,
    entity_id: Option<Uuid>,
    text: Option<String>,
    integer: Option<i64>,
    float: Option<f64>,
    boolean: Option<bool>,
    timestamp_seconds: Option<i64>,
    timestamp_nanos: Option<i32>,
    duration: Option<String>,
    json: Option<JsonValue>,
    bytes: Option<Vec<u8>>,
    geometry_wkt: Option<String>,
}

impl ScalarProjection {
    fn from_value(value: &ScalarValue) -> Result<Self, ClaimStoreError> {
        let mut projection = Self {
            kind: scalar_kind_name(value.kind()),
            protobuf: encode_scalar_value(value),
            sha256: Vec::new(),
            entity_id: None,
            text: None,
            integer: None,
            float: None,
            boolean: None,
            timestamp_seconds: None,
            timestamp_nanos: None,
            duration: None,
            json: None,
            bytes: None,
            geometry_wkt: None,
        };
        projection.sha256 = Sha256::digest(&projection.protobuf).to_vec();
        match value {
            ScalarValue::Entity(value) => {
                projection.entity_id = Some(Uuid::from_bytes(value.into_bytes()));
            }
            ScalarValue::String(value) => projection.text = Some(value.as_str().to_owned()),
            ScalarValue::Integer(value) => projection.integer = Some(*value),
            ScalarValue::Float(value) => projection.float = Some(value.get()),
            ScalarValue::Boolean(value) => projection.boolean = Some(*value),
            ScalarValue::Timestamp(value) => {
                projection.timestamp_seconds = Some(value.seconds());
                projection.timestamp_nanos = Some(
                    i32::try_from(value.nanos()).map_err(|_| ClaimStoreError::InvalidRequest)?,
                );
            }
            ScalarValue::Duration(value) => {
                projection.duration = Some(duration_projection(*value)?);
            }
            ScalarValue::SpatialPose(_) => {}
            ScalarValue::Json(value) => {
                projection.json = Some(struct_to_json(value.as_struct()));
            }
            ScalarValue::Bytes(value) => projection.bytes = Some(value.as_slice().to_vec()),
            ScalarValue::Geometry(value) => {
                projection.geometry_wkt = Some(geometry_projection(value)?);
            }
        }
        Ok(projection)
    }
}

const fn scalar_kind_name(kind: ScalarKind) -> &'static str {
    match kind {
        ScalarKind::Entity => "ENTITY",
        ScalarKind::String => "STRING",
        ScalarKind::Integer => "INTEGER",
        ScalarKind::Float => "FLOAT",
        ScalarKind::Boolean => "BOOLEAN",
        ScalarKind::Timestamp => "TIMESTAMP",
        ScalarKind::Duration => "DURATION",
        ScalarKind::SpatialPose => "SPATIAL_POSE",
        ScalarKind::Json => "JSON",
        ScalarKind::Bytes => "BYTES",
        ScalarKind::Geometry => "GEOMETRY",
    }
}

fn encode_scalar_value(value: &ScalarValue) -> Vec<u8> {
    value.draft_protobuf_bytes()
}

fn decode_scalar_value(bytes: &[u8]) -> Result<ScalarValue, ClaimStoreError> {
    let proto = ProtoScalarValue::decode(bytes).map_err(|_| ClaimStoreError::InvalidStoredState)?;
    if proto.encode_to_vec() != bytes {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    match proto.value.ok_or(ClaimStoreError::InvalidStoredState)? {
        scalar_value::Value::EntityId(value) => {
            let bytes: [u8; 16] = value
                .try_into()
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            EntityId::from_bytes(bytes)
                .map(ScalarValue::Entity)
                .map_err(|_| ClaimStoreError::InvalidStoredState)
        }
        scalar_value::Value::StringValue(value) => ScalarText::new(value)
            .map(ScalarValue::String)
            .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::IntegerValue(value) => Ok(ScalarValue::Integer(value)),
        scalar_value::Value::FloatValue(value) => FiniteFloat::new(value)
            .map(ScalarValue::Float)
            .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::BooleanValue(value) => Ok(ScalarValue::Boolean(value)),
        scalar_value::Value::TimestampValue(value) => ExactTimestamp::new(
            value.seconds,
            u32::try_from(value.nanos).map_err(|_| ClaimStoreError::InvalidStoredState)?,
        )
        .map(ScalarValue::Timestamp)
        .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::DurationValue(value) => ExactDuration::new(value.seconds, value.nanos)
            .map(ScalarValue::Duration)
            .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::SpatialPoseValue(value) => SpatialPoseValue::new(
            value.coordinate_frame,
            [value.position_x_m, value.position_y_m, value.position_z_m],
            [
                value.orientation_x,
                value.orientation_y,
                value.orientation_z,
                value.orientation_w,
            ],
            value.covariance,
            value.transform_version,
        )
        .map(ScalarValue::SpatialPose)
        .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::JsonValue(value) => StructuredValue::new(value)
            .map(ScalarValue::Json)
            .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::BytesValue(value) => ScalarBytes::new(value)
            .map(ScalarValue::Bytes)
            .map_err(|_| ClaimStoreError::InvalidStoredState),
        scalar_value::Value::GeometryValue(value) => {
            match value.shape.ok_or(ClaimStoreError::InvalidStoredState)? {
                geometry::Shape::Region2d(value) => {
                    Region2DValue::new(value.x, value.y, value.width, value.height)
                        .map(GeometryValue::Region2D)
                }
                geometry::Shape::Region3d(value) => Region3DValue::new(
                    value.coordinate_frame,
                    [value.min_x_m, value.min_y_m, value.min_z_m],
                    [value.max_x_m, value.max_y_m, value.max_z_m],
                )
                .map(GeometryValue::Region3D),
            }
            .map(ScalarValue::Geometry)
            .map_err(|_| ClaimStoreError::InvalidStoredState)
        }
    }
}

fn decode_embodiment_constraints(
    protobufs: Vec<Vec<u8>>,
    sha256s: Vec<Vec<u8>>,
) -> Result<EmbodimentConstraints, ClaimStoreError> {
    if protobufs.len() != sha256s.len() {
        return Err(ClaimStoreError::InvalidStoredState);
    }
    let requirements = protobufs
        .into_iter()
        .zip(sha256s)
        .map(|(wire, stored_digest)| {
            let stored_digest: [u8; 32] = stored_digest
                .try_into()
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            let computed_digest: [u8; 32] = Sha256::digest(&wire).into();
            if stored_digest != computed_digest {
                return Err(ClaimStoreError::InvalidStoredState);
            }
            let proto = ProtoEmbodimentRequirement::decode(wire.as_slice())
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            if proto.encode_to_vec() != wire {
                return Err(ClaimStoreError::InvalidStoredState);
            }
            let capability = Capability::new(proto.capability)
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            let minimum = proto
                .minimum
                .map(|value| decode_scalar_value(&value.encode_to_vec()))
                .transpose()?;
            let maximum = proto
                .maximum
                .map(|value| decode_scalar_value(&value.encode_to_vec()))
                .transpose()?;
            let unit = if proto.unit.is_empty() {
                None
            } else {
                Some(Unit::new(proto.unit).map_err(|_| ClaimStoreError::InvalidStoredState)?)
            };
            let requirement = EmbodimentRequirement::new(capability, minimum, maximum, unit)
                .map_err(|_| ClaimStoreError::InvalidStoredState)?;
            if requirement.draft_protobuf_bytes() != wire {
                return Err(ClaimStoreError::InvalidStoredState);
            }
            Ok(requirement)
        })
        .collect::<Result<Vec<_>, _>>()?;
    EmbodimentConstraints::new(requirements).map_err(|_| ClaimStoreError::InvalidStoredState)
}

fn duration_projection(value: ExactDuration) -> Result<String, ClaimStoreError> {
    let microseconds = duration_projection_microseconds(value)?;
    let sign = if microseconds < 0 { "-" } else { "" };
    let absolute = microseconds.unsigned_abs();
    Ok(format!(
        "{sign}{}.{:06} seconds",
        absolute / 1_000_000,
        absolute % 1_000_000
    ))
}

fn geometry_projection(value: &GeometryValue) -> Result<String, ClaimStoreError> {
    match value {
        GeometryValue::Region2D(value) => {
            let [x, y, width, height] = value.values();
            let maximum_x = x + width;
            let maximum_y = y + height;
            if !maximum_x.is_finite() || !maximum_y.is_finite() {
                return Err(ClaimStoreError::InvalidRequest);
            }
            Ok(format!(
                "POLYGON(({x} {y},{maximum_x} {y},{maximum_x} {maximum_y},{x} {maximum_y},{x} {y}))"
            ))
        }
        GeometryValue::Region3D(value) => {
            let [minimum_x, minimum_y, minimum_z] = value.minimum_m();
            let [maximum_x, maximum_y, maximum_z] = value.maximum_m();
            Ok(format!(
                "LINESTRING Z ({minimum_x} {minimum_y} {minimum_z},{maximum_x} {maximum_y} {maximum_z})"
            ))
        }
    }
}

pub(super) fn struct_to_json(value: &Struct) -> JsonValue {
    JsonValue::Object(
        value
            .fields
            .iter()
            .map(|(key, value)| (key.clone(), value_to_json(value)))
            .collect(),
    )
}

pub(super) fn structured_contains_negative_zero(value: &Struct) -> bool {
    value.fields.values().any(value_contains_negative_zero)
}

fn value_contains_negative_zero(value: &Value) -> bool {
    match value.kind.as_ref() {
        Some(Kind::NumberValue(value)) => value.to_bits() == (-0.0_f64).to_bits(),
        Some(Kind::StructValue(value)) => structured_contains_negative_zero(value),
        Some(Kind::ListValue(value)) => value.values.iter().any(value_contains_negative_zero),
        None | Some(Kind::NullValue(_) | Kind::StringValue(_) | Kind::BoolValue(_)) => false,
    }
}

fn value_to_json(value: &Value) -> JsonValue {
    match value
        .kind
        .as_ref()
        .expect("StructuredValue validated each kind")
    {
        Kind::NullValue(_) => JsonValue::Null,
        Kind::NumberValue(value) => JsonNumber::from_f64(*value)
            .map(JsonValue::Number)
            .expect("StructuredValue validated finite numbers"),
        Kind::StringValue(value) => JsonValue::String(value.clone()),
        Kind::BoolValue(value) => JsonValue::Bool(*value),
        Kind::StructValue(value) => struct_to_json(value),
        Kind::ListValue(value) => {
            JsonValue::Array(value.values.iter().map(value_to_json).collect())
        }
    }
}

fn json_to_struct(value: JsonValue) -> Result<Struct, ClaimStoreError> {
    let JsonValue::Object(fields) = value else {
        return Err(ClaimStoreError::InvalidStoredState);
    };
    fields
        .into_iter()
        .map(|(key, value)| json_to_value(value).map(|value| (key, value)))
        .collect::<Result<_, _>>()
        .map(|fields| Struct { fields })
}

fn json_to_value(value: JsonValue) -> Result<Value, ClaimStoreError> {
    let kind = match value {
        JsonValue::Null => Kind::NullValue(0),
        JsonValue::Bool(value) => Kind::BoolValue(value),
        JsonValue::Number(value) => Kind::NumberValue(
            value
                .as_f64()
                .filter(|value| value.is_finite())
                .ok_or(ClaimStoreError::InvalidStoredState)?,
        ),
        JsonValue::String(value) => Kind::StringValue(value),
        JsonValue::Array(values) => Kind::ListValue(ListValue {
            values: values
                .into_iter()
                .map(json_to_value)
                .collect::<Result<_, _>>()?,
        }),
        JsonValue::Object(fields) => Kind::StructValue(Struct {
            fields: fields
                .into_iter()
                .map(|(key, value)| json_to_value(value).map(|value| (key, value)))
                .collect::<Result<_, _>>()?,
        }),
    };
    Ok(Value { kind: Some(kind) })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use engram_core::claim::{
        Capability, EmbodimentConstraints, EmbodimentRequirement, ExactDuration, ExactTimestamp,
        FiniteFloat, GeometryValue, ProposerVersion, Region2DValue, Region3DValue, ScalarBytes,
        ScalarText, ScalarValue, SpatialPoseValue, StructuredValue, Unit,
    };
    use engram_core::entity::EntityId;
    use prost_types::{value::Kind, Struct, Value};
    use sha2::{Digest, Sha256};
    use uuid::Uuid;

    use super::{
        decode_embodiment_constraints, decode_scalar_value, duration_projection,
        encode_scalar_value, geometry_projection_matches, local_database_config,
        proposer_from_columns, structured_contains_negative_zero, ScalarProjection, ScopedParent,
        GET_CLAIM_SQL, INSERT_CLAIM_SQL, LIST_CLAIMS_SQL,
    };

    #[allow(dead_code)]
    async fn correction_history_can_append_claim_in_caller_transaction(
        transaction: &tokio_postgres::Transaction<'_>,
        context: &crate::claims::ClaimStoreContext,
        candidate: &engram_core::claim::NewClaim,
    ) {
        let _: Result<crate::claims::ClaimAppendReceipt, crate::claims::ClaimStoreError> =
            super::ClaimStore::append_claim_in_transaction(transaction, context, candidate).await;
    }

    #[allow(dead_code)]
    async fn correction_history_can_load_target_in_caller_transaction(
        transaction: &tokio_postgres::Transaction<'_>,
        claim_id: engram_core::entity::ClaimId,
    ) {
        let _: Result<Option<engram_core::claim::Claim>, crate::claims::ClaimStoreError> =
            super::ClaimStore::get_canonical_claim_in_transaction(transaction, claim_id).await;
    }

    #[test]
    fn correction_helpers_leave_scope_and_commit_to_the_caller() {
        let source = include_str!("postgres.rs");
        let public_append = source
            .split("pub async fn append_claim(")
            .nth(1)
            .expect("public append wrapper")
            .split("pub(crate) async fn append_claim_in_transaction")
            .next()
            .expect("transaction-local append boundary");
        assert!(public_append.contains("scope_transaction"));
        assert!(public_append.contains("transaction.commit()"));

        let transaction_append = source
            .split("pub(crate) async fn append_claim_in_transaction")
            .nth(1)
            .expect("transaction-local append helper")
            .split("pub async fn get_canonical_claim(")
            .next()
            .expect("public target-read boundary");
        assert!(!transaction_append.contains("scope_transaction"));
        assert!(!transaction_append.contains("transaction.commit()"));

        let transaction_get = source
            .split("pub(crate) async fn get_canonical_claim_in_transaction")
            .nth(1)
            .expect("transaction-local target read")
            .split("pub async fn list_canonical_claims(")
            .next()
            .expect("canonical list boundary");
        assert!(!transaction_get.contains("scope_transaction"));
        assert!(!transaction_get.contains("transaction.commit()"));
        assert!(transaction_get.contains("query_opt(GET_CLAIM_SQL"));
        assert!(transaction_get.contains("map(claim_from_row).transpose()"));
    }

    #[test]
    fn local_candidate_accepts_only_explicit_loopback_or_unix_socket_hosts() {
        assert!(local_database_config("postgresql://127.0.0.1/engram").is_ok());
        assert!(local_database_config("postgresql://[::1]/engram").is_ok());
        #[cfg(unix)]
        assert!(local_database_config("host=/tmp dbname=engram").is_ok());

        assert!(local_database_config("postgresql://localhost/engram").is_err());
        assert!(local_database_config("dbname=engram").is_err());
        assert!(local_database_config("postgresql://127.0.0.1.evil/engram").is_err());
        assert!(local_database_config("postgresql://10.0.0.8/engram").is_err());
        assert!(
            local_database_config("host=example.invalid hostaddr=127.0.0.1 dbname=engram").is_err()
        );
        assert!(local_database_config("host=127.0.0.1 hostaddr=10.0.0.8 dbname=engram").is_err());
    }

    #[test]
    fn transaction_scope_installs_every_rls_context_dimension() {
        let source = include_str!("postgres.rs");
        for setting in [
            "engram.tenant_id",
            "engram.site_id",
            "engram.actor_id",
            "engram.purpose",
        ] {
            assert!(source.contains(setting));
        }
        assert!(source.contains("SET LOCAL ROLE engram_app"));
    }

    #[test]
    fn append_serializes_and_classifies_before_current_entity_admission() {
        let source = include_str!("postgres.rs");
        let append = source
            .split("pub async fn append_claim")
            .nth(1)
            .expect("append implementation");
        let lock = append.find("lock_scoped_claim_id").expect("claim lock");
        let classify = append
            .find("classify_existing")
            .expect("retry classification");
        let entity_guard = append
            .find("ScopedParent::CurrentEntity")
            .expect("current Entity guard");

        assert!(lock < classify);
        assert!(classify < entity_guard);
        assert!(source.contains("pg_advisory_xact_lock"));
        assert!(source.contains("$1::uuid::text || ':' || $2::uuid::text || ':' || $3::uuid::text"));
        assert!(source.contains("ON CONFLICT (claim_id) DO NOTHING"));
    }

    #[test]
    fn claim_store_never_mutates_and_lists_with_an_exclusive_bounded_cursor() {
        let source = include_str!("postgres.rs");
        let update = ["UPDATE ", "engram.claims"].concat();
        let delete = ["DELETE FROM ", "engram.claims"].concat();
        assert!(!source.contains(&update));
        assert!(!source.contains(&delete));
        assert!(source.contains("ORDER BY claim_id"));
        assert!(source.contains("claim_id > $1"));
        assert!(source.contains("LIMIT $2"));
        assert!(source.contains("let fetch_limit = i64::from(limit.get()) + 1"));
        assert!(source.contains("rows.truncate(usize::from(limit.get()))"));
        assert!(source.contains("pub async fn list_canonical_claims"));
        assert!(source.contains("pub async fn get_canonical_claim"));
        let ambiguous_name = ["pub async fn list_", "claims"].concat();
        assert!(!source.contains(&ambiguous_name));
        let ambiguous_get = ["pub async fn get_", "claim("].concat();
        assert!(!source.contains(&ambiguous_get));
    }

    #[test]
    fn list_pages_only_v1_claims_after_the_exclusive_cursor() {
        let version = LIST_CLAIMS_SQL
            .find("claim_contract_version = 1")
            .expect("v1 contract filter");
        let cursor = LIST_CLAIMS_SQL
            .find("($1::uuid IS NULL OR claim_id > $1)")
            .expect("exclusive optional cursor");
        let order = LIST_CLAIMS_SQL
            .find("ORDER BY claim_id")
            .expect("deterministic Claim-ID order");
        let limit = LIST_CLAIMS_SQL.find("LIMIT $2").expect("bounded SQL limit");

        assert!(version < cursor);
        assert!(cursor < order);
        assert!(order < limit);
    }

    #[test]
    fn every_parent_preflight_is_explicitly_rls_scoped() {
        for parent in [
            ScopedParent::Actor,
            ScopedParent::CanonicalClaim,
            ScopedParent::CurrentEntity,
            ScopedParent::Event,
            ScopedParent::EventAdmission,
            ScopedParent::Site,
        ] {
            let query = parent.query();
            assert!(query.contains("engram.current_tenant_id()"));
            assert!(query.contains("engram.current_site_id()"));
        }
        assert!(ScopedParent::CurrentEntity
            .query()
            .contains("status <> 'MERGED'"));
        assert!(ScopedParent::CanonicalClaim
            .query()
            .contains("claim_contract_version = 1"));
        assert!(!ScopedParent::CanonicalClaim.query().contains("FOR SHARE"));
        assert!(ScopedParent::CurrentEntity.query().contains("FOR SHARE"));
        assert!(ScopedParent::Site.query().contains("retired_at IS NULL"));
    }

    #[test]
    fn model_provenance_requires_and_round_trips_the_artifact_content_hash() {
        for sql in [GET_CLAIM_SQL, LIST_CLAIMS_SQL, INSERT_CLAIM_SQL] {
            assert!(sql.contains("model_content_hash"));
        }
        let model_id = Uuid::from_bytes([0, 0, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 9]);
        let proposer = proposer_from_columns(
            "MODEL",
            ProposerVersion::new("vlm-3.2").expect("version"),
            Some(model_id.to_string()),
            Some([0x33; 32]),
            Some([0x11; 32]),
            Some([0x22; 32]),
        )
        .expect("complete model provenance");
        let model = proposer.model().expect("model proposer");
        assert_eq!(model.content_hash().as_bytes(), &[0x33; 32]);
        assert_eq!(model.input_hash().as_bytes(), &[0x11; 32]);
        assert_eq!(model.prompt_hash().as_bytes(), &[0x22; 32]);

        assert!(matches!(
            proposer_from_columns(
                "MODEL",
                ProposerVersion::new("vlm-3.2").expect("version"),
                Some(model_id.to_string()),
                None,
                Some([0x11; 32]),
                Some([0x22; 32]),
            ),
            Err(super::ClaimStoreError::InvalidStoredState)
        ));
        assert!(matches!(
            proposer_from_columns(
                "HUMAN",
                ProposerVersion::new("operator-ui").expect("version"),
                None,
                Some([0x33; 32]),
                None,
                None,
            ),
            Err(super::ClaimStoreError::InvalidStoredState)
        ));
    }

    #[test]
    fn every_scalar_arm_round_trips_through_the_canonical_wire() {
        let structured = StructuredValue::new(Struct {
            fields: BTreeMap::from([(
                "answer".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(42.0)),
                },
            )]),
        })
        .expect("structured value");
        let values = vec![
            ScalarValue::Entity(entity_id(1)),
            ScalarValue::String(ScalarText::new("").expect("text")),
            ScalarValue::Integer(-7),
            ScalarValue::Float(FiniteFloat::new(-0.0).expect("float")),
            ScalarValue::Boolean(false),
            ScalarValue::Timestamp(ExactTimestamp::new(1_700_000_000, 999_999_999).expect("time")),
            ScalarValue::Duration(ExactDuration::new(-3, -4).expect("duration")),
            ScalarValue::SpatialPose(
                SpatialPoseValue::new(
                    "map",
                    [1.0, 2.0, 3.0],
                    [0.0, 0.0, 0.0, 1.0],
                    vec![0.25; 36],
                    "tf-v7",
                )
                .expect("pose"),
            ),
            ScalarValue::Json(structured),
            ScalarValue::Bytes(ScalarBytes::new(vec![0, 1, 2]).expect("bytes")),
            ScalarValue::Geometry(GeometryValue::Region2D(
                Region2DValue::new(1.0, 2.0, 3.0, 4.0).expect("region"),
            )),
            ScalarValue::Geometry(GeometryValue::Region3D(
                Region3DValue::new("map", [-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]).expect("region"),
            )),
        ];

        for value in values {
            let bytes = encode_scalar_value(&value);
            assert!(!bytes.is_empty());
            assert_eq!(decode_scalar_value(&bytes), Ok(value));
        }
    }

    #[test]
    fn scalar_projection_sets_exactly_one_legacy_projection_arm() {
        let bytes = ScalarValue::Bytes(ScalarBytes::new(Vec::new()).expect("bytes"));
        let projection = ScalarProjection::from_value(&bytes).expect("projection");

        assert_eq!(projection.kind, "BYTES");
        assert_eq!(projection.bytes, Some(Vec::new()));
        assert!(projection.entity_id.is_none());
        assert!(projection.text.is_none());
        assert!(projection.integer.is_none());
        assert!(projection.float.is_none());
        assert!(projection.boolean.is_none());
        assert!(projection.timestamp_seconds.is_none());
        assert!(projection.duration.is_none());
        assert!(projection.json.is_none());
        assert!(projection.geometry_wkt.is_none());
    }

    #[test]
    fn embodiment_requirements_round_trip_in_exact_order_with_checked_digests() {
        let requirements = vec![
            EmbodimentRequirement::new(
                Capability::new("payload").expect("capability"),
                Some(ScalarValue::Integer(1)),
                Some(ScalarValue::Integer(2)),
                Some(Unit::new("kg").expect("unit")),
            )
            .expect("payload requirement"),
            EmbodimentRequirement::new(
                Capability::new("mobility").expect("capability"),
                Some(ScalarValue::Boolean(true)),
                None,
                None,
            )
            .expect("mobility requirement"),
        ];
        let expected = EmbodimentConstraints::new(requirements.clone()).expect("constraints");
        let protobufs = requirements
            .iter()
            .map(EmbodimentRequirement::draft_protobuf_bytes)
            .collect::<Vec<_>>();
        let sha256s = protobufs
            .iter()
            .map(|wire| Sha256::digest(wire).to_vec())
            .collect::<Vec<_>>();

        let restored = decode_embodiment_constraints(protobufs.clone(), sha256s.clone())
            .expect("stored requirements");
        assert_eq!(
            restored
                .requirements()
                .map(EmbodimentRequirement::draft_protobuf_bytes)
                .collect::<Vec<_>>(),
            expected
                .requirements()
                .map(EmbodimentRequirement::draft_protobuf_bytes)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            restored
                .requirements()
                .map(|value| value.capability().as_str())
                .collect::<Vec<_>>(),
            ["payload", "mobility"]
        );

        let mut mismatched_sha256s = sha256s;
        mismatched_sha256s[0][0] ^= 1;
        assert!(matches!(
            decode_embodiment_constraints(protobufs, mismatched_sha256s),
            Err(super::ClaimStoreError::InvalidStoredState)
        ));
    }

    #[test]
    fn geometry_projection_requires_the_exact_big_endian_shape() {
        let x = 1.234_567_890_123_456_7;
        let y = -0.000_000_000_000_000_123_4;
        let width = 3.210_987_654_321_098_6;
        let height = 4.567_890_123_456_789;
        let maximum_x = x + width;
        let maximum_y = y + height;
        let region = GeometryValue::Region2D(
            Region2DValue::new(x, y, width, height).expect("high-precision region"),
        );
        let mut polygon = vec![0];
        polygon.extend_from_slice(&3_u32.to_be_bytes());
        polygon.extend_from_slice(&1_u32.to_be_bytes());
        polygon.extend_from_slice(&5_u32.to_be_bytes());
        for [coordinate_x, coordinate_y] in [
            [x, y],
            [maximum_x, y],
            [maximum_x, maximum_y],
            [x, maximum_y],
            [x, y],
        ] {
            polygon.extend_from_slice(&f64::to_bits(coordinate_x).to_be_bytes());
            polygon.extend_from_slice(&f64::to_bits(coordinate_y).to_be_bytes());
        }
        assert!(geometry_projection_matches(&region, &polygon));

        polygon.push(0);
        assert!(!geometry_projection_matches(&region, &polygon));

        let region = GeometryValue::Region3D(
            Region3DValue::new("map", [-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]).expect("region"),
        );
        let mut line = vec![0];
        line.extend_from_slice(&1002_u32.to_be_bytes());
        line.extend_from_slice(&2_u32.to_be_bytes());
        for point in [[-1.0, -2.0, -3.0], [1.0, 2.0, 3.0]] {
            for coordinate in point {
                line.extend_from_slice(&f64::to_bits(coordinate).to_be_bytes());
            }
        }
        assert!(geometry_projection_matches(&region, &line));
    }

    #[test]
    fn duration_projection_is_an_explicit_microsecond_projection() {
        assert_eq!(
            duration_projection(ExactDuration::new(-3, -4).expect("duration")).expect("projection"),
            "-3.000000 seconds"
        );
        assert_eq!(
            duration_projection(ExactDuration::new(0, -1_500).expect("duration"))
                .expect("projection"),
            "-0.000001 seconds"
        );
        assert_eq!(
            duration_projection(ExactDuration::new(3, 1_500).expect("duration"))
                .expect("projection"),
            "3.000001 seconds"
        );
    }

    #[test]
    fn metadata_rejects_signed_zero_that_jsonb_cannot_rehydrate_exactly() {
        let nested = Struct {
            fields: BTreeMap::from([(
                "value".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(-0.0)),
                },
            )]),
        };
        assert!(structured_contains_negative_zero(&nested));

        let positive = Struct {
            fields: BTreeMap::from([(
                "value".to_owned(),
                Value {
                    kind: Some(Kind::NumberValue(0.0)),
                },
            )]),
        };
        assert!(!structured_contains_negative_zero(&positive));
    }

    fn entity_id(last_byte: u8) -> EntityId {
        let mut bytes = [0_u8; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = last_byte;
        EntityId::from_bytes(bytes).expect("UUIDv7 Entity ID")
    }
}
