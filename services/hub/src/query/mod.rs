//! Bounded, purpose-scoped query adapters over canonical Hub history.

mod time;

pub use engram_query::time::{
    ClaimTimeQuery, HistoricalDiffQuery, RecordTimeSelector, WorldTimeSelector,
};
pub use time::{BitemporalClaimPage, HistoricalClaimDiffPage, RecordTimeBasis, TimeCursor};
