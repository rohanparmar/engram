use std::num::NonZeroU64;
use std::thread;

use engram_edge::degraded::{
    AuthorityHealth, CalibrationHealth, ClockHealth, ComponentHealth, ConfigurableInput,
    DegradedConfig, DegradedConfigError, DegradedMode, DegradedModes, DegradedReason,
    DurableCapturePosture, DurableMemoryHealth, HealthFact, HealthUpdate, HubSyncHealth,
    MemoryReadPosture, PolicyHealth, ProtectedActionPosture, ReasonFloor, RequiredEvidenceHealth,
    RequiredModelHealth, RequiredSensorHealth, StateMachineHealth, UpdateDisposition,
    VerificationPosture,
};

fn fact<T>(revision: u64, state: T) -> HealthFact<T> {
    HealthFact {
        revision: NonZeroU64::new(revision).expect("test revision is non-zero"),
        state,
    }
}

#[test]
fn explicit_local_health_and_hub_connectivity_select_normal_or_offline_ready() {
    let modes = DegradedModes::start(DegradedConfig::capture_only()).expect("valid config");
    assert_eq!(modes.snapshot().mode, DegradedMode::SafeStopMemory);

    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        1,
        DurableMemoryHealth::Healthy,
    )));
    let _ = modes.update(HealthUpdate::StateMachine(fact(
        1,
        StateMachineHealth::Healthy,
    )));
    assert_eq!(modes.snapshot().mode, DegradedMode::OfflineReady);

    let _ = modes.update(HealthUpdate::HubSync(fact(
        1,
        HubSyncHealth::AuthenticatedReachable,
    )));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::Normal);
    assert!(snapshot.ready);

    let _ = modes.update(HealthUpdate::HubSync(fact(2, HubSyncHealth::Disconnected)));
    assert_eq!(modes.snapshot().mode, DegradedMode::OfflineReady);
}

fn healthy_protected_runtime(modes: &DegradedModes) {
    let _ = modes.update(HealthUpdate::HubSync(fact(
        1,
        HubSyncHealth::AuthenticatedReachable,
    )));
    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        1,
        DurableMemoryHealth::Healthy,
    )));
    let _ = modes.update(HealthUpdate::Policy(fact(1, PolicyHealth::Current)));
    let _ = modes.update(HealthUpdate::Authority(fact(1, AuthorityHealth::Current)));
    let _ = modes.update(HealthUpdate::RequiredModels(fact(
        1,
        RequiredModelHealth::Current,
    )));
    let _ = modes.update(HealthUpdate::Calibration(fact(
        1,
        CalibrationHealth::Current,
    )));
    let _ = modes.update(HealthUpdate::RequiredEvidence(fact(
        1,
        RequiredEvidenceHealth::Current,
    )));
    let _ = modes.update(HealthUpdate::Clock(fact(1, ClockHealth::WithinBounds)));
    let _ = modes.update(HealthUpdate::RequiredSensors(fact(
        1,
        RequiredSensorHealth::Current,
    )));
    let _ = modes.update(HealthUpdate::StateMachine(fact(
        1,
        StateMachineHealth::Healthy,
    )));
}

#[test]
fn fault_matrix_reaches_all_five_modes_with_stable_reasons() {
    let config = DegradedConfig::protected_actions(
        [
            ConfigurableInput::RequiredModels,
            ConfigurableInput::Calibration,
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
        [
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
    );
    let modes = DegradedModes::start(config).expect("valid protected config");
    healthy_protected_runtime(&modes);
    assert_eq!(modes.snapshot().mode, DegradedMode::Normal);

    let _ = modes.update(HealthUpdate::HubSync(fact(2, HubSyncHealth::Disconnected)));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::OfflineReady);
    assert_eq!(snapshot.reasons[0].reason, DegradedReason::HubDisconnected);

    let _ = modes.update(HealthUpdate::HubSync(fact(
        3,
        HubSyncHealth::AuthenticatedReachable,
    )));
    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        2,
        DurableMemoryHealth::Constrained,
    )));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::VerifyOnly);
    assert_eq!(
        snapshot.reasons[0].reason,
        DegradedReason::StorageConstrained
    );

    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        3,
        DurableMemoryHealth::Healthy,
    )));
    let _ = modes.update(HealthUpdate::Policy(fact(2, PolicyHealth::Stale)));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::AbstainProtected);
    assert_eq!(snapshot.reasons[0].reason, DegradedReason::PolicyStale);

    let _ = modes.update(HealthUpdate::Policy(fact(3, PolicyHealth::Current)));
    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        4,
        DurableMemoryHealth::Critical,
    )));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::SafeStopMemory);
    assert_eq!(snapshot.reasons[0].reason, DegradedReason::StorageCritical);
    assert!(!snapshot.ready);
}

