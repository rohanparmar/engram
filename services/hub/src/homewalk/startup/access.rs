//! Explicit startup-only storage allowlist; current source/consent remain separate.

use std::collections::HashMap;

use engram_evidence::{EvidenceId, LocalLocator, PrivacyClass, StableLocator};
use serde::Deserialize;
use uuid::Uuid;

use super::{super::admission::LocalHomewalkContext, Error};
use crate::evidence::{EvidenceAccessContext, EvidenceAccessPolicy, EvidenceOperation};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Entry {
    evidence_id: String,
    root_id: String,
    relative_path: String,
    privacy_class: Privacy,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Privacy {
    Public,
    SiteInternal,
    Personal,
    SensitivePersonal,
    RestrictedOperational,
    SafetyCritical,
}

impl From<Privacy> for PrivacyClass {
    fn from(value: Privacy) -> Self {
        match value {
            Privacy::Public => Self::Public,
            Privacy::SiteInternal => Self::SiteInternal,
            Privacy::Personal => Self::Personal,
            Privacy::SensitivePersonal => Self::SensitivePersonal,
            Privacy::RestrictedOperational => Self::RestrictedOperational,
            Privacy::SafetyCritical => Self::SafetyCritical,
        }
    }
}

pub(super) struct Policy {
    context: EvidenceAccessContext,
    entries: HashMap<EvidenceId, (StableLocator, PrivacyClass)>,
}

impl Policy {
    pub fn new(context: &LocalHomewalkContext, entries: Vec<Entry>) -> Result<Self, Error> {
        if entries.is_empty() || entries.len() > 4096 {
            return Err(Error);
        }
        let mut checked = HashMap::new();
        for entry in entries {
            let id = Uuid::parse_str(&entry.evidence_id).map_err(|_| Error)?;
            if id.get_version_num() != 7
                || id.get_variant() != uuid::Variant::RFC4122
                || id.to_string() != entry.evidence_id
            {
                return Err(Error);
            }
            let locator =
                LocalLocator::new(&entry.root_id, &entry.relative_path).map_err(|_| Error)?;
            if checked
                .insert(
                    EvidenceId::new(*id.as_bytes()),
                    (StableLocator::Local(locator), entry.privacy_class.into()),
                )
                .is_some()
            {
                return Err(Error);
            }
        }
        Ok(Self {
            context: EvidenceAccessContext::new(
                *context.tenant_id().as_bytes(),
                *context.site_id().as_bytes(),
                *context.operator_actor_id().as_bytes(),
                context.purpose(),
            )
            .map_err(|_| Error)?,
            entries: checked,
        })
    }
}

impl EvidenceAccessPolicy for Policy {
    fn authorize_catalog_lookup(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
    ) -> bool {
        context == &self.context
            && operation == EvidenceOperation::OpenEventReference
            && self.entries.contains_key(&evidence_id)
    }
    fn authorize(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        privacy: PrivacyClass,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|(_, expected)| *expected == privacy)
    }
    fn authorize_source(
        &self,
        context: &EvidenceAccessContext,
        operation: EvidenceOperation,
        evidence_id: EvidenceId,
        locator: &StableLocator,
    ) -> bool {
        self.authorize_catalog_lookup(context, operation, evidence_id)
            && self
                .entries
                .get(&evidence_id)
                .is_some_and(|(expected, _)| expected == locator)
    }
}
