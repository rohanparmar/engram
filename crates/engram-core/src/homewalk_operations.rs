//! Additive typed campaign operations. A valid command is not admission,
//! authorization, a qualified source or a verified physical/simulated effect.

use crate::homewalk_demo::{
    decode_closed, ids, opaque_id, require, selections, uuid_v7, validate_failure, ContractError,
};
use crate::proto::{
    homewalk_operation::Body, homewalk_world_candidate, scalar_value, ArtifactVersion,
    HomewalkApplicabilityQuery, HomewalkApplicabilityRead, HomewalkArtifactReference,
    HomewalkBoundParameter, HomewalkCandidateBatch, HomewalkCompilation, HomewalkEpisodeRead,
    HomewalkObservationView, HomewalkOperation, HomewalkProcedureActivation,
    HomewalkProcedureCandidate, HomewalkProcedureRead, HomewalkProcedureValidation,
    HomewalkSimulationTarget, HomewalkSimulatorCommand, HomewalkSimulatorReceipt,
    HomewalkWorldItem, HomewalkWorldKey, HomewalkWorldQuery, HomewalkWorldRead, ScalarValue, Scope,
    TimeInterval,
};
use prost::Message;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

/// Exact version of the unreleased additive operation contract.
pub const OPERATION_VERSION: &str = "engram.homewalk-operations/v2";

/// Decode the bounded critical-field profile without reconstructing signed Events.
///
/// # Errors
/// Rejects unsupported versions and malformed, oversized or unsupported bodies.
pub fn decode_operation(wire: &[u8]) -> Result<HomewalkOperation, ContractError> {
    let operation: HomewalkOperation = decode_closed(wire)?;
    require(
        operation.contract_version == OPERATION_VERSION,
        ContractError::UnsupportedContract,
    )?;
    match operation.body.as_ref() {
        Some(Body::EpisodeQuery(query)) => {
            require(uuid_v7(&query.episode_id), ContractError::InvalidArgument)?;
        }
        Some(Body::EpisodeRead(episode)) => episode_read(episode)?,
        Some(Body::WorldQuery(query)) => world_query(query)?,
        Some(Body::WorldRead(read)) => world_read(read)?,
        Some(Body::ProcedureCandidate(candidate)) => procedure_candidate(candidate)?,
        Some(Body::ProcedureValidation(validation)) => procedure_validation(validation)?,
        Some(Body::ProcedureActivation(activation)) => procedure_activation(activation)?,
        Some(Body::ProcedureRead(procedure)) => procedure_read(procedure)?,
        Some(Body::ApplicabilityQuery(query)) => applicability_query(query)?,
        Some(Body::ApplicabilityRead(read)) => applicability_read(read)?,
        Some(Body::SimulatorCommand(command)) => simulator_command(command)?,
        Some(Body::SimulatorReceipt(receipt)) => simulator_receipt(receipt)?,
        Some(Body::CandidateBatch(batch)) => candidate_batch(batch)?,
        Some(Body::Failure(failure)) => validate_failure(failure)?,
        _ => return Err(ContractError::InvalidArgument),
    }
    Ok(operation)
}

/// Domain-separated identity over the exact operation wire, not an Event hash.
///
/// # Errors
/// Returns the same shape/version failures as [`decode_operation`].
pub fn operation_sha256(wire: &[u8]) -> Result<[u8; 32], ContractError> {
    decode_operation(wire)?;
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0HOMEWALK_OPERATION\0V1\0");
    hash.update(wire);
    Ok(hash.finalize().into())
}

