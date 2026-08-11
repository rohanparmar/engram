//! Bounded evidence primitives and a provisional MCAP catalog model.
//!
//! This crate does not parse MCAP, persist catalogs, adapt `EventEnvelope`, or
//! provide concrete storage clients. Its functionality-first catalog candidate
//! uses the explicitly provisional selector profile exported as
//! [`MCAP_SELECTOR_PROFILE`]. Stable locators never contain a presigned URL.
//! Off-site routing remains pure and default-deny: a caller must obtain an
//! [`AuthorizedReadPlan`] before a future I/O adapter is invoked.

#![forbid(unsafe_code)]

mod bounded;
mod catalog;
mod identity;
mod index;
mod locator;
mod privacy;
mod read_plan;
mod routing;
mod time;

pub use catalog::{
    CatalogError, CatalogReference, CatalogedMcap, EvidenceId, McapChannel, McapMessage,
    McapSelection, ResolvedEvidence, MCAP_SELECTOR_PROFILE,
};
pub use identity::{ContentSha256, HashError};
pub use index::{
    ChannelId, FrameIndex, MessageRecordOffset, OpaqueMessageOrder, PerChannelMessageOrder,
    RawChannelIndexFact, RawMessageIndexFact, SchemaId,
};
pub use locator::{LocalLocator, S3CompatibleLocator, StableLocator};
pub use privacy::PrivacyClass;
pub use read_plan::{ByteRange, ProvisionalReadExtent, ProvisionalReadPlan, ReadPlanError};
pub use routing::{
    AuthorizedReadPlan, ExplicitOffSiteAuthorization, OffSiteDestination, RoutePolicy,
    RoutingError, RoutingTarget,
};
pub use time::{RawNanoseconds, RawTimeError};

pub use bounded::{EvidenceField, ValidationError, MAX_SAFE_DIAGNOSTIC_BYTES};
