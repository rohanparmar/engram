use engram_core::proto::{EventEnvelope, HybridLogicalClock};
use engram_replay::{
    plan, EventId, ReplayAmbiguityReason, ReplayError, ReplayEvent, ReplayEventError,
    ReplayIdentifierField, ReplayLimits, ReplayMode, ReplayRequest, ReplayTieBreaker,
    ReplayTimestampField, REPLAY_SEMANTIC_PROFILE,
};
use prost_types::Timestamp;

#[test]
fn clock_skew_cannot_put_child_before_causal_parent_independent_of_input_order() {
    let parent = event(2, &[], 200, 0, 200, 2);
    let child = event(1, &[2], 100, 0, 100, 1);
    let expected = vec![EventId::from_bytes(id(2)), EventId::from_bytes(id(1))];

    for events in [vec![parent.clone(), child.clone()], vec![child, parent]] {
        let replay_events = events
            .iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");
        let result = plan(ReplayRequest::new(
            ReplayMode::ObservedTime,
            ReplayLimits::new(2, 1, 1, 1, 1),
            replay_events,
        ))
        .expect("causal graph is valid");

        assert_eq!(result.ordered_event_ids(), expected.as_slice());
        assert!(result.ambiguities().is_empty());
    }
}

#[test]
fn world_time_is_an_explicit_source_gap_before_resource_or_identity_validation() {
    let envelope = event(1, &[], 1, 0, 1, 0);
    let replay_event = ReplayEvent::try_from(&envelope).expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::WorldTime,
        ReplayLimits::new(0, 0, 0, 0, 0),
        vec![replay_event.clone(), replay_event],
    ))
    .expect_err("EventEnvelope has no Claim-valid world-time source");

    assert_eq!(error, ReplayError::UnsupportedWorldTime);
}

#[test]
fn disjoint_observed_time_windows_precede_stable_tie_breakers() {
    let earlier = event(2, &[], 100, 100, 300, 9);
    let later = event(1, &[], 101, 100, 200, 1);
    let replay_events = [&later, &earlier]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 1),
        replay_events,
    ))
    .expect("disjoint observed windows are orderable");

    assert_eq!(
        result.ordered_event_ids(),
        [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))]
    );
    assert!(result.ambiguities().is_empty());
}

#[test]
fn touching_observed_window_endpoints_remain_ambiguous() {
    let first = event(1, &[], 0, 1_000, 0, 1);
    let second = event(2, &[], 2, 1_000, 2, 2);
    let replay_events = [&second, &first]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 1),
        replay_events,
    ))
    .expect("closed intervals that touch have no definite order");

    assert_eq!(result.ambiguities().len(), 1);
    assert_eq!(
        result.ambiguities()[0].reason(),
        ReplayAmbiguityReason::OverlappingObservedTime
    );
}

#[test]
fn only_envelope_uncertainty_changes_the_observed_time_outcome() {
    let first = event(1, &[], 0, 0, 0, 1);
    let second = event(2, &[], 2, 0, 2, 2);
    let plan_for = |envelopes: [&EventEnvelope; 2]| {
        let replay_events = envelopes
            .into_iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");
        plan(ReplayRequest::new(
            ReplayMode::ObservedTime,
            ReplayLimits::new(2, 0, 0, 1, 1),
            replay_events,
        ))
        .expect("fixture remains within its receipt bound")
    };
    let baseline = plan_for([&first, &second]);

    let mut hlc_uncertain = first.clone();
    hlc_uncertain
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .source_clock_uncertainty_ms = u32::MAX;
    assert_eq!(plan_for([&hlc_uncertain, &second]), baseline);

    let mut envelope_uncertain = first;
    envelope_uncertain.clock_uncertainty_ms = 2_000;
    let changed = plan_for([&envelope_uncertain, &second]);
    assert_eq!(changed.ambiguities().len(), 1);
    assert_ne!(changed, baseline);
}

