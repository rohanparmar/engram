//! Explicit receiving policy applicability, never a participant grant.

use super::{lower_hex, uuid, ArtifactVersion, Descriptor, Error, RetainedNativeArtifact};
use crate::homewalk::admission::LocalHomewalkContext;
use serde::Deserialize;
use uuid::Uuid;

pub(super) struct InstalledPersonalPolicy {
    pub(super) reference: ArtifactVersion,
    pub(super) bytes: Box<[u8]>,
    controller: Uuid,
    native_operator: String,
}

impl InstalledPersonalPolicy {
    pub(super) fn from_retained(
        artifact: RetainedNativeArtifact<'_>,
        descriptor: &Descriptor,
    ) -> Result<Self, Error> {
        let body: Policy =
            serde_json::from_slice(artifact.bytes).map_err(|_| Error::InvalidShape)?;
        if descriptor
            .personal_policy
            .as_ref()
            .ok_or(Error::InvalidShape)?
            .reference()?
            != *artifact.reference
            || body.name != artifact.reference.name
            || body.version != artifact.reference.version
        {
            return Err(Error::ReferenceMismatch);
        }
        if body.contract_version != "engram.homewalk-personal-device-policy/v1"
            || body.approval_proposal_sha256
                != "8f9df0182ce68b25167fa00bff0097f1c20a48121165b6c13875c9d3fe91114d"
            || body.capture_scope != "LOCAL_IPHONE_PERSONAL_OBJECT_PLACE"
            || body.participant_consent != "NOT_REQUIRED"
            || body.privacy_label != "RESTRICTED"
            || body.retention != "UNTIL_MANUAL_DELETION"
            || body.transfer != "MANUAL_EXPORT_ONLY"
            || body.teaching != "HUMAN_CONFIRMATION_REQUIRED"
        {
            return Err(Error::UnsupportedContract);
        }
        if body.engram_tenant_id != descriptor.engram_tenant_id
            || body.engram_site_id != descriptor.engram_site_id
            || body.engram_purpose != descriptor.engram_purpose
            || body.producer_namespace != descriptor.producer_namespace
            || body.source_profile_sha256 != descriptor.source_profile_sha256
            || body.native_tenant_id != descriptor.native_tenant_id
            || body.native_site_id != descriptor.native_site_id
        {
            return Err(Error::ScopeMismatch);
        }
        let controller = uuid(&body.controller_actor_id)?;
        let site = body
            .native_site_id
            .rsplit(':')
            .next()
            .ok_or(Error::InvalidShape)?;
        let prefix = format!("hw:v2:participant:{site}:");
        let operator = body
            .native_operator_id
            .strip_prefix(&prefix)
            .ok_or(Error::ScopeMismatch)?;
        if operator.len() != 32
            || !operator.bytes().all(lower_hex)
            || operator.bytes().all(|byte| byte == b'0')
        {
            return Err(Error::InvalidShape);
        }
        Ok(Self {
            reference: artifact.reference.clone(),
            bytes: artifact.bytes.into(),
            controller,
            native_operator: body.native_operator_id,
        })
    }

    pub(super) fn check_controller(&self, context: &LocalHomewalkContext) -> Result<(), Error> {
        if context.operator_actor_id() != self.controller {
            return Err(Error::ActorMismatch);
        }
        Ok(())
    }

    pub(super) fn check_capture(
        &self,
        policy: &engram_core::homewalk_native_access_receipts::personal::PersonalDevicePolicy,
    ) -> Result<(), Error> {
        if policy.operator_id() != self.native_operator {
            return Err(Error::ActorMismatch);
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    contract_version: String,
    name: String,
    version: String,
    approval_proposal_sha256: String,
    capture_scope: String,
    participant_consent: String,
    privacy_label: String,
    retention: String,
    transfer: String,
    teaching: String,
    engram_tenant_id: String,
    engram_site_id: String,
    engram_purpose: String,
    producer_namespace: String,
    source_profile_sha256: String,
    controller_actor_id: String,
    native_tenant_id: String,
    native_site_id: String,
    native_operator_id: String,
}
