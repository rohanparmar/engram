//! Append-only Claim storage with scoped `PostgreSQL` access.

mod edges;
pub(crate) mod postgres;

pub(crate) use edges::append_claim_evidence_relation_in_transaction;
pub use edges::{canonical_v1_lineage_from_row, CANONICAL_V1_LINEAGE_SELECT_COLUMNS};
pub use postgres::{
    canonical_claim_from_row, local_database_config, ClaimStore, CANONICAL_CLAIM_SELECT_COLUMNS,
};

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use engram_core::claim::Claim;
use engram_core::claim_edge::{ClaimEvidenceRelation, ClaimRelation, EdgeId};
use engram_core::entity::ClaimId;
use uuid::Uuid;

const MAX_PURPOSE_BYTES: usize = 256;
const MAX_CLAIM_PAGE_SIZE: u8 = 16;

/// Authenticated request facts installed transaction-locally before Claim access.
#[derive(Clone, Eq, PartialEq)]
pub struct ClaimStoreContext {
    tenant_id: Uuid,
    site_id: Uuid,
    actor_id: Uuid,
    purpose: String,
}

impl ClaimStoreContext {
    /// Builds a bounded context after request authentication and authorization.
    ///
    /// # Errors
    ///
    /// Rejects non-v7 scope IDs and empty, surrounding-whitespace,
    /// control-bearing, or over-budget purposes.
    pub fn new(
        tenant_id: Uuid,
        site_id: Uuid,
        actor_id: Uuid,
        purpose: impl Into<String>,
    ) -> Result<Self, ClaimStoreError> {
        let purpose = purpose.into();
        if !is_uuid_v7(tenant_id)
            || !is_uuid_v7(site_id)
            || !is_uuid_v7(actor_id)
            || purpose.is_empty()
            || purpose.len() > MAX_PURPOSE_BYTES
            || purpose.trim() != purpose
            || !purpose.as_bytes().iter().all(u8::is_ascii_graphic)
        {
            return Err(ClaimStoreError::InvalidContext);
        }
        Ok(Self {
            tenant_id,
            site_id,
            actor_id,
            purpose,
        })
    }

    /// Authenticated tenant installed into every scoped transaction.
    #[must_use]
    pub const fn tenant_id(&self) -> Uuid {
        self.tenant_id
    }

    /// Authenticated site installed into every scoped transaction.
    #[must_use]
    pub const fn site_id(&self) -> Uuid {
        self.site_id
    }

    /// Authenticated actor installed into every scoped transaction.
    #[must_use]
    pub const fn actor_id(&self) -> Uuid {
        self.actor_id
    }

    /// Bounded purpose installed into every scoped transaction.
    #[must_use]
    pub fn purpose(&self) -> &str {
        &self.purpose
    }
}

/// Installs an authenticated Claim-store context into a caller-owned
/// transaction before any scoped read or write.
///
/// The caller owns the transaction isolation level and commit/rollback.
///
/// # Errors
///
/// Returns a redacted database failure when role or transaction-local scope
/// installation fails.
pub async fn scope_claim_transaction(
    transaction: &tokio_postgres::Transaction<'_>,
    context: &ClaimStoreContext,
) -> Result<(), ClaimStoreError> {
    postgres::scope_transaction(transaction, context).await
}

fn is_uuid_v7(value: Uuid) -> bool {
    let bytes = value.as_bytes();
    bytes[6] >> 4 == 7 && bytes[8] >> 6 == 2
}

impl Debug for ClaimStoreContext {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClaimStoreContext")
            .field("tenant_id", &"[REDACTED]")
            .field("site_id", &"[REDACTED]")
            .field("actor_id", &"[REDACTED]")
            .field("purpose", &"[REDACTED]")
            .finish()
    }
}

/// Stable, value-free failures at the concrete Claim-store seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimStoreError {
    InvalidContext,
    LocalDatabaseRequired,
    InvalidRequest,
    NotFound,
    Conflict,
    Database,
    InvalidStoredState,
}

impl Display for ClaimStoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidContext => "claim store context is invalid",
            Self::LocalDatabaseRequired => {
                "the no-TLS claim store candidate requires a loopback or Unix-socket database"
            }
            Self::InvalidRequest => "claim store request is invalid",
            Self::NotFound => "claim store prerequisite was not found in the current scope",
            Self::Conflict => "claim store request conflicts with durable state",
            Self::Database => "claim store database operation failed",
            Self::InvalidStoredState => "claim store durable state is invalid",
        })
    }
}

impl Error for ClaimStoreError {}

/// Opaque exclusive cursor for deterministic Claim-ID paging.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct ClaimCursor(ClaimId);