#[test]
fn overlapping_observed_windows_use_hlc_and_preserve_pairwise_ambiguity() {
    let mut first = event(1, &[], 100, 1_000, 100, 9);
    let mut second = event(2, &[], 101, 1_000, 101, 1);
    first
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 200;
    second
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 100;
    let replay_events = [&first, &second]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 1),
        replay_events,
    ))
    .expect("overlap is surfaced rather than rejected");

    assert_eq!(
        result.ordered_event_ids(),
        [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))]
    );
    assert_eq!(result.ambiguities().len(), 1);
    assert_eq!(
        result.ambiguities()[0].first_event_id(),
        EventId::from_bytes(id(1))
    );
    assert_eq!(
        result.ambiguities()[0].second_event_id(),
        EventId::from_bytes(id(2))
    );
    assert_eq!(
        result.ambiguities()[0].reason(),
        ReplayAmbiguityReason::OverlappingObservedTime
    );
    assert_eq!(result.ambiguities()[0].mode(), ReplayMode::ObservedTime);
    assert_eq!(
        result.ambiguities()[0].emitted_first_event_id(),
        EventId::from_bytes(id(2))
    );
    assert_eq!(
        result.ambiguities()[0].tie_breaker(),
        ReplayTieBreaker::HybridLogicalClock
    );
}

#[test]
fn overlapping_observed_windows_remain_pairwise_not_transitive() {
    let mut first = event(1, &[], 0, 1_000, 0, 0);
    let mut middle = event(2, &[], 1, 1_000, 1, 0);
    let mut last = event(3, &[], 3, 1_000, 3, 0);
    first
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 300;
    middle
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 200;
    last.hlc.as_mut().expect("fixture has HLC").physical_time_ms = 100;
    let replay_events = [&last, &middle, &first]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 0, 0, 3, 2),
        replay_events,
    ))
    .expect("pairwise overlap remains bounded and deterministic");

    assert_eq!(
        result.ordered_event_ids(),
        [
            EventId::from_bytes(id(2)),
            EventId::from_bytes(id(1)),
            EventId::from_bytes(id(3)),
        ]
    );
    assert_eq!(
        result
            .ambiguities()
            .iter()
            .map(|ambiguity| (ambiguity.first_event_id(), ambiguity.second_event_id()))
            .collect::<Vec<_>>(),
        [
            (EventId::from_bytes(id(1)), EventId::from_bytes(id(2))),
            (EventId::from_bytes(id(2)), EventId::from_bytes(id(3))),
        ]
    );
    assert_eq!(
        result.ambiguities()[1].tie_breaker(),
        ReplayTieBreaker::TraversalReadiness,
        "event 3 is ready but outside event 2's temporal frontier",
    );
}

#[test]
fn ambiguity_tie_source_records_traversal_readiness_not_a_post_hoc_pair_order() {
    let mut emitted = event(1, &[], 5, 5_000, 5, 0);
    let mut blocker = event(2, &[], 0, 1_000, 0, 0);
    let mut waiting = event(3, &[2], 7, 5_000, 7, 0);
    emitted
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 0;
    blocker
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 1;
    waiting
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = -1;
    let replay_events = [&waiting, &blocker, &emitted]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 1, 1, 3, 2),
        replay_events,
    ))
    .expect("arrival-independent traversal preserves ambiguity provenance");

    assert_eq!(
        result.ordered_event_ids(),
        [
            EventId::from_bytes(id(1)),
            EventId::from_bytes(id(2)),
            EventId::from_bytes(id(3)),
        ]
    );
    let receipt = result
        .ambiguities()
        .iter()
        .find(|ambiguity| {
            ambiguity.first_event_id() == EventId::from_bytes(id(1))
                && ambiguity.second_event_id() == EventId::from_bytes(id(3))
        })
        .expect("emitted and waiting events overlap");
    assert_eq!(receipt.emitted_first_event_id(), EventId::from_bytes(id(1)));
    assert_eq!(receipt.tie_breaker(), ReplayTieBreaker::TraversalReadiness);
}