#[test]
fn recovery_is_source_owned_and_replayed_or_contradictory_facts_fail_closed() {
    let config = DegradedConfig::protected_actions(
        [
            ConfigurableInput::RequiredModels,
            ConfigurableInput::Calibration,
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
        [
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
    );
    let modes = DegradedModes::start(config).expect("valid protected config");
    healthy_protected_runtime(&modes);

    let _ = modes.update(HealthUpdate::Policy(fact(2, PolicyHealth::Stale)));
    let _ = modes.update(HealthUpdate::Authority(fact(2, AuthorityHealth::Stale)));
    let _ = modes.update(HealthUpdate::Policy(fact(3, PolicyHealth::Current)));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::AbstainProtected);
    assert_eq!(snapshot.reasons.len(), 1);
    assert_eq!(snapshot.reasons[0].reason, DegradedReason::AuthorityStale);

    let _ = modes.update(HealthUpdate::HubSync(fact(
        2,
        HubSyncHealth::AuthenticatedReachable,
    )));
    assert_eq!(
        modes.snapshot().reasons[0].reason,
        DegradedReason::AuthorityStale
    );

    let transition = modes.update(HealthUpdate::Authority(fact(3, AuthorityHealth::Current)));
    assert_eq!(transition.disposition, UpdateDisposition::Applied);
    assert_eq!(transition.current.mode, DegradedMode::Normal);
    let generation = transition.current.generation;

    let unchanged = modes.update(HealthUpdate::Authority(fact(3, AuthorityHealth::Current)));
    assert_eq!(unchanged.disposition, UpdateDisposition::Unchanged);
    assert_eq!(unchanged.current.generation, generation);

    let replayed = modes.update(HealthUpdate::Authority(fact(2, AuthorityHealth::Stale)));
    assert_eq!(replayed.disposition, UpdateDisposition::Replayed);
    assert_eq!(replayed.current.mode, DegradedMode::SafeStopMemory);
    assert!(replayed
        .current
        .reasons
        .iter()
        .any(|reason| reason.reason == DegradedReason::StateInvariantViolation));

    let recovered = modes.update(HealthUpdate::Authority(fact(4, AuthorityHealth::Current)));
    assert_eq!(recovered.current.mode, DegradedMode::Normal);

    let contradictory = modes.update(HealthUpdate::Authority(fact(4, AuthorityHealth::Stale)));
    assert_eq!(contradictory.disposition, UpdateDisposition::Contradictory);
    assert_eq!(contradictory.current.mode, DegradedMode::SafeStopMemory);

    let recovered = modes.update(HealthUpdate::Authority(fact(5, AuthorityHealth::Current)));
    assert_eq!(recovered.current.mode, DegradedMode::Normal);
}

#[test]
fn integrity_faulted_verification_input_is_not_counted_as_available() {
    let config = DegradedConfig::protected_actions(
        [ConfigurableInput::RequiredModels],
        [ConfigurableInput::RequiredEvidence],
    );
    let modes = DegradedModes::start(config).expect("valid protected config");
    healthy_protected_runtime(&modes);

    let _ = modes.update(HealthUpdate::RequiredEvidence(fact(
        1,
        RequiredEvidenceHealth::Unavailable,
    )));
    let _ = modes.update(HealthUpdate::RequiredModels(fact(
        2,
        RequiredModelHealth::Unavailable,
    )));
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::SafeStopMemory);
    let model_reason = snapshot
        .reasons
        .iter()
        .find(|active| active.reason == DegradedReason::RequiredModelUnavailable)
        .expect("model reason remains visible");
    assert_eq!(model_reason.minimum_mode, DegradedMode::AbstainProtected);
}