/// Validate a successful reply against the exact request and caller's scope.
/// This is correlation, not authentication, current authorization or evidence
/// verification. Standalone failure bodies have no correlation identity and
/// are deliberately not accepted by this success-reply interface.
///
/// # Errors
/// Rejects malformed operations, mismatched families, scope, identities,
/// digests, result bounds, expiry or observation cursor regression.
pub fn decode_reply(
    wire: &[u8],
    request_wire: &[u8],
    expected_scope: &Scope,
) -> Result<HomewalkOperation, ContractError> {
    scope(expected_scope)?;
    let request = decode_operation(request_wire)?;
    let reply = decode_operation(wire)?;
    match (request.body.as_ref(), reply.body.as_ref()) {
        (Some(Body::WorldQuery(query)), Some(Body::WorldRead(read))) => {
            require(
                read.request_sha256 == operation_sha256(request_wire)?,
                ContractError::DigestConflict,
            )?;
            check(
                read.scope.as_ref() == Some(expected_scope)
                    && query
                        .targets
                        .iter()
                        .all(|key| key.scope.as_ref() == Some(expected_scope))
                    && wire.len() <= query.max_bytes as usize
                    && read.items.len() <= query.max_items as usize
                    && read
                        .items
                        .iter()
                        .filter_map(|item| item.key.as_ref())
                        .eq(query.targets.iter())
                    && if query.mode == 3 {
                        read.before_items
                            .iter()
                            .filter_map(|item| item.key.as_ref())
                            .eq(query.targets.iter())
                    } else {
                        read.before_items.is_empty()
                    },
            )?;
            world_reply_items(&read.items, query.recorded_as_of.as_ref(), query)?;
            world_reply_items(
                &read.before_items,
                query.before_recorded_as_of.as_ref(),
                query,
            )?;
            world_compilation_reply(read.compilation.as_ref(), required(query.query.as_ref())?)?;
        }
        (Some(Body::EpisodeQuery(query)), Some(Body::EpisodeRead(read))) => {
            check(
                query.episode_id == read.episode_id && read.scope.as_ref() == Some(expected_scope),
            )?;
        }
        (Some(Body::ProcedureCandidate(candidate)), Some(Body::ProcedureRead(read))) => {
            procedure_reply(
                read,
                &candidate.candidate_id,
                candidate.source.as_ref(),
                expected_scope,
                request_wire,
            )?;
        }
        (Some(Body::ProcedureValidation(validation)), Some(Body::ProcedureRead(read))) => {
            procedure_reply(
                read,
                &validation.candidate_id,
                validation.source.as_ref(),
                expected_scope,
                request_wire,
            )?;
        }
        (Some(Body::ProcedureActivation(activation)), Some(Body::ProcedureRead(read))) => {
            procedure_reply(
                read,
                &activation.candidate_id,
                activation.source.as_ref(),
                expected_scope,
                request_wire,
            )?;
            check(activation.simulation_scope.as_ref() == Some(expected_scope))?;
        }
        (Some(Body::ApplicabilityQuery(query)), Some(Body::ApplicabilityRead(read))) => {
            require(
                read.request_sha256 == operation_sha256(request_wire)?,
                ContractError::DigestConflict,
            )?;
            check(
                read.procedures.iter().all(|p| {
                    query.candidate_ids.contains(&p.candidate_id)
                        && p.scope.as_ref() == Some(expected_scope)
                }) && time_key(required(read.expires_at.as_ref())?)
                    > time_key(required(query.evaluated_at.as_ref())?),
            )?;
        }
        (Some(Body::SimulatorCommand(command)), Some(Body::SimulatorReceipt(receipt))) => {
            simulator_reply(command, receipt)?;
        }
        _ => return Err(ContractError::InvalidArgument),
    }
    Ok(reply)
}

fn simulator_reply(
    command: &HomewalkSimulatorCommand,
    receipt: &HomewalkSimulatorReceipt,
) -> Result<(), ContractError> {
    require(
        command.command_sha256 == receipt.command_sha256,
        ContractError::DigestConflict,
    )?;
    check(
        command.execution_id == receipt.execution_id
            && (command.operation != 3 || !receipt.cancellation_receipt_event_id.is_empty())
            && (command.operation != 4
                || receipt
                    .observation_cursor
                    .checked_sub(command.observation_cursor)
                    == Some(receipt.observations.len() as u64)),
    )
}

fn procedure_reply(
    read: &HomewalkProcedureRead,
    candidate_id: &[u8],
    source: Option<&HomewalkArtifactReference>,
    expected_scope: &Scope,
    request_wire: &[u8],
) -> Result<(), ContractError> {
    require(
        read.request_sha256 == operation_sha256(request_wire)?,
        ContractError::DigestConflict,
    )?;
    check(
        read.candidate_id == candidate_id
            && read.source.as_ref() == source
            && read.scope.as_ref() == Some(expected_scope),
    )
}

fn world_reply_items(
    items: &[HomewalkWorldItem],
    cut: Option<&prost_types::Timestamp>,
    query: &HomewalkWorldQuery,
) -> Result<(), ContractError> {
    for item in items {
        if let Some(belief) = &item.belief {
            let validity = required(belief.valid_time.as_ref())?;
            let at = time_key(required(query.world_at.as_ref())?);
            check(
                time_key(required(validity.start.as_ref())?) <= at
                    && validity.end.as_ref().is_none_or(|end| at < time_key(end)),
            )?;
        }
        if let Some(recorded) = &item.recorded_at {
            check(cut.is_none_or(|cut| time_key(recorded) <= time_key(cut)))?;
        }
        check(
            item.observations
                .iter()
                .all(|view| view.freshness_profile == query.freshness_profile),
        )?;
    }
    Ok(())
}