#[test]
fn causal_cycle_error_is_a_closed_path_without_downstream_events() {
    let second = event(2, &[3], 2, 0, 2, 0);
    let third = event(3, &[2], 3, 0, 3, 0);
    let downstream = event(4, &[3], 4, 0, 4, 0);
    for envelopes in [
        vec![downstream.clone(), third.clone(), second.clone()],
        vec![second.clone(), downstream.clone(), third.clone()],
    ] {
        let replay_events = envelopes
            .iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");

        let error = plan(ReplayRequest::new(
            ReplayMode::ObservedTime,
            ReplayLimits::new(3, 3, 1, 3, 0),
            replay_events,
        ))
        .expect_err("causal cycle cannot produce a replay plan");

        assert_eq!(
            error,
            ReplayError::CausalCycle {
                cycle: vec![
                    EventId::from_bytes(id(2)),
                    EventId::from_bytes(id(3)),
                    EventId::from_bytes(id(2)),
                ],
            }
        );
    }
}

#[test]
fn aggregate_causal_edge_limit_is_enforced() {
    let parent = event(1, &[], 1, 0, 1, 0);
    let second = event(2, &[1], 2, 0, 2, 0);
    let third = event(3, &[1], 3, 0, 3, 0);
    let replay_events = [&parent, &second, &third]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 1, 1, 3, 0),
        replay_events,
    ))
    .expect_err("aggregate causal edges exceed the caller's bound");

    assert_eq!(
        error,
        ReplayError::ResourceLimitExceeded {
            resource: engram_replay::ReplayResource::CausalEdges,
            limit: 1,
        }
    );
}

#[test]
fn pairwise_relation_limit_is_checked_before_pair_receipt_limits() {
    let replay_events = [
        event(1, &[], 10, 0, 10, 0),
        event(2, &[], 10, 0, 10, 0),
        event(3, &[], 10, 0, 10, 0),
    ]
    .iter()
    .map(ReplayEvent::try_from)
    .collect::<Result<Vec<_>, _>>()
    .expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 0, 0, 2, 0),
        replay_events,
    ))
    .expect_err("three event pairs exceed the caller's pairwise work bound");

    assert_eq!(
        error,
        ReplayError::ResourceLimitExceeded {
            resource: engram_replay::ReplayResource::PairwiseRelations,
            limit: 2,
        }
    );
}

#[test]
fn missing_causal_parent_is_a_typed_canonical_error() {
    let child = event(2, &[1], 2, 0, 2, 0);
    let replay_event = ReplayEvent::try_from(&child).expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(1, 1, 1, 0, 0),
        vec![replay_event],
    ))
    .expect_err("closed replay set cannot omit a causal parent");

    assert_eq!(
        error,
        ReplayError::MissingCausalParent {
            event_id: EventId::from_bytes(id(2)),
            parent_event_id: EventId::from_bytes(id(1)),
        }
    );
}

#[test]
fn duplicate_event_identity_is_rejected() {
    let envelope = event(1, &[], 1, 0, 1, 0);
    let replay_event = ReplayEvent::try_from(&envelope).expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 0),
        vec![replay_event.clone(), replay_event],
    ))
    .expect_err("a set cannot contain one event twice");

    assert_eq!(
        error,
        ReplayError::DuplicateEvent {
            event_id: EventId::from_bytes(id(1)),
        }
    );
}

#[test]
fn conflicting_event_identity_is_equivocation_in_either_input_order() {
    let original = event(1, &[], 1, 0, 1, 0);
    let mut conflict = original.clone();
    conflict.content_hash = vec![99; 32];
    let original = ReplayEvent::try_from(&original).expect("fixture metadata is valid");
    let conflict = ReplayEvent::try_from(&conflict).expect("fixture metadata is valid");

    for events in [
        vec![original.clone(), conflict.clone()],
        vec![conflict.clone(), original.clone()],
    ] {
        let error = plan(ReplayRequest::new(
            ReplayMode::ObservedTime,
            ReplayLimits::new(2, 0, 0, 1, 0),
            events,
        ))
        .expect_err("one event ID cannot name conflicting immutable content");

        assert_eq!(
            error,
            ReplayError::EventEquivocation {
                event_id: EventId::from_bytes(id(1)),
            }
        );
    }
}