#[test]
fn cloned_handles_do_not_lose_concurrent_disjoint_updates() {
    let modes = DegradedModes::start(comprehensive_config()).expect("valid protected config");
    let updates = representative_updates(0, DurableMemoryHealth::Healthy);
    let workers = updates.map(|update| {
        let modes = modes.clone();
        thread::spawn(move || modes.update(update))
    });
    for worker in workers {
        worker.join().expect("health worker does not panic");
    }
    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::Normal);
    assert_eq!(snapshot.generation, 10);
}

#[test]
fn reasons_expose_closed_metadata_and_the_mode_specific_operational_envelope() {
    let config = DegradedConfig::protected_actions(
        [ConfigurableInput::RequiredEvidence],
        [ConfigurableInput::RequiredEvidence],
    );
    let modes = DegradedModes::start(config).expect("valid protected config");
    let _ = modes.update(HealthUpdate::HubSync(fact(
        1,
        HubSyncHealth::AuthenticatedReachable,
    )));
    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        1,
        DurableMemoryHealth::Constrained,
    )));
    let _ = modes.update(HealthUpdate::Policy(fact(1, PolicyHealth::Stale)));
    let _ = modes.update(HealthUpdate::Authority(fact(1, AuthorityHealth::Current)));
    let _ = modes.update(HealthUpdate::RequiredEvidence(fact(
        1,
        RequiredEvidenceHealth::Current,
    )));
    let _ = modes.update(HealthUpdate::Clock(fact(1, ClockHealth::WithinBounds)));
    let _ = modes.update(HealthUpdate::StateMachine(fact(
        1,
        StateMachineHealth::Healthy,
    )));

    let snapshot = modes.snapshot();
    assert_eq!(snapshot.mode, DegradedMode::AbstainProtected);
    assert_eq!(
        snapshot
            .reasons
            .iter()
            .map(|reason| reason.reason.code())
            .collect::<Vec<_>>(),
        vec!["POLICY_STALE", "STORAGE_CONSTRAINED"]
    );
    assert_eq!(
        snapshot.reasons[0].reason.recovery_condition(),
        "LOAD_CURRENT_SIGNED_POLICY"
    );
    assert_eq!(
        snapshot.reasons[0].reason.operator_guidance(),
        "Replace the stale policy with a current validated bundle."
    );
    assert_eq!(
        snapshot.envelope.durable_capture,
        DurableCapturePosture::MetadataOnly
    );
    assert_eq!(
        snapshot.envelope.memory_reads,
        MemoryReadPosture::NoAdditionalRestriction
    );
    assert_eq!(
        snapshot.envelope.verification,
        VerificationPosture::Unavailable
    );
    assert_eq!(
        snapshot.envelope.protected_actions,
        ProtectedActionPosture::AbstainOrDeny
    );
}

#[test]
fn configured_reason_floors_may_raise_but_never_weaken_safety() {
    let config = DegradedConfig::capture_only().with_reason_floors([ReasonFloor {
        reason: DegradedReason::HubDisconnected,
        minimum_mode: DegradedMode::AbstainProtected,
    }]);
    let modes = DegradedModes::start(config).expect("upward floor is valid");
    let _ = modes.update(HealthUpdate::DurableMemory(fact(
        1,
        DurableMemoryHealth::Healthy,
    )));
    let _ = modes.update(HealthUpdate::StateMachine(fact(
        1,
        StateMachineHealth::Healthy,
    )));
    assert_eq!(modes.snapshot().mode, DegradedMode::AbstainProtected);

    let weakened = DegradedConfig::capture_only().with_reason_floors([ReasonFloor {
        reason: DegradedReason::StorageCritical,
        minimum_mode: DegradedMode::VerifyOnly,
    }]);
    assert_eq!(
        DegradedModes::start(weakened).expect_err("weakened floor fails"),
        DegradedConfigError::ReasonFloorWeakened
    );

    let duplicate = DegradedConfig::capture_only().with_reason_floors([
        ReasonFloor {
            reason: DegradedReason::HubDisconnected,
            minimum_mode: DegradedMode::VerifyOnly,
        },
        ReasonFloor {
            reason: DegradedReason::HubDisconnected,
            minimum_mode: DegradedMode::AbstainProtected,
        },
    ]);
    assert_eq!(
        DegradedModes::start(duplicate).expect_err("duplicate floor fails"),
        DegradedConfigError::DuplicateReasonFloor
    );
    assert_eq!(
        DegradedConfigError::DuplicateReasonFloor.code(),
        "DUPLICATE_REASON_FLOOR"
    );
    assert_eq!(
        DegradedConfigError::ReasonFloorWeakened.to_string(),
        "REASON_FLOOR_WEAKENED"
    );
}

