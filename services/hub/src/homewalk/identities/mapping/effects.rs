//! Signed mapping effects and 0033 indexes, composing optional canonical Claims.

mod correction;
mod current;
mod human_existing;

use super::canonical::{new_id, CanonicalIds};
use super::{Error, NativeIdentityMappingOwner, ReviewedNativeIdentity};
use crate::events::{
    append_local_candidate_event_in_transaction, encode_integrity_receipt, encode_schema_receipt,
    encode_source_policy_receipt, EventAppendDisposition, SiteEventContext,
};
use crate::homewalk::admission::review::RetainedReviews;
use engram_core::event::SchemaAdmission;
use engram_core::homewalk_review_inputs::{
    decode_identity_mapping_effect, review_input_schema_registrations,
    reviewed_source_schema_registrations, IDENTITY_EFFECT_VERSION,
};
use engram_core::proto::{
    EventEnvelope, HomewalkEntityMapping, HomewalkIdentityMappingEffect, HomewalkReviewDecision,
    HybridLogicalClock, RetentionClass,
};
use engram_core::signature::{sign, SigningKeyRecord};
use engram_core::source_admission::SourceAdmissionPolicySnapshot;
use prost::Message;
use sha2::Digest as _;
use tokio_postgres::Transaction;
use uuid::Uuid;

impl NativeIdentityMappingOwner {
    pub(crate) async fn apply(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
        observation: &crate::homewalk::identities::NormalizedEvidenceSelection,
        retained: &RetainedReviews,
        evidence: Option<&crate::homewalk::identities::NormalizedIdentityEvidence>,
    ) -> Result<(HomewalkEntityMapping, Option<Uuid>), Error> {
        self.require_writable()?;
        self.recheck(tx, policy, input.assessment_id).await?;
        if !input.review.supersedes_review_event_id.is_empty() {
            return Err(Error::AccessDenied);
        }
        let (identity, observed) = self.observed_entity(tx, input).await?;
        let existing = self
            .existing_effect(tx, policy, input, identity, observed)
            .await?;
        let is_new = existing.is_none();
        let (mapping_id, mut ids) = if let Some((id, ids)) = existing {
            (id, ids)
        } else {
            (
                new_id(tx).await?,
                CanonicalIds {
                    identity,
                    observed,
                    hypothesis: new_id(tx).await?,
                    resolution: if input.review.decision == HomewalkReviewDecision::Reject as i32 {
                        None
                    } else {
                        Some(new_id(tx).await?)
                    },
                    merge: None,
                    split: None,
                    supersedes: None,
                },
            )
        };
        let claim = self
            .append_proposed_claim(tx, input, observed, retained, evidence, policy)
            .await?;
        self.canonical_effects(tx, input, observation, retained, &mut ids)
            .await?;
        if is_new {
            let effect = effect(self, input, &ids);
            self.append_effect(tx, policy, mapping_id, input, &effect)
                .await?;
            self.index_effect(tx, input, mapping_id, &ids).await?;
        }
        self.recheck(tx, policy, input.assessment_id).await?;
        Ok((
            HomewalkEntityMapping {
                mapping_version: engram_core::homewalk_demo::IDENTITY_VERSION.into(),
                producer_namespace: self.context.producer_namespace().into(),
                external_candidate_id: input.review.external_candidate_id.clone(),
                observed_entity_id: observed.as_bytes().to_vec(),
                identity_hypothesis_id: ids.hypothesis.as_bytes().to_vec(),
                resolution: input.review.decision,
                alternative_entity_ids: input.review.alternative_entity_ids.clone(),
                source_event_ids: retained
                    .request()
                    .request()
                    .import_request
                    .as_ref()
                    .ok_or(Error::InvalidEnvelope)?
                    .source_event_ids
                    .clone(),
                review_event_ids: vec![input.review_id.as_bytes().to_vec()],
                mapping_receipt_event_id: mapping_id.as_bytes().to_vec(),
                supersedes_mapping_receipt_event_id: Vec::new(),
            },
            claim,
        ))
    }