#[test]
fn mixed_tenant_or_site_scope_is_rejected() {
    let first = event(1, &[], 1, 0, 1, 0);
    let mut second = event(2, &[], 2, 0, 2, 0);
    second.site_id = id(242).to_vec();
    let replay_events = [&first, &second]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 0),
        replay_events,
    ))
    .expect_err("a replay plan cannot cross trusted scope");

    assert_eq!(error, ReplayError::MixedScope);
}

#[test]
fn record_time_mode_uses_exact_recorded_time_not_observation_time() {
    let mut observed_first = event(1, &[], 0, u32::MAX, 10, 0);
    let mut recorded_first = event(2, &[], 10, 0, 10, 0);
    observed_first
        .recorded_at
        .as_mut()
        .expect("fixture has record time")
        .nanos = 900;
    recorded_first
        .recorded_at
        .as_mut()
        .expect("fixture has record time")
        .nanos = 100;
    let replay_events = [&observed_first, &recorded_first]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::RecordTime,
        ReplayLimits::new(2, 0, 0, 1, 0),
        replay_events,
    ))
    .expect("record timestamps are distinct");

    assert_eq!(
        result.ordered_event_ids(),
        [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))]
    );
    assert!(result.ambiguities().is_empty());
}

#[test]
fn equal_time_and_hlc_use_event_id_as_the_final_tie_breaker() {
    let mut first = event(1, &[], 10, 0, 10, 7);
    let mut second = event(2, &[], 10, 0, 10, 7);
    for envelope in [&mut first, &mut second] {
        let hlc = envelope.hlc.as_mut().expect("fixture has HLC");
        hlc.physical_time_ms = 10_000;
        hlc.node_id = vec![9];
    }
    let replay_events = [&second, &first]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 1),
        replay_events,
    ))
    .expect("stable event identity completes the order");

    assert_eq!(
        result.ordered_event_ids(),
        [EventId::from_bytes(id(1)), EventId::from_bytes(id(2))]
    );
    assert_eq!(result.ambiguities().len(), 1);
    assert_eq!(
        result.ambiguities()[0].emitted_first_event_id(),
        EventId::from_bytes(id(1))
    );
    assert_eq!(
        result.ambiguities()[0].tie_breaker(),
        ReplayTieBreaker::EventId
    );
}

#[test]
fn causal_time_conflict_is_reported_without_reversing_the_direct_edge() {
    let parent = event(2, &[], 20, 0, 20, 2);
    let child = event(1, &[2], 10, 0, 10, 1);

    for mode in [ReplayMode::ObservedTime, ReplayMode::RecordTime] {
        let replay_events = [&child, &parent]
            .into_iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");
        let result = plan(ReplayRequest::new(
            mode,
            ReplayLimits::new(2, 1, 1, 1, 0),
            replay_events,
        ))
        .expect("causal precedence wins while preserving the time conflict");

        assert_eq!(result.mode(), mode);
        assert_eq!(result.profile(), REPLAY_SEMANTIC_PROFILE);
        assert_eq!(
            result.ordered_event_ids(),
            [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))]
        );
        assert!(result.ambiguities().is_empty());
        assert_eq!(result.causal_time_conflicts().len(), 1);
        let conflict = result.causal_time_conflicts()[0];
        assert_eq!(conflict.ancestor_event_id(), EventId::from_bytes(id(2)));
        assert_eq!(conflict.descendant_event_id(), EventId::from_bytes(id(1)));
        assert_eq!(conflict.mode(), mode);
    }
}