impl ClaimCursor {
    /// Starts the next page strictly after a previously observed Claim.
    #[must_use]
    pub const fn new(claim_id: ClaimId) -> Self {
        Self(claim_id)
    }
}

impl Debug for ClaimCursor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("ClaimCursor")
            .field(&"[REDACTED]")
            .finish()
    }
}

/// Opaque exclusive cursor for deterministic canonical-v1 lineage paging.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct LineageCursor(EdgeId);

impl LineageCursor {
    /// Starts the next page strictly after a previously observed lineage Edge.
    #[must_use]
    pub const fn new(edge_id: EdgeId) -> Self {
        Self(edge_id)
    }
}

impl Debug for LineageCursor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("LineageCursor")
            .field(&"[REDACTED]")
            .finish()
    }
}

/// Caller-selected Claim page size with a hard worst-case row-buffer bound.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageLimit(u8);

impl PageLimit {
    /// Builds a limit in the supported inclusive range `1..=16`.
    ///
    /// # Errors
    ///
    /// Rejects zero and values above the bounded page maximum.
    pub const fn new(value: u8) -> Result<Self, ClaimStoreError> {
        if value == 0 || value > MAX_CLAIM_PAGE_SIZE {
            Err(ClaimStoreError::InvalidRequest)
        } else {
            Ok(Self(value))
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// One deterministic canonical-v1 Claim page and its continuation cursor.
pub struct CanonicalClaimPage {
    claims: Vec<Claim>,
    next_cursor: Option<ClaimCursor>,
}

impl CanonicalClaimPage {
    fn new(claims: Vec<Claim>, next_cursor: Option<ClaimCursor>) -> Self {
        Self {
            claims,
            next_cursor,
        }
    }

    #[must_use]
    pub fn claims(&self) -> &[Claim] {
        &self.claims
    }

    #[must_use]
    pub const fn next_cursor(&self) -> Option<ClaimCursor> {
        self.next_cursor
    }
}

impl Debug for CanonicalClaimPage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalClaimPage")
            .field("claims", &"[REDACTED]")
            .field("next_cursor", &self.next_cursor)
            .finish()
    }
}

/// One immutable canonical-v1 direct-lineage record.
#[derive(Clone, PartialEq)]
pub enum CanonicalV1LineageEntry {
    Claim(ClaimRelation),
    Evidence(ClaimEvidenceRelation),
}

impl CanonicalV1LineageEntry {
    /// Returns the opaque identity used for deterministic paging.
    #[must_use]
    pub const fn edge_id(&self) -> EdgeId {
        match self {
            Self::Claim(relation) => relation.edge_id(),
            Self::Evidence(relation) => relation.edge_id(),
        }
    }
}

impl Debug for CanonicalV1LineageEntry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Claim(_) => "CanonicalV1LineageEntry::Claim([REDACTED])",
            Self::Evidence(_) => "CanonicalV1LineageEntry::Evidence([REDACTED])",
        })
    }
}

/// One bounded page of direct incident canonical-v1 lineage.
pub struct CanonicalV1LineagePage {
    entries: Vec<CanonicalV1LineageEntry>,
    next_cursor: Option<LineageCursor>,
}

impl CanonicalV1LineagePage {
    fn new(entries: Vec<CanonicalV1LineageEntry>, next_cursor: Option<LineageCursor>) -> Self {
        Self {
            entries,
            next_cursor,
        }
    }

    #[must_use]
    pub fn entries(&self) -> &[CanonicalV1LineageEntry] {
        &self.entries
    }

    #[must_use]
    pub const fn next_cursor(&self) -> Option<LineageCursor> {
        self.next_cursor
    }
}

impl Debug for CanonicalV1LineagePage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalV1LineagePage")
            .field("entries", &"[REDACTED]")
            .field("next_cursor", &self.next_cursor)
            .finish()
    }
}

/// Whether an append created durable history or classified an exact retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimAppendStatus {
    Accepted,
    Duplicate,
}

/// Database-owned receipt returned for both a new append and an exact retry.
pub struct ClaimAppendReceipt {
    status: ClaimAppendStatus,
    claim: Claim,
    append_request_sha256: [u8; 32],
}

impl ClaimAppendReceipt {
    fn new(status: ClaimAppendStatus, claim: Claim, append_request_sha256: [u8; 32]) -> Self {
        Self {
            status,
            claim,
            append_request_sha256,
        }
    }

    /// Append classification.
    #[must_use]
    pub const fn status(&self) -> ClaimAppendStatus {
        self.status
    }

    /// Exact stored Claim, including its database-owned record time.
    #[must_use]
    pub const fn claim(&self) -> &Claim {
        &self.claim
    }