fn world_compilation_reply(
    value: Option<&HomewalkCompilation>,
    query: &crate::proto::QueryMemoryRequest,
) -> Result<(), ContractError> {
    match value {
        Some(compilation) => check(
            compilation
                .views
                .iter()
                .map(|view| view.format)
                .eq(query.output_formats.iter().copied()),
        ),
        None => check(query.output_formats == [1]),
    }
}

fn check(value: bool) -> Result<(), ContractError> {
    require(value, ContractError::InvalidArgument)
}

fn required<T>(value: Option<&T>) -> Result<&T, ContractError> {
    value.ok_or(ContractError::InvalidArgument)
}

fn optional_ids(values: &[Vec<u8>]) -> bool {
    values.is_empty() || ids(values)
}

fn text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(char::is_control)
}

pub(crate) fn timestamp(value: &prost_types::Timestamp) -> Result<(), ContractError> {
    check(
        (-62_135_596_800..=253_402_300_799).contains(&value.seconds)
            && (0..1_000_000_000).contains(&value.nanos),
    )
}

fn time_key(value: &prost_types::Timestamp) -> (i64, i32) {
    (value.seconds, value.nanos)
}

pub(crate) fn interval(value: &TimeInterval) -> Result<(), ContractError> {
    let start = required(value.start.as_ref())?;
    timestamp(start)?;
    if let Some(end) = &value.end {
        timestamp(end)?;
        check(time_key(start) < time_key(end))?;
    }
    Ok(())
}

pub(crate) fn scope(value: &Scope) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.tenant_id)
            && uuid_v7(&value.site_id)
            && opaque_id(&value.purpose)
            && (1..=6).contains(&value.privacy_class)
            && [
                &value.organization_id,
                &value.household_id,
                &value.user_id,
                &value.robot_id,
                &value.task_id,
            ]
            .iter()
            .all(|id| id.is_empty() || uuid_v7(id))
            && value.visibility_groups.len() <= 256
            && value.visibility_groups.iter().all(|value| opaque_id(value))
            && value
                .visibility_groups
                .windows(2)
                .all(|pair| pair[0] < pair[1]),
    )?;
    if let Some(valid) = &value.valid_time {
        interval(valid)?;
    }
    Ok(())
}

pub(crate) fn artifact(value: &HomewalkArtifactReference, kind: i32) -> Result<(), ContractError> {
    let identity = required(value.artifact.as_ref())?;
    check(
        value.kind == kind
            && (1..=14).contains(&kind)
            && opaque_id(&identity.name)
            && opaque_id(&identity.version)
            && identity.content_hash.len() == 32
            && value.hash_profile
                == match kind {
                    9 => 2,
                    10 => 3,
                    _ => 1,
                },
    )
}

fn artifacts(values: &[HomewalkArtifactReference], kinds: &[i32]) -> Result<(), ContractError> {
    check(values.len() == kinds.len())?;
    for (value, kind) in values.iter().zip(kinds) {
        artifact(value, *kind)?;
    }
    Ok(())
}

fn episode_read(value: &HomewalkEpisodeRead) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.episode_id)
            && uuid_v7(&value.task_id)
            && uuid_v7(&value.planner_session_id)
            && value.revision > 0
            && text(&value.goal, 2048)
            && optional_ids(&value.entity_ids)
            && optional_ids(&value.retrieved_item_ids)
            && optional_ids(&value.unfinished_commitment_ids)
            && value.memory_snapshot_sha256.len() <= 256
            && value
                .memory_snapshot_sha256
                .iter()
                .all(|hash| hash.len() == 32)
            && value
                .memory_snapshot_sha256
                .windows(2)
                .all(|pair| pair[0] < pair[1])
            && value.steps.len() <= 256,
    )?;
    scope(required(value.scope.as_ref())?)?;
    selections(&value.initial_observations)?;
    artifacts(&value.planner_artifacts, &[1, 2, 3, 4])?;
    let mut executions = BTreeSet::new();
    for step in &value.steps {
        check(
            executions.insert(&step.execution_id)
                && uuid_v7(&step.proposal_id)
                && uuid_v7(&step.decision_id)
                && uuid_v7(&step.execution_id)
                && (1..=5).contains(&step.termination)
                && (1..=3).contains(&step.effect_verdict)
                && (step.outcome_id.is_empty() || uuid_v7(&step.outcome_id))
                && (!matches!(step.termination, 2..=4) || !step.outcome_id.is_empty())
                && (step.termination != 1 || step.outcome_id.is_empty())
                && optional_ids(&step.recovery_candidate_ids)
                && if step.assessment_event_id.is_empty() {
                    step.assessment_revision == 0
                } else {
                    uuid_v7(&step.assessment_event_id) && step.assessment_revision > 0
                },
        )?;
        if !step.observations.is_empty() {
            selections(&step.observations)?;
        }
        check(step.effect_verdict != 2 || !step.observations.is_empty())?;
        if let Some(failure) = &step.failure {
            validate_failure(failure)?;
        }
    }
    Ok(())
}