#[test]
fn causal_time_conflict_includes_a_conflicting_transitive_path() {
    let ancestor = event(3, &[], 10, 0, 10, 3);
    let middle = event(2, &[3], 5, 5_000, 5, 2);
    let descendant = event(1, &[2], 0, 0, 0, 1);
    let replay_events = [&descendant, &middle, &ancestor]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 2, 1, 3, 0),
        replay_events,
    ))
    .expect("the causal path remains authoritative");

    assert_eq!(
        result.ordered_event_ids(),
        [
            EventId::from_bytes(id(3)),
            EventId::from_bytes(id(2)),
            EventId::from_bytes(id(1)),
        ]
    );
    assert_eq!(result.causal_time_conflicts().len(), 1);
    assert_eq!(
        (
            result.causal_time_conflicts()[0].ancestor_event_id(),
            result.causal_time_conflicts()[0].descendant_event_id(),
        ),
        (EventId::from_bytes(id(3)), EventId::from_bytes(id(1)))
    );
}

#[test]
fn hlc_physical_logical_and_node_components_break_time_ties_in_order() {
    let mut physical = event(4, &[], 10, 0, 10, 99);
    let mut logical = event(3, &[], 10, 0, 10, 0);
    let mut node_first = event(2, &[], 10, 0, 10, 1);
    let mut node_last = event(1, &[], 10, 0, 10, 1);
    physical
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 0;
    for envelope in [&mut logical, &mut node_first, &mut node_last] {
        envelope
            .hlc
            .as_mut()
            .expect("fixture has HLC")
            .physical_time_ms = 1;
    }
    logical.hlc.as_mut().expect("fixture has HLC").node_id = vec![9];
    node_first.hlc.as_mut().expect("fixture has HLC").node_id = vec![0];
    node_last.hlc.as_mut().expect("fixture has HLC").node_id = vec![1];
    let replay_events = [&node_last, &node_first, &logical, &physical]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(4, 0, 0, 6, 6),
        replay_events,
    ))
    .expect("HLC tuple gives a stable total extension");

    assert_eq!(
        result.ordered_event_ids(),
        [
            EventId::from_bytes(id(4)),
            EventId::from_bytes(id(3)),
            EventId::from_bytes(id(2)),
            EventId::from_bytes(id(1)),
        ]
    );
    assert_eq!(result.ambiguities().len(), 6);
}

#[test]
fn direct_and_transitive_causal_pairs_are_not_reported_as_ambiguous() {
    let root = event(3, &[], 10, 1_000, 10, 3);
    let middle = event(2, &[3], 10, 1_000, 10, 2);
    let leaf = event(1, &[2], 10, 1_000, 10, 1);
    let replay_events = [&leaf, &root, &middle]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let result = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(3, 2, 1, 3, 0),
        replay_events,
    ))
    .expect("causal lineage removes time ambiguity");

    assert_eq!(
        result.ordered_event_ids(),
        [
            EventId::from_bytes(id(3)),
            EventId::from_bytes(id(2)),
            EventId::from_bytes(id(1)),
        ]
    );
    assert!(result.ambiguities().is_empty());
}

#[test]
fn zero_ambiguity_limit_fails_before_returning_a_receipt() {
    let first = event(1, &[], 10, 0, 10, 1);
    let second = event(2, &[], 10, 0, 10, 2);
    let replay_events = [&first, &second]
        .into_iter()
        .map(ReplayEvent::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture metadata is valid");

    let error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 0, 0, 1, 0),
        replay_events,
    ))
    .expect_err("ambiguity receipt exceeds the caller's zero bound");

    assert_eq!(
        error,
        ReplayError::ResourceLimitExceeded {
            resource: engram_replay::ReplayResource::Ambiguities,
            limit: 0,
        }
    );
}

