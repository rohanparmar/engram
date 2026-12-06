use std::error::Error;

use engram_hub::replay::SiteReplayError;
use engram_replay::{EventId, ReplayError};

#[test]
fn site_replay_errors_are_stable_and_debug_redacted() {
    let event_id = EventId::from_bytes([0xab; 16]);
    let error = SiteReplayError::Replay(ReplayError::CausalCycle {
        cycle: vec![event_id, event_id],
    });

    assert_eq!(error.to_string(), "site event replay planning failed");
    assert_eq!(format!("{error:?}"), "SiteReplayError::Replay(<redacted>)");
    assert!(!format!("{error:?}").contains("171"));
    assert!(error.source().is_none());

    for (error, message) in [
        (
            SiteReplayError::EmptyEventSet,
            "site replay event set is empty",
        ),
        (
            SiteReplayError::InvalidEventId,
            "site replay event ID is invalid",
        ),
        (
            SiteReplayError::DuplicateEventId,
            "site replay event set contains a duplicate ID",
        ),
        (
            SiteReplayError::TooManyEvents,
            "site replay event set exceeds 64 events",
        ),
        (
            SiteReplayError::EventSetTooLarge,
            "site replay exact event bytes exceed 4194304 bytes",
        ),
        (
            SiteReplayError::AdmissionProfileMismatch,
            "site replay admission profile does not match stored provenance",
        ),
        (
            SiteReplayError::UnsupportedWorldTime,
            "site replay requires canonical Claim validity metadata",
        ),
        (
            SiteReplayError::TooManyClaimIntervals,
            "site replay exceeds 4096 Claim validity intervals",
        ),
        (
            SiteReplayError::IncompleteEventSet,
            "site replay event set is incomplete",
        ),
        (
            SiteReplayError::InvalidStoredState,
            "site replay stored event state is invalid",
        ),
        (
            SiteReplayError::Database,
            "site replay database operation failed",
        ),
    ] {
        assert_eq!(error.to_string(), message);
        assert!(!format!("{error:?}").contains("01989abc"));
        assert!(error.source().is_none());
    }
}