fn predicate_profile(predicate: &str) -> Option<&'static str> {
    match predicate {
        "owned_by" => Some("OWNED_BY_V1"),
        "normal_location" => Some("NORMAL_LOCATION_V1"),
        "observed_at" => Some("OBSERVED_AT_V1"),
        "inside" => Some("INSIDE_V1"),
        "on" => Some("ON_V1"),
        "in_room" => Some("IN_ROOM_V1"),
        "traversable" => Some("TRAVERSABLE_V1"),
        _ => None,
    }
}

fn world_key(value: &HomewalkWorldKey) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.subject_entity_id)
            && predicate_profile(&value.predicate)
                .is_some_and(|name| name == value.projection_profile),
    )?;
    scope(required(value.scope.as_ref())?)
}

fn world_query(value: &HomewalkWorldQuery) -> Result<(), ContractError> {
    let query = required(value.query.as_ref())?;
    let context = required(query.context.as_ref())?;
    let privacy = required(query.privacy_context.as_ref())?;
    let allowed = required(privacy.allowed_scope.as_ref())?;
    scope(allowed)?;
    check(
        uuid_v7(&context.request_id)
            && uuid_v7(&context.principal_id)
            && context.tenant_id == allowed.tenant_id
            && context.site_id == allowed.site_id
            && context.purpose == allowed.purpose
            && context.robot_id == allowed.robot_id
            && (context.on_behalf_of_id.is_empty() || uuid_v7(&context.on_behalf_of_id))
            && (context.trace_id.is_empty() || context.trace_id.len() == 16)
            && (context.span_id.is_empty() || context.span_id.len() == 8)
            && uuid_v7(&query.task_id)
            && (allowed.task_id.is_empty() || allowed.task_id == query.task_id)
            && text(&query.task_description, 2048)
            && optional_ids(&query.entity_hints)
            && query.time_scope.is_none()
            && (1..=60_000).contains(&query.latency_budget_ms)
            && (1..=256).contains(&query.max_evidence_count)
            && (1..=65_536).contains(&query.max_token_budget)
            && !query.output_formats.is_empty()
            && query
                .output_formats
                .iter()
                .all(|value| (1..=3).contains(value))
            && query
                .output_formats
                .windows(2)
                .all(|pair| pair[0] < pair[1])
            && privacy
                .allowed_privacy_classes
                .contains(&allowed.privacy_class)
            && privacy
                .allowed_privacy_classes
                .iter()
                .all(|value| (1..=6).contains(value))
            && privacy
                .allowed_privacy_classes
                .windows(2)
                .all(|pair| pair[0] < pair[1])
            && privacy.allowed_visibility_groups == allowed.visibility_groups
            && uuid_v7(&privacy.policy_context_id)
            && (1..=32).contains(&value.targets.len())
            && (1..=256).contains(&value.max_items)
            && value.max_items as usize >= value.targets.len()
            && (1..=1_048_576).contains(&value.max_bytes)
            && value
                .targets
                .windows(2)
                .all(|pair| pair[0].encode_to_vec() < pair[1].encode_to_vec()),
    )?;
    if let Some(risk) = &query.risk_profile {
        canonical_artifact(risk)?;
    }
    if let Some(spatial) = &query.spatial_scope {
        spatial_scope(spatial)?;
    }
    timestamp(required(value.world_at.as_ref())?)?;
    artifact(required(value.freshness_profile.as_ref())?, 7)?;
    for target in &value.targets {
        world_key(target)?;
        check(target.scope.as_ref() == Some(allowed))?;
    }
    match value.mode {
        1 => check(
            value.recorded_as_of.is_none()
                && value.before_recorded_as_of.is_none()
                && !query.include_historical_state,
        )?,
        2 | 3 => {
            let after = required(value.recorded_as_of.as_ref())?;
            timestamp(after)?;
            check(query.include_historical_state)?;
            if value.mode == 3 {
                let before = required(value.before_recorded_as_of.as_ref())?;
                timestamp(before)?;
                check(time_key(before) < time_key(after))?;
            } else {
                check(value.before_recorded_as_of.is_none())?;
            }
        }
        _ => return Err(ContractError::InvalidArgument),
    }
    Ok(())
}

pub(crate) fn canonical_artifact(value: &ArtifactVersion) -> Result<(), ContractError> {
    check(opaque_id(&value.name) && opaque_id(&value.version) && value.content_hash.len() == 32)
}