#[test]
fn limit_sized_equal_time_frontier_is_stable_in_both_modes() {
    const EVENT_COUNT: usize = 64;
    const PAIR_COUNT: usize = EVENT_COUNT * (EVENT_COUNT - 1) / 2;

    let envelopes = (1..=EVENT_COUNT)
        .rev()
        .map(|number| {
            event(
                u8::try_from(number).expect("fixture ID fits u8"),
                &[],
                10,
                0,
                10,
                0,
            )
        })
        .collect::<Vec<_>>();
    let expected = (1..=EVENT_COUNT)
        .map(|number| EventId::from_bytes(id(u8::try_from(number).expect("fixture ID fits u8"))))
        .collect::<Vec<_>>();

    for mode in [ReplayMode::ObservedTime, ReplayMode::RecordTime] {
        let replay_events = envelopes
            .iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");
        let result = plan(ReplayRequest::new(
            mode,
            ReplayLimits::new(EVENT_COUNT, 0, 0, PAIR_COUNT, PAIR_COUNT),
            replay_events,
        ))
        .expect("the complete equal-time frontier fits caller-owned bounds");

        assert_eq!(result.ordered_event_ids(), expected);
        assert_eq!(result.ambiguities().len(), PAIR_COUNT);
        assert!(result
            .ambiguities()
            .iter()
            .all(|ambiguity| ambiguity.tie_breaker() == ReplayTieBreaker::HybridLogicalClock));
        assert!(result.causal_time_conflicts().is_empty());
    }
}

#[test]
fn zero_event_and_parent_limits_are_enforced() {
    let parent =
        ReplayEvent::try_from(&event(1, &[], 1, 0, 1, 0)).expect("fixture metadata is valid");
    let event_error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(0, 0, 0, 0, 0),
        vec![parent.clone()],
    ))
    .expect_err("one event exceeds a zero event bound");
    assert_eq!(
        event_error,
        ReplayError::ResourceLimitExceeded {
            resource: engram_replay::ReplayResource::Events,
            limit: 0,
        }
    );

    let child =
        ReplayEvent::try_from(&event(2, &[1], 2, 0, 2, 0)).expect("fixture metadata is valid");
    let parent_error = plan(ReplayRequest::new(
        ReplayMode::ObservedTime,
        ReplayLimits::new(2, 1, 0, 1, 0),
        vec![parent, child],
    ))
    .expect_err("one parent exceeds a zero per-event parent bound");
    assert_eq!(
        parent_error,
        ReplayError::ResourceLimitExceeded {
            resource: engram_replay::ReplayResource::CausalParentsPerEvent,
            limit: 0,
        }
    );
}

#[test]
fn protobuf_timestamp_and_uncertainty_extremes_do_not_overflow() {
    let mut earliest = event(2, &[], -62_135_596_800, u32::MAX, -62_135_596_800, 0);
    let mut latest = event(1, &[], 253_402_300_799, u32::MAX, 253_402_300_799, 0);
    earliest
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = i64::MAX;
    latest
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = i64::MIN;
    latest
        .observed_at
        .as_mut()
        .expect("fixture has observation time")
        .nanos = 999_999_999;
    latest
        .recorded_at
        .as_mut()
        .expect("fixture has record time")
        .nanos = 999_999_999;
    let expected = [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))];

    for mode in [ReplayMode::ObservedTime, ReplayMode::RecordTime] {
        let replay_events = [&latest, &earliest]
            .into_iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("extreme fixture metadata is valid");
        let result = plan(ReplayRequest::new(
            mode,
            ReplayLimits::new(2, 0, 0, 1, 0),
            replay_events,
        ))
        .expect("i128 time arithmetic preserves the complete domain");

        assert_eq!(result.ordered_event_ids(), expected);
        assert!(result.ambiguities().is_empty());
    }
}