    async fn append_effect(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        id: Uuid,
        input: &ReviewedNativeIdentity,
        effect: &HomewalkIdentityMappingEffect,
    ) -> Result<(), Error> {
        let now: chrono::DateTime<chrono::Utc> = tx
            .query_one("SELECT clock_timestamp()", &[])
            .await
            .map_err(|_| Error::Database)?
            .get(0);
        let timestamp = prost_types::Timestamp {
            seconds: now.timestamp(),
            nanos: i32::try_from(now.timestamp_subsec_nanos()).map_err(|_| Error::Database)?,
        };
        let registration = review_input_schema_registrations()[1];
        let mut parents = vec![
            input.declaration_id.as_bytes().to_vec(),
            input.assessment_id.as_bytes().to_vec(),
            input.review_id.as_bytes().to_vec(),
        ];
        if !effect.supersedes_mapping_receipt_event_id.is_empty() {
            parents.push(effect.supersedes_mapping_receipt_event_id.clone());
        }
        parents.sort();
        let envelope = EventEnvelope {
            event_id: id.as_bytes().to_vec(),
            tenant_id: self.context.tenant_id().as_bytes().to_vec(),
            site_id: self.context.site_id().as_bytes().to_vec(),
            source_actor_id: self.signer.as_bytes().to_vec(),
            observed_at: Some(timestamp),
            recorded_at: Some(timestamp),
            hlc: Some(HybridLogicalClock {
                physical_time_ms: now.timestamp_millis(),
                node_id: self.signer.as_bytes().to_vec(),
                ..Default::default()
            }),
            event_type: registration.event_type.into(),
            schema_version: registration.schema_version.into(),
            payload: Some(prost_types::Any {
                type_url: registration.payload_type_url.into(),
                value: effect.encode_to_vec(),
            }),
            causal_parent_ids: parents,
            trace_id: id.as_bytes().to_vec(),
            privacy_class: self.context.privacy_class() as i32,
            retention_class: RetentionClass::AuditRequired as i32,
            ..Default::default()
        };
        let admission = SchemaAdmission::new(reviewed_source_schema_registrations())
            .map_err(|_| Error::Database)?;
        let signed = sign(
            &admission
                .decode(&envelope.encode_to_vec())
                .map_err(|_| Error::InvalidEnvelope)?,
            &SigningKeyRecord::new(self.key.as_ref().ok_or(Error::AccessDenied)?, self.validity),
        )
        .map_err(|_| Error::AccessDenied)?;
        let context = SiteEventContext::new(
            self.context.tenant_id(),
            self.context.site_id(),
            self.signer,
            self.context.purpose(),
        )
        .map_err(|_| Error::InvalidConfiguration)?;
        crate::events::scope_transaction(tx, &context)
            .await
            .map_err(|_| Error::Database)?;
        let result = append_local_candidate_event_in_transaction(
            tx,
            &admission,
            policy,
            &context,
            signed.wire(),
        )
        .await
        .map_err(|_| Error::AccessDenied)?;
        if !matches!(
            result.disposition,
            EventAppendDisposition::Accepted(_) | EventAppendDisposition::Duplicate(_)
        ) {
            return Err(Error::AccessDenied);
        }
        crate::entities::postgres::scope_transaction(
            tx,
            &self.entity_context(self.context.operator_actor_id())?,
        )
        .await
        .map_err(|_| Error::Database)
    }