fn spatial_scope(value: &crate::proto::SpatialScope) -> Result<(), ContractError> {
    check(optional_ids(&value.place_entity_ids))?;
    if let Some(region) = &value.region {
        check(
            opaque_id(&region.coordinate_frame)
                && [
                    region.min_x_m,
                    region.min_y_m,
                    region.min_z_m,
                    region.max_x_m,
                    region.max_y_m,
                    region.max_z_m,
                ]
                .iter()
                .all(|coordinate| coordinate.is_finite())
                && region.min_x_m <= region.max_x_m
                && region.min_y_m <= region.max_y_m
                && region.min_z_m <= region.max_z_m,
        )?;
    }
    Ok(())
}

fn world_scalar(value: &ScalarValue, predicate: &str) -> bool {
    match (&value.value, predicate) {
        (Some(scalar_value::Value::BooleanValue(_)), "traversable") => true,
        (Some(scalar_value::Value::EntityId(id)), name) => name != "traversable" && uuid_v7(id),
        _ => false,
    }
}

fn duration_ns(value: &prost_types::Duration) -> Result<i128, ContractError> {
    check(
        (0..=315_576_000_000).contains(&value.seconds) && (0..1_000_000_000).contains(&value.nanos),
    )?;
    Ok(i128::from(value.seconds) * 1_000_000_000 + i128::from(value.nanos))
}

fn observation(value: &HomewalkObservationView, spatial: bool) -> Result<(), ContractError> {
    selections(std::slice::from_ref(required(value.source.as_ref())?))?;
    let observed = required(value.observed_at.as_ref())?;
    let evaluated = required(value.evaluated_at.as_ref())?;
    timestamp(observed)?;
    timestamp(evaluated)?;
    let age = (i128::from(evaluated.seconds) - i128::from(observed.seconds)) * 1_000_000_000
        + i128::from(evaluated.nanos)
        - i128::from(observed.nanos);
    check(
        duration_ns(required(value.age.as_ref())?)? == age
            && (1..=6).contains(&value.freshness_decision)
            && value.independent_root_sha256.len() == 32,
    )?;
    duration_ns(required(value.clock_uncertainty.as_ref())?)?;
    artifact(required(value.freshness_profile.as_ref())?, 7)?;
    if let Some(clock) = &value.clock_qualification {
        artifact(clock, 11)?;
    }
    if let Some(frame) = &value.frame_qualification {
        artifact(frame, 12)?;
    }
    check(
        value.freshness_decision != 1
            || (value.clock_qualification.is_some()
                && (!spatial || value.frame_qualification.is_some())),
    )
}

fn world_items(
    values: &[HomewalkWorldItem],
    expected_scope: &Scope,
    read_at: &prost_types::Timestamp,
) -> Result<(), ContractError> {
    check((1..=32).contains(&values.len()))?;
    let mut previous = None;
    for item in values {
        let key = required(item.key.as_ref())?;
        world_key(key)?;
        let key_wire = key.encode_to_vec();
        check(
            key.scope.as_ref() == Some(expected_scope)
                && previous.as_ref().is_none_or(|prior| prior < &key_wire),
        )?;
        previous = Some(key_wire);
        let Some(belief) = &item.belief else {
            check(
                item.history_id.is_empty()
                    && item.projection_revision == 0
                    && item.recorded_at.is_none()
                    && item.observations.is_empty()
                    && item.identity_alternative_ids.is_empty(),
            )?;
            continue;
        };
        check(
            uuid_v7(&item.history_id)
                && item.projection_revision > 0
                && optional_ids(&item.identity_alternative_ids)
                && uuid_v7(&belief.belief_id)
                && belief.subject_entity_id == key.subject_entity_id
                && belief.predicate == key.predicate
                && belief.site_id == expected_scope.site_id
                && belief.scope.as_ref() == Some(expected_scope)
                && belief.privacy_class == expected_scope.privacy_class
                && (1..=7).contains(&belief.status)
                && belief.probability.is_finite()
                && (0.0..=1.0).contains(&belief.probability)
                && belief.actionability_summary.is_none()
                && belief.alternative_values.len() <= 256
                && belief
                    .alternative_values
                    .iter()
                    .all(|v| world_scalar(v, &key.predicate))
                && belief
                    .alternative_values
                    .windows(2)
                    .all(|pair| pair[0].encode_to_vec() < pair[1].encode_to_vec())
                && optional_ids(&belief.supporting_claim_ids)
                && optional_ids(&belief.contradicting_claim_ids)
                && belief.independent_evidence_count <= 256
                && belief.dominant_evidence_roots.len() <= 256
                && belief
                    .dominant_evidence_roots
                    .iter()
                    .all(|v| !v.is_empty() && v.len() <= 64)
                && belief
                    .dominant_evidence_roots
                    .windows(2)
                    .all(|pair| pair[0] < pair[1])
                && (1..=256).contains(&item.observations.len()),
        )?;
        if let Some(selected) = &belief.selected_value {
            check(
                world_scalar(selected, &key.predicate)
                    && !matches!(belief.status, 1 | 4 | 7)
                    && !belief.supporting_claim_ids.is_empty(),
            )?;
        }
        if belief.status == 4 {
            check(belief.alternative_values.len() >= 2)?;
        }
        if belief.status == 7 {
            check(belief.alternative_values.is_empty())?;
        }
        interval(required(belief.valid_time.as_ref())?)?;
        if key.predicate == "traversable" {
            check(required(belief.valid_time.as_ref())?.end.is_some())?;
        }
        timestamp(required(belief.computed_at.as_ref())?)?;
        timestamp(required(item.recorded_at.as_ref())?)?;
        check(
            time_key(required(item.recorded_at.as_ref())?) <= time_key(read_at)
                && time_key(required(belief.computed_at.as_ref())?) <= time_key(read_at),
        )?;
        canonical_artifact(required(belief.projection_version.as_ref())?)?;
        canonical_artifact(required(belief.adjudicator_version.as_ref())?)?;
        let mut source_keys = Vec::new();
        for view in &item.observations {
            observation(
                view,
                !matches!(key.predicate.as_str(), "owned_by" | "normal_location"),
            )?;
            check(view.evaluated_at.as_ref() == Some(read_at))?;
            let selection = required(view.source.as_ref())?;
            source_keys.push((&selection.event_id, selection.evidence_ref_ordinal));
        }
        check(source_keys.windows(2).all(|pair| pair[0] < pair[1]))?;
    }
    Ok(())
}