#[test]
fn sixty_four_seeded_arrival_permutations_produce_one_replay_plan() {
    let root = event(5, &[], 10, 0, 10, 5);
    let child = event(1, &[5], 0, 0, 0, 1);
    let first = event(2, &[], 1, 0, 1, 2);
    let second = event(3, &[], 2, 0, 2, 3);
    let mut overlap = event(4, &[], 2, 0, 2, 4);
    overlap
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .physical_time_ms = 1;
    let source = vec![root, child, first, second, overlap];
    let expected_order = [
        EventId::from_bytes(id(2)),
        EventId::from_bytes(id(4)),
        EventId::from_bytes(id(3)),
        EventId::from_bytes(id(5)),
        EventId::from_bytes(id(1)),
    ];
    let mut baseline = None;

    for seed in 0..64 {
        let mut permutation = source.clone();
        seeded_shuffle(&mut permutation, seed);
        let replay_events = permutation
            .iter()
            .map(ReplayEvent::try_from)
            .collect::<Result<Vec<_>, _>>()
            .expect("fixture metadata is valid");
        let result = plan(ReplayRequest::new(
            ReplayMode::ObservedTime,
            ReplayLimits::new(5, 1, 1, 10, 1),
            replay_events,
        ))
        .expect("arrival order cannot change the plan");

        if let Some(expected) = &baseline {
            assert_eq!(
                &result, expected,
                "complete outcome differs for seed {seed}"
            );
        } else {
            baseline = Some(result.clone());
        }

        assert_eq!(result.ordered_event_ids(), expected_order, "seed {seed}");
        assert_eq!(result.mode(), ReplayMode::ObservedTime, "seed {seed}");
        assert_eq!(result.profile(), REPLAY_SEMANTIC_PROFILE, "seed {seed}");
        assert_eq!(result.ambiguities().len(), 1, "seed {seed}");
        assert_eq!(
            (
                result.ambiguities()[0].first_event_id(),
                result.ambiguities()[0].second_event_id(),
            ),
            (EventId::from_bytes(id(3)), EventId::from_bytes(id(4)),),
            "seed {seed}",
        );
        assert_eq!(result.causal_time_conflicts().len(), 1, "seed {seed}");
        assert_eq!(
            (
                result.causal_time_conflicts()[0].ancestor_event_id(),
                result.causal_time_conflicts()[0].descendant_event_id(),
                result.causal_time_conflicts()[0].mode(),
            ),
            (
                EventId::from_bytes(id(5)),
                EventId::from_bytes(id(1)),
                ReplayMode::ObservedTime,
            ),
            "seed {seed}",
        );
    }
}

#[test]
fn envelope_projection_rejects_invalid_replay_metadata_before_planning() {
    let mut missing_time = event(1, &[], 1, 0, 1, 0);
    missing_time.observed_at = None;
    assert_eq!(
        ReplayEvent::try_from(&missing_time),
        Err(ReplayEventError::MissingTimestamp(
            ReplayTimestampField::ObservedAt
        ))
    );

    let mut invalid_time = event(1, &[], 1, 0, 1, 0);
    invalid_time
        .recorded_at
        .as_mut()
        .expect("fixture has record time")
        .nanos = 1_000_000_000;
    assert_eq!(
        ReplayEvent::try_from(&invalid_time),
        Err(ReplayEventError::InvalidTimestamp(
            ReplayTimestampField::RecordedAt
        ))
    );

    let mut empty_hlc_node = event(1, &[], 1, 0, 1, 0);
    empty_hlc_node
        .hlc
        .as_mut()
        .expect("fixture has HLC")
        .node_id
        .clear();
    assert_eq!(
        ReplayEvent::try_from(&empty_hlc_node),
        Err(ReplayEventError::EmptyHybridLogicalClockNodeId)
    );

    let noncanonical_parents = event(3, &[2, 1], 3, 0, 3, 0);
    assert_eq!(
        ReplayEvent::try_from(&noncanonical_parents),
        Err(ReplayEventError::NonCanonicalCausalParents)
    );

    let mut invalid_uuid = event(1, &[], 1, 0, 1, 0);
    invalid_uuid.event_id[6] = 0x60;
    assert_eq!(
        ReplayEvent::try_from(&invalid_uuid),
        Err(ReplayEventError::InvalidIdentifier(
            ReplayIdentifierField::EventId
        ))
    );
}