    async fn index_effect(
        &self,
        tx: &Transaction<'_>,
        input: &ReviewedNativeIdentity,
        id: Uuid,
        ids: &CanonicalIds,
    ) -> Result<(), Error> {
        let candidate = input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        let batch = Uuid::from_slice(&candidate.candidate_batch_event_id)
            .map_err(|_| Error::InvalidEnvelope)?;
        tx.execute("INSERT INTO engram.homewalk_identity_reviews
            (mapping_event_id,tenant_id,site_id,purpose,purpose_scope,identity_id,candidate_batch_event_id,external_candidate_id,candidate_sha256,assessment_event_id,review_event_id,hypothesis_id,resolution_id,compensation_split_id,supersedes_mapping_event_id)
            VALUES($1,$2,$3,$4,ARRAY[$4::text],$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)",
            &[&id,&self.context.tenant_id(),&self.context.site_id(),&self.context.purpose(),&ids.identity,&batch,
                &candidate.external_candidate_id,&candidate.candidate_sha256,&input.assessment_id,&input.review_id,&ids.hypothesis,&ids.resolution,&ids.split,&ids.supersedes])
            .await.map_err(|_| Error::Database)?;
        Ok(())
    }

    async fn existing_effect(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        input: &ReviewedNativeIdentity,
        identity: Uuid,
        observed: Uuid,
    ) -> Result<Option<(Uuid, CanonicalIds)>, Error> {
        let Some(row) = tx.query_opt("SELECT mapping_event_id,identity_id,candidate_batch_event_id,external_candidate_id,candidate_sha256,assessment_event_id,hypothesis_id,resolution_id,compensation_split_id,supersedes_mapping_event_id
            FROM engram.homewalk_identity_reviews WHERE tenant_id=$1 AND site_id=$2 AND purpose=$3 AND review_event_id=$4",
            &[&self.context.tenant_id(),&self.context.site_id(),&self.context.purpose(),&input.review_id]).await.map_err(|_| Error::Database)? else { return Ok(None); };
        let id: Uuid = row.get(0);
        let (event, _) = self.read_effect(tx, policy, id).await?;
        let actual =
            decode_identity_mapping_effect(&event.payload.as_ref().ok_or(Error::Database)?.value)
                .map_err(|_| Error::Database)?;
        let ids = CanonicalIds {
            identity,
            observed,
            hypothesis: row.get(6),
            resolution: row.get(7),
            merge: if actual.entity_merge_id.is_empty() {
                None
            } else {
                Some(Uuid::from_slice(&actual.entity_merge_id).map_err(|_| Error::Database)?)
            },
            split: row.get(8),
            supersedes: row.get(9),
        };
        let reference = input
            .declaration
            .candidate
            .as_ref()
            .ok_or(Error::InvalidEnvelope)?;
        if actual != effect(self, input, &ids)
            || row.get::<_, Uuid>(1) != identity
            || row.get::<_, Uuid>(2).as_bytes().as_slice() != reference.candidate_batch_event_id
            || row.get::<_, String>(3) != reference.external_candidate_id
            || row.get::<_, Vec<u8>>(4) != reference.candidate_sha256
            || row.get::<_, Uuid>(5) != input.assessment_id
            || ids.supersedes.is_some() == input.review.supersedes_review_event_id.is_empty()
        {
            return Err(Error::AccessDenied);
        }
        Ok(Some((id, ids)))
    }