fn world_read(value: &HomewalkWorldRead) -> Result<(), ContractError> {
    check(value.request_sha256.len() == 32 && value.snapshot_sha256.len() == 32)?;
    let expected_scope = required(value.scope.as_ref())?;
    scope(expected_scope)?;
    let read_at = required(value.read_at.as_ref())?;
    timestamp(read_at)?;
    artifact(required(value.projection.as_ref())?, 13)?;
    world_items(&value.items, expected_scope, read_at)?;
    if !value.before_items.is_empty() {
        world_items(&value.before_items, expected_scope, read_at)?;
    }
    if let Some(compilation) = &value.compilation {
        compiled(compilation, read_at)?;
    }
    let mut unsigned = value.clone();
    unsigned.snapshot_sha256.clear();
    let mut hash = Sha256::new();
    hash.update(b"ENGRAM\0HOMEWALK_WORLD_READ\0V1\0");
    hash.update(unsigned.encode_to_vec());
    require(
        hash.finalize().as_slice() == value.snapshot_sha256,
        ContractError::DigestConflict,
    )
}

fn compiled(
    value: &HomewalkCompilation,
    read_at: &prost_types::Timestamp,
) -> Result<(), ContractError> {
    canonical_artifact(required(value.compiler.as_ref())?)?;
    let expiry = required(value.expires_at.as_ref())?;
    timestamp(expiry)?;
    check(
        time_key(expiry) > time_key(read_at)
            && (1..=3).contains(&value.views.len())
            && value
                .views
                .windows(2)
                .all(|pair| pair[0].format < pair[1].format),
    )?;
    for view in &value.views {
        let mime = match view.format {
            1 | 3 => "application/json",
            2 => "text/plain; charset=utf-8",
            _ => return Err(ContractError::InvalidArgument),
        };
        check(
            view.mime_type == mime
                && !view.content.is_empty()
                && view.content.len() <= 1_048_576
                && std::str::from_utf8(&view.content).is_ok()
                && view.content_hash.len() == 32,
        )?;
        require(
            Sha256::digest(&view.content).as_slice() == view.content_hash,
            ContractError::DigestConflict,
        )?;
    }
    Ok(())
}

fn simulation_target(value: &HomewalkSimulationTarget) -> Result<(), ContractError> {
    check(
        value.adapter_version == "engram.homewalk-simulator/v1"
            && value.provenance == "SIMULATED"
            && uuid_v7(&value.robot_id),
    )?;
    for (reference, kind) in [
        (&value.procedure, 9),
        (&value.binding, 10),
        (&value.robot_manifest, 6),
        (&value.scene, 5),
        (&value.runtime, 2),
        (&value.recovery_profile, 8),
    ] {
        artifact(required(reference.as_ref())?, kind)?;
    }
    Ok(())
}

fn procedure_candidate(value: &HomewalkProcedureCandidate) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.candidate_id)
            && uuid_v7(&value.source_episode_id)
            && optional_ids(&value.source_outcome_ids),
    )?;
    artifact(required(value.source.as_ref())?, 9)?;
    selections(&value.source_evidence)
}