fn event(
    event_number: u8,
    parent_numbers: &[u8],
    observed_seconds: i64,
    uncertainty_ms: u32,
    recorded_seconds: i64,
    hlc_logical: u32,
) -> EventEnvelope {
    EventEnvelope {
        event_id: id(event_number).to_vec(),
        tenant_id: id(240).to_vec(),
        site_id: id(241).to_vec(),
        observed_at: Some(Timestamp {
            seconds: observed_seconds,
            nanos: 0,
        }),
        recorded_at: Some(Timestamp {
            seconds: recorded_seconds,
            nanos: 0,
        }),
        clock_uncertainty_ms: uncertainty_ms,
        hlc: Some(HybridLogicalClock {
            physical_time_ms: observed_seconds * 1_000,
            logical_counter: hlc_logical,
            node_id: vec![event_number],
            source_clock_uncertainty_ms: uncertainty_ms,
        }),
        causal_parent_ids: parent_numbers
            .iter()
            .copied()
            .map(id)
            .map(|identifier| identifier.to_vec())
            .collect(),
        content_hash: vec![event_number; 32],
        ..EventEnvelope::default()
    }
}

fn id(number: u8) -> [u8; 16] {
    let mut bytes = [0; 16];
    bytes[6] = 0x70;
    bytes[8] = 0x80;
    bytes[15] = number;
    bytes
}

fn seeded_shuffle<T>(values: &mut [T], seed: u64) {
    let mut state = seed.wrapping_add(1);
    for upper in (1..values.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let target = usize::try_from(state % u64::try_from(upper + 1).expect("small fixture"))
            .expect("shuffle index fits usize");
        values.swap(upper, target);
    }
}

#[test]
fn late_records_and_closed_world_intervals_are_cut_independently() {
    let first = ReplayEvent::try_from(&event(1, &[], 90, 0, 10, 1))
        .unwrap()
        .with_world_interval(20, Some(40))
        .unwrap();
    let late = ReplayEvent::try_from(&event(2, &[], 90, 0, 30, 1))
        .unwrap()
        .with_world_interval(15, None)
        .unwrap();
    let run = |world, record| {
        plan(
            ReplayRequest::new(
                ReplayMode::WorldTime,
                ReplayLimits::new(2, 0, 0, 1, 1),
                vec![first.clone(), late.clone()],
            )
            .at_cut(world, record),
        )
        .unwrap()
        .ordered_event_ids()
        .to_vec()
    };
    assert_eq!(run(25, 20_000_000_000), [EventId::from_bytes(id(1))]);
    assert_eq!(
        run(25, 30_000_000_000),
        [EventId::from_bytes(id(2)), EventId::from_bytes(id(1))]
    );
    assert_eq!(run(40, 30_000_000_000), [EventId::from_bytes(id(2))]);
}

#[test]
fn claims_from_one_event_keep_independent_validity_and_knowledge_times() {
    let mut e = ReplayEvent::try_from(&event(1, &[], 1, 0, 1, 1)).unwrap();
    e.add_claim_interval(10, Some(20), 2_000_000_000).unwrap();
    e.add_claim_interval(25, None, 4_000_000_000).unwrap();
    let selected = |w, r| {
        !plan(
            ReplayRequest::new(
                ReplayMode::WorldTime,
                ReplayLimits::new(1, 0, 0, 0, 0),
                vec![e.clone()],
            )
            .at_cut(w, r),
        )
        .unwrap()
        .ordered_event_ids()
        .is_empty()
    };
    assert!(selected(15, 2_000_000_000));
    assert!(!selected(20, 8_000_000_000));
    assert!(!selected(26, 3_000_000_000));
    assert!(selected(26, 4_000_000_000));
}