    async fn read_effect(
        &self,
        tx: &Transaction<'_>,
        policy: &SourceAdmissionPolicySnapshot,
        id: Uuid,
    ) -> Result<(EventEnvelope, [u8; 32]), Error> {
        let row = tx.query_opt("SELECT a.protobuf,a.schema_receipt,a.integrity_receipt,a.source_policy_receipt,a.policy_snapshot_sha256,a.policy_epoch::text,
            a.payload_type_url,a.admission_scope,e.event_type,e.schema_version,e.payload,e.source_actor_id,e.content_hash,e.privacy_class::text,e.purpose_scope,a.purpose_scope,
            a.integrity_profile,a.source_policy_profile
            FROM engram.event_admission_records a JOIN engram.events e USING(tenant_id,site_id,event_id)
            WHERE a.tenant_id=$1 AND a.site_id=$2 AND a.event_id=$3",
            &[&self.context.tenant_id(),&self.context.site_id(),&id]).await.map_err(|_| Error::Database)?.ok_or(Error::AccessDenied)?;
        let wire: Vec<u8> = row.get(0);
        let validated =
            crate::homewalk::admission::decode_retained_source(&wire, &row.get::<_, Vec<u8>>(1))?;
        let matched = policy
            .evaluate(validated)
            .map_err(|_| Error::AccessDenied)?;
        let event = matched.event();
        let payload = event.payload.as_ref().ok_or(Error::Database)?;
        let registration = review_input_schema_registrations()[1];
        let purposes = vec![self.context.purpose().to_owned()];
        if event.event_id != id.as_bytes()
            || event.tenant_id != self.context.tenant_id().as_bytes()
            || event.site_id != self.context.site_id().as_bytes()
            || event.source_actor_id != self.signer.as_bytes()
            || event.privacy_class != self.context.privacy_class() as i32
            || event.event_type != registration.event_type
            || row.get::<_, Vec<u8>>(1) != encode_schema_receipt(matched.schema_receipt())
            || row.get::<_, Vec<u8>>(2) != encode_integrity_receipt(matched.integrity_receipt())
            || row.get::<_, Vec<u8>>(3)
                != encode_source_policy_receipt(matched.source_policy_match_receipt())
            || row.get::<_, Vec<u8>>(4) != policy.sha256()
            || row.get::<_, String>(5) != policy.policy_epoch().to_string()
            || row.get::<_, String>(6) != payload.type_url
            || row.get::<_, String>(7) != "local-development-only"
            || row.get::<_, String>(8) != event.event_type
            || row.get::<_, String>(9) != event.schema_version
            || row.get::<_, Vec<u8>>(10) != payload.encode_to_vec()
            || row.get::<_, Uuid>(11) != self.signer
            || row.get::<_, Vec<u8>>(12) != event.content_hash
            || row.get::<_, String>(13)
                != self
                    .context
                    .privacy_class()
                    .as_str_name()
                    .trim_start_matches("PRIVACY_CLASS_")
            || row.get::<_, Vec<String>>(14) != purposes
            || row.get::<_, Vec<String>>(15) != purposes
            || row.get::<_, String>(16) != matched.integrity_receipt().profile()
            || row.get::<_, String>(17) != matched.source_policy_match_receipt().profile()
        {
            return Err(Error::AccessDenied);
        }
        Ok((event.clone(), sha2::Sha256::digest(&wire).into()))
    }
}

fn effect(
    owner: &NativeIdentityMappingOwner,
    input: &ReviewedNativeIdentity,
    ids: &CanonicalIds,
) -> HomewalkIdentityMappingEffect {
    HomewalkIdentityMappingEffect {
        contract_version: IDENTITY_EFFECT_VERSION.into(),
        candidate: input.declaration.candidate.clone(),
        producer_namespace: owner.context.producer_namespace().into(),
        declaration_event_id: input.declaration_id.as_bytes().to_vec(),
        assessment_event_id: input.assessment_id.as_bytes().to_vec(),
        review_event_id: input.review_id.as_bytes().to_vec(),
        slot: input.declaration.slot,
        identity_kind: input.declaration.identity_kind,
        external_identity_id: input.declaration.external_identity_id.clone(),
        observed_entity_id: ids.observed.as_bytes().to_vec(),
        identity_hypothesis_id: ids.hypothesis.as_bytes().to_vec(),
        decision: input.review.decision,
        identity_resolution_id: ids
            .resolution
            .map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        entity_merge_id: ids.merge.map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        compensation_split_id: ids.split.map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
        supersedes_mapping_receipt_event_id: ids
            .supersedes
            .map_or_else(Vec::new, |id| id.as_bytes().to_vec()),
    }
}