fn procedure_validation(value: &HomewalkProcedureValidation) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.candidate_id)
            && uuid_v7(&value.execution_id)
            && uuid_v7(&value.outcome_id)
            && (1..=3).contains(&value.effect_verdict)
            && value.failures.len() <= 16
            && (value.effect_verdict != 2 || value.failures.is_empty()),
    )?;
    let target = required(value.target.as_ref())?;
    simulation_target(target)?;
    artifact(required(value.source.as_ref())?, 9)?;
    check(value.source == target.procedure)?;
    selections(&value.independent_observations)?;
    timestamp(required(value.evaluated_at.as_ref())?)?;
    for failure in &value.failures {
        validate_failure(failure)?;
    }
    Ok(())
}

fn procedure_activation(value: &HomewalkProcedureActivation) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.candidate_id)
            && uuid_v7(&value.validation_event_id)
            && uuid_v7(&value.approval_event_id)
            && value.validation_event_id != value.approval_event_id,
    )?;
    artifact(required(value.source.as_ref())?, 9)?;
    artifact(required(value.recovery_profile.as_ref())?, 8)?;
    scope(required(value.simulation_scope.as_ref())?)
}

fn procedure_read(value: &HomewalkProcedureRead) -> Result<(), ContractError> {
    check(value.request_sha256.is_empty() || value.request_sha256.len() == 32)?;
    check(
        uuid_v7(&value.candidate_id)
            && value.revision > 0
            && (1..=6).contains(&value.lifecycle)
            && optional_ids(&value.validation_event_ids)
            && optional_ids(&value.activation_event_ids)
            && optional_ids(&value.invalidation_event_ids)
            && (!matches!(value.lifecycle, 3 | 4) || !value.validation_event_ids.is_empty())
            && (value.lifecycle != 4 || !value.activation_event_ids.is_empty())
            && (value.lifecycle != 6 || !value.invalidation_event_ids.is_empty()),
    )?;
    artifact(required(value.source.as_ref())?, 9)?;
    scope(required(value.scope.as_ref())?)
}

fn applicability_query(value: &HomewalkApplicabilityQuery) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.task_id)
            && value.memory_snapshot_sha256.len() == 32
            && ids(&value.candidate_ids),
    )?;
    artifact(required(value.robot_manifest.as_ref())?, 6)?;
    artifact(required(value.recovery_profile.as_ref())?, 8)?;
    timestamp(required(value.evaluated_at.as_ref())?)
}

fn applicability_read(value: &HomewalkApplicabilityRead) -> Result<(), ContractError> {
    check(
        value.request_sha256.len() == 32
            && (1..=6).contains(&value.decision)
            && value.procedures.len() <= 256
            && value.unmet_conditions.len() <= 16
            && value
                .procedures
                .windows(2)
                .all(|pair| pair[0].candidate_id < pair[1].candidate_id),
    )?;
    timestamp(required(value.expires_at.as_ref())?)?;
    for procedure in &value.procedures {
        check(procedure.request_sha256.is_empty())?;
        procedure_read(procedure)?;
    }
    for failure in &value.unmet_conditions {
        validate_failure(failure)?;
    }
    check(if value.decision == 1 {
        !value.procedures.is_empty()
            && value.unmet_conditions.is_empty()
            && value.procedures.iter().all(|p| p.lifecycle == 4)
    } else {
        !value.unmet_conditions.is_empty()
    })
}

fn bound_parameter(value: &HomewalkBoundParameter) -> Result<(), ContractError> {
    check(
        (1..=64).contains(&value.name.len())
            && value.name.as_bytes()[0].is_ascii_lowercase()
            && value
                .name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
    )?;
    check(match required(value.value.as_ref())?.value.as_ref() {
        Some(scalar_value::Value::EntityId(id)) => uuid_v7(id),
        Some(scalar_value::Value::BooleanValue(_)) => true,
        Some(scalar_value::Value::IntegerValue(value)) => {
            (-1_000_000_000..=1_000_000_000).contains(value)
        }
        _ => false,
    })
}