    /// Exact digest stored with the accepted append request.
    #[must_use]
    pub const fn append_request_sha256(&self) -> &[u8; 32] {
        &self.append_request_sha256
    }
}

impl Debug for ClaimAppendReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ClaimAppendReceipt")
            .field("status", &self.status)
            .field("claim", &"[REDACTED]")
            .field("append_request_sha256", &"[REDACTED]")
            .finish()
    }
}

/// Whether a lineage append created history or classified an exact retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineageAppendStatus {
    Accepted,
    Duplicate,
}

/// Database-owned typed receipt returned for a new lineage append or exact retry.
pub struct LineageAppendReceipt<T> {
    status: LineageAppendStatus,
    relation: T,
    append_request_sha256: [u8; 32],
}

impl<T> LineageAppendReceipt<T> {
    fn new(status: LineageAppendStatus, relation: T, append_request_sha256: [u8; 32]) -> Self {
        Self {
            status,
            relation,
            append_request_sha256,
        }
    }

    #[must_use]
    pub const fn status(&self) -> LineageAppendStatus {
        self.status
    }

    #[must_use]
    pub const fn relation(&self) -> &T {
        &self.relation
    }

    #[must_use]
    pub const fn append_request_sha256(&self) -> &[u8; 32] {
        &self.append_request_sha256
    }
}

impl<T> Debug for LineageAppendReceipt<T> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LineageAppendReceipt")
            .field("status", &self.status)
            .field("relation", &"[REDACTED]")
            .field("append_request_sha256", &"[REDACTED]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        for invalid in ["", " household", "house\nhold", "house\u{200b}hold"] {
            assert_eq!(
                ClaimStoreContext::new(tenant, site, actor, invalid),
                Err(ClaimStoreError::InvalidContext)
            );
        }
        assert_eq!(
            ClaimStoreContext::new(tenant, site, actor, "x".repeat(MAX_PURPOSE_BYTES + 1)),
            Err(ClaimStoreError::InvalidContext)
        );
    }

    #[test]
    fn context_keeps_authenticated_scope_private() {
        let context = ClaimStoreContext::new(uuid(1), uuid(2), uuid(3), "household")
            .expect("bounded purpose should be accepted");
        let debug = format!("{context:?}");

        assert!(!debug.contains("00000000"));
        assert!(!debug.contains("household"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn context_rejects_non_uuid_v7_scope_ids() {
        assert_eq!(
            ClaimStoreContext::new(Uuid::nil(), uuid(2), uuid(3), "household"),
            Err(ClaimStoreError::InvalidContext)
        );
        assert_eq!(
            ClaimStoreContext::new(uuid(1), Uuid::max(), uuid(3), "household"),
            Err(ClaimStoreError::InvalidContext)
        );
        assert_eq!(
            ClaimStoreContext::new(uuid(1), uuid(2), Uuid::nil(), "household"),
            Err(ClaimStoreError::InvalidContext)
        );
    }

    #[test]
    fn errors_do_not_include_request_identifiers_or_values() {
        for error in [
            ClaimStoreError::InvalidContext,
            ClaimStoreError::LocalDatabaseRequired,
            ClaimStoreError::InvalidRequest,
            ClaimStoreError::NotFound,
            ClaimStoreError::Conflict,
            ClaimStoreError::Database,
            ClaimStoreError::InvalidStoredState,
        ] {
            assert!(!error.to_string().contains("00000000"));
            assert!(!format!("{error:?}").contains("household"));
        }
    }

    #[test]
    fn page_limit_is_strictly_bounded() {
        assert_eq!(PageLimit::new(0), Err(ClaimStoreError::InvalidRequest));
        assert_eq!(PageLimit::new(1).map(PageLimit::get), Ok(1));
        assert_eq!(
            PageLimit::new(MAX_CLAIM_PAGE_SIZE).map(PageLimit::get),
            Ok(MAX_CLAIM_PAGE_SIZE)
        );
        assert_eq!(
            PageLimit::new(MAX_CLAIM_PAGE_SIZE + 1),
            Err(ClaimStoreError::InvalidRequest)
        );
    }

    #[test]
    fn claim_cursor_keeps_the_claim_identity_private() {
        let claim_id = ClaimId::from_bytes(*uuid(9).as_bytes()).expect("UUIDv7 Claim ID");
        let debug = format!("{:?}", ClaimCursor::new(claim_id));

        assert!(!debug.contains("00000000"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn lineage_cursor_keeps_the_edge_identity_private() {
        let edge_id = EdgeId::from_bytes(*uuid(9).as_bytes()).expect("UUIDv7 Edge ID");
        let debug = format!("{:?}", LineageCursor::new(edge_id));

        assert!(!debug.contains("00000000"));
        assert!(debug.contains("REDACTED"));
    }
}
