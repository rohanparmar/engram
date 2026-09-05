//! Persistent entity registry with scoped `PostgreSQL` access.

pub(crate) mod postgres;

#[cfg(test)]
mod transaction_tests;

pub use postgres::{list_entities_in_scoped_transaction, AliasValidity, EntityRegistry};

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use uuid::Uuid;

const MAX_PURPOSE_BYTES: usize = 256;

/// Authenticated request facts installed transaction-locally before registry access.
#[derive(Clone, Eq, PartialEq)]
pub struct EntityRegistryContext {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
}

impl EntityRegistryContext {
    /// Builds a bounded context after request authentication and authorization.
    ///
    /// # Errors
    ///
    /// Rejects empty, surrounding-whitespace, control-bearing, or over-budget
    /// purposes.
    pub fn new(
        tenant_id: Uuid,
        site_id: Uuid,
        actor_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, EntityRegistryError> {
        let purpose = purpose.into();
        if !is_uuid_v7(tenant_id)
            || !is_uuid_v7(site_id)
            || !is_uuid_v7(actor_id)
            || purpose.is_empty()
            || purpose.len() > MAX_PURPOSE_BYTES
            || purpose.trim() != purpose
            || !purpose.as_bytes().iter().all(u8::is_ascii_graphic)
        {
            return Err(EntityRegistryError::InvalidContext);
        }
        Ok(Self {
            tenant_id,
            site_id,
            actor_id,
            purpose,
        })
    }

    pub(crate) const fn site_id(&self) -> Uuid {
        self.site_id
    }

    pub(crate) const fn actor_id(&self) -> Uuid {
        self.actor_id
    }

    pub(crate) fn purpose(&self) -> &str {
        &self.purpose
    }
}

fn is_uuid_v7(value: Uuid) -> bool {
    let bytes = value.as_bytes();
    bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2
}

impl Debug for EntityRegistryContext {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EntityRegistryContext")
            .field("tenant_id", &"[REDACTED]")
            .field("site_id", &"[REDACTED]")
            .field("actor_id", &"[REDACTED]")
            .field("purpose", &"[REDACTED]")
            .finish()
    }
}

/// Stable failures at the concrete entity-registry seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntityRegistryError {
    InvalidContext,
    LocalDatabaseRequired,
    InvalidRequest,
    NotFound,
    Conflict,
    AlreadyCompensated,
    Database,
    InvalidStoredState,
}

impl Display for EntityRegistryError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "entity registry context is invalid",
            Self::LocalDatabaseRequired => {
                "the no-TLS entity registry candidate requires a loopback or Unix-socket database"
            }
            Self::InvalidRequest => "entity registry request is invalid",
            Self::NotFound => "entity registry record was not found in the current scope",
            Self::Conflict => "entity registry request conflicts with current state",
            Self::AlreadyCompensated => "entity merge already has compensating history",
            Self::Database => "entity registry database operation failed",
            Self::InvalidStoredState => "entity registry stored state is invalid",
        })
    }
}

impl Error for EntityRegistryError {}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn uuid(value: u8) -> Uuid {
        let mut bytes = [0_u8; 16];
        bytes[6] = 0x70;
        bytes[8] = 0x80;
        bytes[15] = value;
        Uuid::from_bytes(bytes)
    }

    #[test]
    fn context_rejects_unbounded_purpose() {
        let tenant = uuid(1);
        let site = uuid(2);
        let actor = uuid(3);

        assert_eq!(
            EntityRegistryContext::new(tenant, site, actor, ""),
            Err(EntityRegistryError::InvalidContext)
        );
        assert_eq!(
            EntityRegistryContext::new(tenant, site, actor, " household"),
            Err(EntityRegistryError::InvalidContext)
        );
        assert_eq!(
            EntityRegistryContext::new(tenant, site, actor, "house\nhold"),
            Err(EntityRegistryError::InvalidContext)
        );
        assert_eq!(
            EntityRegistryContext::new(tenant, site, actor, "house\u{200b}hold"),
            Err(EntityRegistryError::InvalidContext)
        );
    }

    #[test]
    fn context_keeps_authenticated_scope_private() {
        let context = EntityRegistryContext::new(uuid(1), uuid(2), uuid(3), "household")
            .expect("bounded purpose should be accepted");
        let debug = format!("{context:?}");

        assert!(!debug.contains("00000000"));
        assert!(!debug.contains("household"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn context_rejects_non_uuid_v7_scope_ids() {
        assert_eq!(
            EntityRegistryContext::new(Uuid::nil(), uuid(2), uuid(3), "household"),
            Err(EntityRegistryError::InvalidContext)
        );
        assert_eq!(
            EntityRegistryContext::new(
                uuid(1),
                Uuid::from_bytes([0, 0, 0, 0, 0, 0, 0x40, 0, 0x80, 0, 0, 0, 0, 0, 0, 2]),
                uuid(3),
                "household",
            ),
            Err(EntityRegistryError::InvalidContext)
        );
        assert_eq!(
            EntityRegistryContext::new(uuid(1), uuid(2), Uuid::max(), "household"),
            Err(EntityRegistryError::InvalidContext)
        );
    }
}