#[test]
fn representative_fault_vectors_are_order_independent_and_use_the_maximum_floor() {
    let config = comprehensive_config();
    for bits in 0_u16..512 {
        for durable in [
            DurableMemoryHealth::Healthy,
            DurableMemoryHealth::Constrained,
            DurableMemoryHealth::Critical,
        ] {
            let updates = representative_updates(bits, durable);
            let canonical = DegradedModes::start(config.clone()).expect("valid config");
            for update in updates {
                let _ = canonical.update(update);
            }
            let reversed = DegradedModes::start(config.clone()).expect("valid config");
            for update in updates.into_iter().rev() {
                let _ = reversed.update(update);
            }
            let canonical = canonical.snapshot();
            let reversed = reversed.snapshot();
            assert_eq!(canonical.mode, reversed.mode);
            assert_eq!(canonical.reasons, reversed.reasons);
            assert_eq!(canonical.envelope, reversed.envelope);
            assert_eq!(
                canonical.mode,
                canonical
                    .reasons
                    .iter()
                    .map(|reason| reason.minimum_mode)
                    .max()
                    .unwrap_or(DegradedMode::Normal)
            );
        }
    }
}

fn comprehensive_config() -> DegradedConfig {
    DegradedConfig::protected_actions(
        [
            ConfigurableInput::RequiredModels,
            ConfigurableInput::Calibration,
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
        [
            ConfigurableInput::RequiredEvidence,
            ConfigurableInput::RequiredSensors,
        ],
    )
}

fn representative_updates(bits: u16, durable: DurableMemoryHealth) -> [HealthUpdate; 10] {
    [
        HealthUpdate::HubSync(fact(
            1,
            if bits & 1 == 0 {
                HubSyncHealth::AuthenticatedReachable
            } else {
                HubSyncHealth::Disconnected
            },
        )),
        HealthUpdate::DurableMemory(fact(1, durable)),
        HealthUpdate::Policy(fact(
            1,
            if bits & 2 == 0 {
                PolicyHealth::Current
            } else {
                PolicyHealth::Stale
            },
        )),
        HealthUpdate::Authority(fact(
            1,
            if bits & 4 == 0 {
                AuthorityHealth::Current
            } else {
                AuthorityHealth::Expired
            },
        )),
        HealthUpdate::RequiredModels(fact(
            1,
            if bits & 8 == 0 {
                RequiredModelHealth::Current
            } else {
                RequiredModelHealth::Unavailable
            },
        )),
        HealthUpdate::Calibration(fact(
            1,
            if bits & 16 == 0 {
                CalibrationHealth::Current
            } else {
                CalibrationHealth::Stale
            },
        )),
        HealthUpdate::RequiredEvidence(fact(
            1,
            if bits & 32 == 0 {
                RequiredEvidenceHealth::Current
            } else {
                RequiredEvidenceHealth::Unavailable
            },
        )),
        HealthUpdate::Clock(fact(
            1,
            if bits & 64 == 0 {
                ClockHealth::WithinBounds
            } else {
                ClockHealth::Uncertain
            },
        )),
        HealthUpdate::RequiredSensors(fact(
            1,
            if bits & 128 == 0 {
                RequiredSensorHealth::Current
            } else {
                RequiredSensorHealth::Unavailable
            },
        )),
        HealthUpdate::StateMachine(fact(
            1,
            if bits & 256 == 0 {
                StateMachineHealth::Healthy
            } else {
                StateMachineHealth::InvariantViolation
            },
        )),
    ]
}

#[test]
fn reason_codes_recovery_conditions_and_guidance_are_closed_and_value_free() {
    let expected = [
        (
            DegradedReason::HubDisconnected,
            "HUB_DISCONNECTED",
            "RESTORE_AUTHENTICATED_HUB",
        ),
        (
            DegradedReason::PolicyMissing,
            "POLICY_MISSING",
            "LOAD_CURRENT_SIGNED_POLICY",
        ),
        (
            DegradedReason::PolicyStale,
            "POLICY_STALE",
            "LOAD_CURRENT_SIGNED_POLICY",
        ),
        (
            DegradedReason::AuthorityMissing,
            "AUTHORITY_MISSING",
            "REAUTHORIZE",
        ),
        (
            DegradedReason::AuthorityStale,
            "AUTHORITY_STALE",
            "REAUTHORIZE",
        ),
        (
            DegradedReason::RequiredModelUnavailable,
            "REQUIRED_MODEL_UNAVAILABLE",
            "RESTORE_REQUIRED_MODEL",
        ),
        (
            DegradedReason::CalibrationStale,
            "CALIBRATION_STALE",
            "RECALIBRATE",
        ),
        (
            DegradedReason::EvidenceUnavailable,
            "EVIDENCE_UNAVAILABLE",
            "RESTORE_REQUIRED_EVIDENCE",
        ),
        (
            DegradedReason::ClockUncertain,
            "CLOCK_UNCERTAIN",
            "RESTORE_TRUSTED_CLOCK",
        ),
        (
            DegradedReason::StorageConstrained,
            "STORAGE_CONSTRAINED",
            "RELIEVE_STORAGE_PRESSURE",
        ),
        (
            DegradedReason::StorageCritical,
            "STORAGE_CRITICAL",
            "REPAIR_STORAGE_PRESERVE_LEDGER",
        ),
        (
            DegradedReason::SensorUnavailable,
            "SENSOR_UNAVAILABLE",
            "RESTORE_REQUIRED_SENSOR",
        ),
        (
            DegradedReason::StateInvariantViolation,
            "STATE_INVARIANT_VIOLATION",
            "REPAIR_STATE_PRESERVE_HISTORY",
        ),
    ];
    for (reason, code, recovery) in expected {
        assert_eq!(reason.code(), code);
        assert_eq!(reason.recovery_condition(), recovery);
        let guidance = reason.operator_guidance();
        assert!(!guidance.is_empty());
        assert!(!guidance.contains('/'));
        assert!(!guidance.contains("http"));
        assert!(!guidance.contains('@'));
    }
    assert_eq!(
        DegradedReason::EvidenceUnavailable.operator_guidance(),
        "Restore the required Evidence path or abstain when verification is unavailable."
    );
}

#[test]
fn component_projection_distinguishes_not_required_unknown_and_observed_faults() {
    let capture = DegradedModes::start(DegradedConfig::capture_only()).expect("valid config");
    let snapshot = capture.snapshot();
    assert_eq!(snapshot.components.hub_sync, ComponentHealth::Unknown);
    assert_eq!(snapshot.components.durable_memory, ComponentHealth::Unknown);
    assert_eq!(snapshot.components.policy, ComponentHealth::NotRequired);
    assert_eq!(snapshot.components.authority, ComponentHealth::NotRequired);
    assert_eq!(snapshot.components.state_machine, ComponentHealth::Unknown);

    let protected = DegradedModes::start(DegradedConfig::protected_actions(
        [ConfigurableInput::RequiredModels],
        [ConfigurableInput::RequiredEvidence],
    ))
    .expect("valid protected config");
    let snapshot = protected.snapshot();
    assert_eq!(snapshot.components.policy, ComponentHealth::Unknown);
    assert_eq!(snapshot.components.authority, ComponentHealth::Unknown);
    assert_eq!(
        snapshot.components.required_models,
        ComponentHealth::Unknown
    );
    assert_eq!(
        snapshot.components.required_evidence,
        ComponentHealth::Unknown
    );
    assert_eq!(
        snapshot.components.calibration,
        ComponentHealth::NotRequired
    );

    let _ = protected.update(HealthUpdate::Policy(fact(1, PolicyHealth::Untrusted)));
    let _ = protected.update(HealthUpdate::Authority(fact(1, AuthorityHealth::Expired)));
    let _ = protected.update(HealthUpdate::DurableMemory(fact(
        1,
        DurableMemoryHealth::Corrupt,
    )));
    let snapshot = protected.snapshot();
    assert_eq!(snapshot.components.policy, ComponentHealth::Untrusted);
    assert_eq!(snapshot.components.authority, ComponentHealth::Expired);
    assert_eq!(snapshot.components.durable_memory, ComponentHealth::Corrupt);
}