fn simulator_command(value: &HomewalkSimulatorCommand) -> Result<(), ContractError> {
    check(
        uuid_v7(&value.execution_id)
            && value.command_sha256.len() == 32
            && opaque_id(&value.idempotency_key)
            && (1..=4).contains(&value.operation),
    )?;
    if value.operation == 1 {
        check(
            uuid_v7(&value.proposal_id)
                && uuid_v7(&value.decision_id)
                && value.cancellation_id.is_empty()
                && value.observation_cursor == 0
                && value.parameters.len() <= 32
                && value
                    .parameters
                    .windows(2)
                    .all(|pair| pair[0].name < pair[1].name),
        )?;
        simulation_target(required(value.target.as_ref())?)?;
        timestamp(required(value.deadline.as_ref())?)?;
        for parameter in &value.parameters {
            bound_parameter(parameter)?;
        }
        let mut unsigned = value.clone();
        unsigned.command_sha256.clear();
        let mut hash = Sha256::new();
        hash.update(b"ENGRAM\0HOMEWALK_SIMULATOR_COMMAND\0V1\0");
        hash.update(unsigned.encode_to_vec());
        require(
            hash.finalize().as_slice() == value.command_sha256,
            ContractError::DigestConflict,
        )?;
    } else {
        check(
            value.proposal_id.is_empty()
                && value.decision_id.is_empty()
                && value.target.is_none()
                && value.parameters.is_empty()
                && value.deadline.is_none()
                && (value.operation == 4 || value.observation_cursor == 0)
                && if value.operation == 3 {
                    uuid_v7(&value.cancellation_id)
                } else {
                    value.cancellation_id.is_empty()
                },
        )?;
    }
    Ok(())
}

fn simulator_receipt(value: &HomewalkSimulatorReceipt) -> Result<(), ContractError> {
    check(!matches!(value.termination, 2..=4) || !value.outcome_id.is_empty())?;
    check(
        uuid_v7(&value.execution_id)
            && value.command_sha256.len() == 32
            && value.receipt_revision > 0
            && value.provenance == "SIMULATED"
            && (1..=4).contains(&value.phase)
            && (1..=5).contains(&value.termination)
            && (1..=3).contains(&value.effect_verdict)
            && (value.outcome_id.is_empty() || uuid_v7(&value.outcome_id))
            && (value.cancellation_receipt_event_id.is_empty()
                || uuid_v7(&value.cancellation_receipt_event_id))
            && value.observation_cursor >= value.observations.len() as u64
            && (value.effect_verdict != 2 || (!value.observations.is_empty() && value.phase != 1))
            && if value.phase == 4 {
                value.termination != 1
            } else {
                matches!(value.termination, 1 | 5) && value.outcome_id.is_empty()
            },
    )?;
    if !value.observations.is_empty() {
        selections(&value.observations)?;
    }
    if let Some(failure) = &value.failure {
        validate_failure(failure)?;
    }
    Ok(())
}

/// Decode the standalone typed MODEL payload without reconstructing its Event.
/// Shape validity does not admit a source or create an accepted Claim.
///
/// # Errors
/// Rejects non-profile wire, unknown fields, invalid semantics and limits.
pub fn decode_candidate_batch(wire: &[u8]) -> Result<HomewalkCandidateBatch, ContractError> {
    let value = decode_closed(wire)?;
    candidate_batch(&value)?;
    Ok(value)
}

fn candidate_batch(value: &HomewalkCandidateBatch) -> Result<(), ContractError> {
    check(
        opaque_id(&value.source_session_id)
            && value.source_package_sha256.len() == 32
            && value.imported_revision > 0
            && value.model_input_sha256.len() == 32
            && (1..=256).contains(&value.candidates.len())
            && value
                .candidates
                .windows(2)
                .all(|pair| pair[0].external_candidate_id < pair[1].external_candidate_id),
    )?;
    artifacts(&value.model_artifacts, &[1, 2, 3, 4, 14])?;
    for candidate in &value.candidates {
        check(
            opaque_id(&candidate.external_candidate_id)
                && opaque_id(&candidate.subject_external_id)
                && predicate_profile(&candidate.predicate).is_some()
                && candidate
                    .uncertainty_ppm
                    .is_some_and(|value| value <= 1_000_000),
        )?;
        let validity = required(candidate.world_valid_time.as_ref())?;
        interval(validity)?;
        check(match candidate.proposed_value.as_ref() {
            Some(homewalk_world_candidate::ProposedValue::ExternalEntityValue(id)) => {
                candidate.predicate != "traversable" && opaque_id(id)
            }
            Some(homewalk_world_candidate::ProposedValue::CanonicalValue(value)) => {
                world_scalar(value, &candidate.predicate)
            }
            None => false,
        })?;
        let spatial = !matches!(candidate.predicate.as_str(), "owned_by" | "normal_location");
        check(
            (!spatial && candidate.source_frame.is_empty()) || opaque_id(&candidate.source_frame),
        )?;
        if candidate.predicate == "traversable" {
            check(validity.end.is_some())?;
        }
        selections(&candidate.source_evidence)?;
        artifact(required(candidate.quality_profile.as_ref())?, 7)?;
        if let Some(clock) = &candidate.clock_qualification {
            artifact(clock, 11)?;
        }
        if let Some(frame) = &candidate.frame_qualification {
            artifact(frame, 12)?;
        }
    }
    Ok(())
}
