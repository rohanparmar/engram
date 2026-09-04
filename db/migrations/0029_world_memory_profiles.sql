SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- E-06 additive internal Draft profiles. Preserve all exact-v1 representation,
-- immutable history, scoped lineage, validator and outbox invariants from 0015.
-- This does not activate a source policy or authorize an action.

ALTER TABLE engram.beliefs_current
    DROP CONSTRAINT beliefs_current_v1_exact_contract_check,
    ADD CONSTRAINT beliefs_current_v1_exact_contract_check CHECK (
        (
            belief_contract_version = 0
            AND stable_belief_key_bytes IS NULL
            AND stable_belief_key_sha256 IS NULL
            AND canonical_v1_bytes IS NULL
            AND canonical_v1_sha256 IS NULL
            AND projection_input_sha256 IS NULL
            AND projection_output_sha256 IS NULL
            AND projection_revision IS NULL
            AND latest_belief_history_id IS NULL
            AND projection_artifact_name IS NULL
            AND projection_artifact_sha256 IS NULL
            AND adjudicator_artifact_name IS NULL
            AND adjudicator_artifact_sha256 IS NULL
            AND cardinality(visibility_groups) = 0
            AND projection_profile IS NULL
            AND cardinality(alternative_value_protobufs) = 0
            AND cardinality(alternative_value_sha256s) = 0
        ) OR (
            belief_contract_version = 1
            AND stable_belief_key_bytes IS NOT NULL
            AND octet_length(stable_belief_key_bytes) BETWEEN 1 AND 1024
            AND stable_belief_key_sha256 IS NOT NULL
            AND octet_length(stable_belief_key_sha256) = 32
            AND stable_belief_key_sha256 = public.digest(stable_belief_key_bytes, 'sha256')
            AND canonical_v1_bytes IS NOT NULL
            AND octet_length(canonical_v1_bytes) BETWEEN 1 AND 4194304
            AND canonical_v1_sha256 IS NOT NULL
            AND octet_length(canonical_v1_sha256) = 32
            AND canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256')
            AND projection_input_sha256 IS NOT NULL
            AND octet_length(projection_input_sha256) = 32
            AND projection_output_sha256 IS NOT NULL
            AND projection_output_sha256 = canonical_v1_sha256
            AND projection_revision IS NOT NULL
            AND projection_revision BETWEEN 1 AND 9223372036854775807
            AND latest_belief_history_id IS NOT NULL
            AND uuid_extract_version(latest_belief_history_id) IS NOT DISTINCT FROM 7
            AND projection_artifact_name IS NOT NULL
            AND octet_length(projection_artifact_name) BETWEEN 1 AND 256
            AND projection_artifact_name = btrim(projection_artifact_name)
            AND projection_artifact_name COLLATE "C" ~ '^[!-~]+$'
            AND octet_length(projection_version) BETWEEN 1 AND 256
            AND projection_version = btrim(projection_version)
            AND projection_version COLLATE "C" ~ '^[!-~]+$'
            AND projection_artifact_sha256 IS NOT NULL
            AND octet_length(projection_artifact_sha256) = 32
            AND adjudicator_artifact_name IS NOT NULL
            AND octet_length(adjudicator_artifact_name) BETWEEN 1 AND 256
            AND adjudicator_artifact_name = btrim(adjudicator_artifact_name)
            AND adjudicator_artifact_name COLLATE "C" ~ '^[!-~]+$'
            AND octet_length(adjudicator_version) BETWEEN 1 AND 256
            AND adjudicator_version = btrim(adjudicator_version)
            AND adjudicator_version COLLATE "C" ~ '^[!-~]+$'
            AND adjudicator_artifact_sha256 IS NOT NULL
            AND octet_length(adjudicator_artifact_sha256) = 32
AND (
                (predicate = 'owned_by' AND projection_profile = 'OWNED_BY_V1')
                OR (predicate = 'normal_location' AND projection_profile = 'NORMAL_LOCATION_V1')
                OR (predicate = 'observed_at' AND projection_profile = 'OBSERVED_AT_V1')
                OR (predicate = 'inside' AND projection_profile = 'INSIDE_V1')
                OR (predicate = 'on' AND projection_profile = 'ON_V1')
                OR (predicate = 'in_room' AND projection_profile = 'IN_ROOM_V1')
                OR (predicate = 'traversable' AND projection_profile = 'TRAVERSABLE_V1')
            ) IS TRUE
            AND cardinality(purpose_scope) = 1
            AND engram.bounded_unique_ascii_tokens(
                visibility_groups,
                64,
                256
            )
        )
    );

ALTER TABLE engram.belief_history
    DROP CONSTRAINT belief_history_v1_exact_contract_check,
    ADD CONSTRAINT belief_history_v1_exact_contract_check CHECK (
        (
            belief_contract_version = 0
            AND subject_entity_id IS NULL
            AND predicate IS NULL
            AND organization_scope_id IS NULL
            AND household_scope_id IS NULL
            AND user_scope_id IS NULL
            AND robot_scope_id IS NULL
            AND task_scope_id IS NULL
            AND cardinality(visibility_groups) = 0
            AND privacy_class IS NULL
            AND projection_profile IS NULL
            AND stable_belief_key_bytes IS NULL
            AND stable_belief_key_sha256 IS NULL
            AND canonical_v1_bytes IS NULL
            AND canonical_v1_sha256 IS NULL
            AND projection_input_v1_bytes IS NULL
            AND projection_input_sha256 IS NULL
            AND replay_input_claim_count IS NULL
            AND replay_input_edge_count IS NULL
            AND replay_input_validator_count IS NULL
            AND projection_output_sha256 IS NULL
            AND projection_revision IS NULL
            AND projection_artifact_name IS NULL
            AND projection_artifact_sha256 IS NULL
            AND adjudicator_version IS NULL
            AND adjudicator_artifact_name IS NULL
            AND adjudicator_artifact_sha256 IS NULL
            AND cardinality(alternative_value_protobufs) = 0
            AND cardinality(alternative_value_sha256s) = 0
        ) OR (
            belief_contract_version = 1
            AND subject_entity_id IS NOT NULL
            AND uuid_extract_version(subject_entity_id) IS NOT DISTINCT FROM 7
AND (
                (predicate = 'owned_by' AND projection_profile = 'OWNED_BY_V1')
                OR (predicate = 'normal_location' AND projection_profile = 'NORMAL_LOCATION_V1')
                OR (predicate = 'observed_at' AND projection_profile = 'OBSERVED_AT_V1')
                OR (predicate = 'inside' AND projection_profile = 'INSIDE_V1')
                OR (predicate = 'on' AND projection_profile = 'ON_V1')
                OR (predicate = 'in_room' AND projection_profile = 'IN_ROOM_V1')
                OR (predicate = 'traversable' AND projection_profile = 'TRAVERSABLE_V1')
            ) IS TRUE
            AND (
                organization_scope_id IS NULL
                OR uuid_extract_version(organization_scope_id) IS NOT DISTINCT FROM 7
            )
            AND (
                household_scope_id IS NULL
                OR uuid_extract_version(household_scope_id) IS NOT DISTINCT FROM 7
            )
            AND (
                user_scope_id IS NULL
                OR uuid_extract_version(user_scope_id) IS NOT DISTINCT FROM 7
            )
            AND (
                robot_scope_id IS NULL
                OR uuid_extract_version(robot_scope_id) IS NOT DISTINCT FROM 7
            )
            AND (
                task_scope_id IS NULL
                OR uuid_extract_version(task_scope_id) IS NOT DISTINCT FROM 7
            )
            AND cardinality(purpose_scope) = 1
            AND engram.bounded_unique_ascii_tokens(
                visibility_groups,
                64,
                256
            )
            AND privacy_class IS NOT NULL
            AND stable_belief_key_bytes IS NOT NULL
            AND octet_length(stable_belief_key_bytes) BETWEEN 1 AND 1024
            AND stable_belief_key_sha256 IS NOT NULL
            AND octet_length(stable_belief_key_sha256) = 32
            AND stable_belief_key_sha256 = public.digest(stable_belief_key_bytes, 'sha256')
            AND canonical_v1_bytes IS NOT NULL
            AND octet_length(canonical_v1_bytes) BETWEEN 1 AND 4194304
            AND canonical_v1_sha256 IS NOT NULL
            AND octet_length(canonical_v1_sha256) = 32
            AND canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256')
            AND projection_input_v1_bytes IS NOT NULL
            AND octet_length(projection_input_v1_bytes) BETWEEN 1 AND 4194304
            AND projection_input_sha256 IS NOT NULL
            AND octet_length(projection_input_sha256) = 32
            AND projection_input_sha256 = public.digest(
                projection_input_v1_bytes,
                'sha256'
            )
            AND replay_input_claim_count IS NOT NULL
            AND replay_input_claim_count BETWEEN 1 AND 256
            AND replay_input_edge_count IS NOT NULL
            AND replay_input_edge_count BETWEEN 0 AND 1024
            AND replay_input_validator_count IS NOT NULL
            AND replay_input_validator_count BETWEEN 0 AND 4096
            AND projection_output_sha256 IS NOT NULL
            AND projection_output_sha256 = canonical_v1_sha256
            AND projection_revision IS NOT NULL
            AND projection_revision BETWEEN 1 AND 9223372036854775807
            AND projection_artifact_name IS NOT NULL
            AND octet_length(projection_artifact_name) BETWEEN 1 AND 256
            AND projection_artifact_name = btrim(projection_artifact_name)
            AND projection_artifact_name COLLATE "C" ~ '^[!-~]+$'
            AND octet_length(projection_version) BETWEEN 1 AND 256
            AND projection_version = btrim(projection_version)
            AND projection_version COLLATE "C" ~ '^[!-~]+$'
            AND projection_artifact_sha256 IS NOT NULL
            AND octet_length(projection_artifact_sha256) = 32
            AND adjudicator_version IS NOT NULL
            AND octet_length(adjudicator_version) BETWEEN 1 AND 256
            AND adjudicator_version = btrim(adjudicator_version)
            AND adjudicator_version COLLATE "C" ~ '^[!-~]+$'
            AND adjudicator_artifact_name IS NOT NULL
            AND octet_length(adjudicator_artifact_name) BETWEEN 1 AND 256
            AND adjudicator_artifact_name = btrim(adjudicator_artifact_name)
            AND adjudicator_artifact_name COLLATE "C" ~ '^[!-~]+$'
            AND adjudicator_artifact_sha256 IS NOT NULL
            AND octet_length(adjudicator_artifact_sha256) = 32
        )
    );

-- Keep every existing deferred trigger attached to this same invoker function.
CREATE OR REPLACE FUNCTION engram.verify_belief_projection_revision()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    affected_tenant_id uuid;
    affected_site_id uuid;
    affected_belief_id uuid;
    current_row engram.beliefs_current%ROWTYPE;
    latest_history_row engram.belief_history%ROWTYPE;
    candidate_history_row engram.belief_history%ROWTYPE;
    supporting_claim_count bigint;
    contradicting_claim_count bigint;
    unresolved_claim_count bigint;
    claim_edge_count bigint;
    validator_snapshot_count bigint;
    replay_claim_count bigint;
    replay_edge_count bigint;
    replay_validator_count bigint;
BEGIN
    IF TG_OP = 'DELETE' THEN
        affected_tenant_id := OLD.tenant_id;
        affected_site_id := OLD.site_id;
        affected_belief_id := OLD.belief_id;
    ELSE
        affected_tenant_id := NEW.tenant_id;
        affected_site_id := NEW.site_id;
        affected_belief_id := NEW.belief_id;
    END IF;

    FOR candidate_history_row IN
        SELECT history.*
        FROM engram.belief_history AS history
        WHERE history.tenant_id = affected_tenant_id
          AND history.site_id = affected_site_id
          AND history.belief_id = affected_belief_id
          AND history.belief_contract_version = 1
    LOOP
        IF candidate_history_row.snapshot #>
                '{replay_input_manifest,counts,claims}'
                IS DISTINCT FROM to_jsonb(
                    candidate_history_row.replay_input_claim_count
                )
           OR (
              CASE
                WHEN jsonb_typeof(
                    candidate_history_row.snapshot #>
                        '{replay_input_manifest,claims}'
                ) = 'array' THEN
                    jsonb_array_length(
                        candidate_history_row.snapshot #>
                            '{replay_input_manifest,claims}'
                    ) IS DISTINCT FROM
                        candidate_history_row.replay_input_claim_count
                ELSE true
              END
           ) THEN
            RAISE EXCEPTION
                'Belief history replay Claim manifest does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        SELECT
            count(*) FILTER (WHERE relationship = 'SUPPORTS'),
            count(*) FILTER (WHERE relationship = 'CONTRADICTS')
        INTO supporting_claim_count, contradicting_claim_count
        FROM engram.belief_history_claims AS history_claim
        WHERE history_claim.tenant_id = candidate_history_row.tenant_id
          AND history_claim.site_id = candidate_history_row.site_id
          AND history_claim.belief_history_id
                = candidate_history_row.belief_history_id
          AND history_claim.belief_contract_version = 1;

        SELECT count(*)
        INTO unresolved_claim_count
        FROM engram.belief_history_unresolved_claims AS unresolved_claim
        WHERE unresolved_claim.tenant_id = candidate_history_row.tenant_id
          AND unresolved_claim.site_id = candidate_history_row.site_id
          AND unresolved_claim.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO claim_edge_count
        FROM engram.belief_history_claim_edges AS history_edge
        WHERE history_edge.tenant_id = candidate_history_row.tenant_id
          AND history_edge.site_id = candidate_history_row.site_id
          AND history_edge.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO validator_snapshot_count
        FROM engram.belief_history_validator_snapshots AS validator_snapshot
        WHERE validator_snapshot.tenant_id = candidate_history_row.tenant_id
          AND validator_snapshot.site_id = candidate_history_row.site_id
          AND validator_snapshot.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_claim_count
        FROM engram.belief_history_replay_claims AS replay_claim
        WHERE replay_claim.tenant_id = candidate_history_row.tenant_id
          AND replay_claim.site_id = candidate_history_row.site_id
          AND replay_claim.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_edge_count
        FROM engram.belief_history_replay_claim_edges AS replay_edge
        WHERE replay_edge.tenant_id = candidate_history_row.tenant_id
          AND replay_edge.site_id = candidate_history_row.site_id
          AND replay_edge.belief_history_id
                = candidate_history_row.belief_history_id;

        SELECT count(*)
        INTO replay_validator_count
        FROM engram.belief_history_replay_validators AS replay_validator
        WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
          AND replay_validator.site_id = candidate_history_row.site_id
          AND replay_validator.belief_history_id
                = candidate_history_row.belief_history_id;

        IF replay_claim_count
                <> candidate_history_row.replay_input_claim_count THEN
            RAISE EXCEPTION
                'Belief history replay Claim membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF replay_edge_count
                <> candidate_history_row.replay_input_edge_count THEN
            RAISE EXCEPTION
                'Belief history replay Edge membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF replay_validator_count
                <> candidate_history_row.replay_input_validator_count THEN
            RAISE EXCEPTION
                'Belief history replay validator membership does not match declared count'
                USING ERRCODE = '23514';
        END IF;

        IF NOT EXISTS (
            SELECT 1
            FROM engram.beliefs_current AS key_parent
            WHERE key_parent.tenant_id = candidate_history_row.tenant_id
              AND key_parent.site_id = candidate_history_row.site_id
              AND key_parent.belief_id = candidate_history_row.belief_id
              AND key_parent.belief_contract_version = 1
              AND ROW(
                    key_parent.subject_entity_id,
                    key_parent.predicate,
                    key_parent.organization_scope_id,
                    key_parent.household_scope_id,
                    key_parent.user_scope_id,
                    key_parent.robot_scope_id,
                    key_parent.task_scope_id,
                    key_parent.purpose_scope,
                    key_parent.scope_time,
                    key_parent.scope_valid_from_seconds,
                    key_parent.scope_valid_from_nanos,
                    key_parent.scope_valid_until_seconds,
                    key_parent.scope_valid_until_nanos,
                    key_parent.visibility_groups,
                    key_parent.privacy_class,
                    key_parent.projection_profile,
                    key_parent.stable_belief_key_bytes,
                    key_parent.stable_belief_key_sha256
                  ) IS NOT DISTINCT FROM ROW(
                    candidate_history_row.subject_entity_id,
                    candidate_history_row.predicate,
                    candidate_history_row.organization_scope_id,
                    candidate_history_row.household_scope_id,
                    candidate_history_row.user_scope_id,
                    candidate_history_row.robot_scope_id,
                    candidate_history_row.task_scope_id,
                    candidate_history_row.purpose_scope,
                    candidate_history_row.scope_time,
                    candidate_history_row.scope_valid_from_seconds,
                    candidate_history_row.scope_valid_from_nanos,
                    candidate_history_row.scope_valid_until_seconds,
                    candidate_history_row.scope_valid_until_nanos,
                    candidate_history_row.visibility_groups,
                    candidate_history_row.privacy_class,
                    candidate_history_row.projection_profile,
                    candidate_history_row.stable_belief_key_bytes,
                    candidate_history_row.stable_belief_key_sha256
                  )
        ) THEN
            RAISE EXCEPTION
                'Belief history revision target differs from current Belief identity'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_claims AS replay_claim
            JOIN engram.claims AS source_claim
              ON source_claim.tenant_id = replay_claim.tenant_id
             AND source_claim.site_id = replay_claim.site_id
             AND source_claim.claim_id = replay_claim.claim_id
             AND source_claim.claim_contract_version
                    = replay_claim.claim_contract_version
             AND source_claim.purpose_scope = replay_claim.purpose_scope
            WHERE replay_claim.tenant_id = candidate_history_row.tenant_id
              AND replay_claim.site_id = candidate_history_row.site_id
              AND replay_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND (
                    ROW(
                        source_claim.subject_entity_id,
                        source_claim.predicate,
                        source_claim.organization_scope_id,
                        source_claim.household_scope_id,
                        source_claim.user_scope_id,
                        source_claim.robot_scope_id,
                        source_claim.task_scope_id,
                        source_claim.purpose_scope,
                        source_claim.scope_time,
                        source_claim.scope_valid_from_seconds,
                        source_claim.scope_valid_from_nanos,
                        source_claim.scope_valid_until_seconds,
                        source_claim.scope_valid_until_nanos,
                        source_claim.visibility_groups,
                        source_claim.privacy_class
                    ) IS DISTINCT FROM ROW(
                        candidate_history_row.subject_entity_id,
                        candidate_history_row.predicate,
                        candidate_history_row.organization_scope_id,
                        candidate_history_row.household_scope_id,
                        candidate_history_row.user_scope_id,
                        candidate_history_row.robot_scope_id,
                        candidate_history_row.task_scope_id,
                        candidate_history_row.purpose_scope,
                        candidate_history_row.scope_time,
                        candidate_history_row.scope_valid_from_seconds,
                        candidate_history_row.scope_valid_from_nanos,
                        candidate_history_row.scope_valid_until_seconds,
                        candidate_history_row.scope_valid_until_nanos,
                        candidate_history_row.visibility_groups,
                        candidate_history_row.privacy_class
                    )
                    OR source_claim.value_kind IS DISTINCT FROM (
                        CASE candidate_history_row.projection_profile
                            WHEN 'TRAVERSABLE_V1' THEN 'BOOLEAN'
                            ELSE 'ENTITY'
                        END
                    )::engram.claim_value_kind
                    OR source_claim.unit IS NOT NULL
                    OR (
                        candidate_history_row.projection_profile = 'TRAVERSABLE_V1'
                        AND source_claim.valid_until_seconds IS NULL
                    )
                    OR (
                        candidate_history_row.projection_profile <> 'OWNED_BY_V1'
                        AND NOT EXISTS (
                            SELECT 1
                            FROM engram.belief_history_replay_claim_edges AS evidence_member
                            JOIN engram.claim_edges AS evidence_edge
                              ON evidence_edge.tenant_id = evidence_member.tenant_id
                             AND evidence_edge.site_id = evidence_member.site_id
                             AND evidence_edge.edge_id = evidence_member.edge_id
                             AND evidence_edge.claim_edge_contract_version = 1
                             AND evidence_edge.purpose_scope = evidence_member.purpose_scope
                            WHERE evidence_member.tenant_id = replay_claim.tenant_id
                              AND evidence_member.site_id = replay_claim.site_id
                              AND evidence_member.belief_history_id = replay_claim.belief_history_id
                              AND evidence_edge.from_claim_id = source_claim.claim_id
                              AND evidence_edge.target_event_id IS NOT NULL
                              AND evidence_edge.target_evidence_reference_ordinal IS NOT NULL
                        )
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay Claim does not match Belief target'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_claim_edges AS replay_edge
            JOIN engram.claim_edges AS source_edge
              ON source_edge.tenant_id = replay_edge.tenant_id
             AND source_edge.site_id = replay_edge.site_id
             AND source_edge.edge_id = replay_edge.edge_id
             AND source_edge.claim_edge_contract_version
                    = replay_edge.claim_edge_contract_version
             AND source_edge.purpose_scope = replay_edge.purpose_scope
            WHERE replay_edge.tenant_id = candidate_history_row.tenant_id
              AND replay_edge.site_id = candidate_history_row.site_id
              AND replay_edge.belief_history_id
                    = candidate_history_row.belief_history_id
              AND (
                    NOT EXISTS (
                        SELECT 1
                        FROM engram.belief_history_replay_claims AS from_claim
                        WHERE from_claim.tenant_id = replay_edge.tenant_id
                          AND from_claim.site_id = replay_edge.site_id
                          AND from_claim.belief_history_id
                                = replay_edge.belief_history_id
                          AND from_claim.claim_id = source_edge.from_claim_id
                    )
                    OR (
                        source_edge.to_claim_id IS NOT NULL
                        AND NOT EXISTS (
                            SELECT 1
                            FROM engram.belief_history_replay_claims AS to_claim
                            WHERE to_claim.tenant_id = replay_edge.tenant_id
                              AND to_claim.site_id = replay_edge.site_id
                              AND to_claim.belief_history_id
                                    = replay_edge.belief_history_id
                              AND to_claim.claim_id = source_edge.to_claim_id
                        )
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay Edge endpoints are absent from replay Claims'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_validators AS replay_validator
            WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
              AND replay_validator.site_id = candidate_history_row.site_id
              AND replay_validator.belief_history_id
                    = candidate_history_row.belief_history_id
              AND ROW(
                    replay_validator.evaluated_at_seconds,
                    replay_validator.evaluated_at_nanos
                  ) IS DISTINCT FROM ROW(
                    candidate_history_row.evaluated_at_seconds,
                    candidate_history_row.evaluated_at_nanos
                  )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay validator evaluation time differs from revision'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_replay_validators AS replay_validator
            JOIN engram.claim_edges AS source_edge
              ON source_edge.tenant_id = replay_validator.tenant_id
             AND source_edge.site_id = replay_validator.site_id
             AND source_edge.edge_id = replay_validator.relation_edge_id
             AND source_edge.claim_edge_contract_version = 1
             AND source_edge.purpose_scope = replay_validator.purpose_scope
            WHERE replay_validator.tenant_id = candidate_history_row.tenant_id
              AND replay_validator.site_id = candidate_history_row.site_id
              AND replay_validator.belief_history_id
                    = candidate_history_row.belief_history_id
              AND replay_validator.relation_edge_id IS NOT NULL
              AND (
                    source_edge.to_claim_id IS NULL
                    OR NOT (
                        (
                            source_edge.from_claim_id
                                = replay_validator.target_claim_id
                            AND source_edge.to_claim_id
                                = replay_validator.second_target_claim_id
                        ) OR (
                            source_edge.from_claim_id
                                = replay_validator.second_target_claim_id
                            AND source_edge.to_claim_id
                                = replay_validator.target_claim_id
                        )
                    )
                    OR (
                        replay_validator.validator_kind = 'EXACT_CONTRADICTION'
                        AND source_edge.edge_kind <> 'CONTRADICTS'
                    )
              )
        ) THEN
            RAISE EXCEPTION
                'Belief history replay validator relation does not match target pair'
                USING ERRCODE = '23514';
        END IF;

        IF supporting_claim_count
                <> candidate_history_row.expected_supporting_claim_count
           OR contradicting_claim_count
                <> candidate_history_row.expected_contradicting_claim_count
           OR unresolved_claim_count
                <> candidate_history_row.expected_unresolved_claim_count
           OR claim_edge_count
                <> candidate_history_row.expected_claim_edge_count
           OR validator_snapshot_count
                <> candidate_history_row.expected_validator_snapshot_count THEN
            RAISE EXCEPTION
                'Belief history revision lineage does not match declared counts'
                USING ERRCODE = '23514';
        END IF;

        IF EXISTS (
            SELECT 1
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = candidate_history_row.tenant_id
              AND history_claim.site_id = candidate_history_row.site_id
              AND history_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
              AND history_claim.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_unresolved_claims AS unresolved_claim
            WHERE unresolved_claim.tenant_id = candidate_history_row.tenant_id
              AND unresolved_claim.site_id = candidate_history_row.site_id
              AND unresolved_claim.belief_history_id
                    = candidate_history_row.belief_history_id
              AND unresolved_claim.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = candidate_history_row.tenant_id
              AND history_edge.site_id = candidate_history_row.site_id
              AND history_edge.belief_history_id
                    = candidate_history_row.belief_history_id
              AND history_edge.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
            UNION ALL
            SELECT 1
            FROM engram.belief_history_validator_snapshots AS validator_snapshot
            WHERE validator_snapshot.tenant_id = candidate_history_row.tenant_id
              AND validator_snapshot.site_id = candidate_history_row.site_id
              AND validator_snapshot.belief_history_id
                    = candidate_history_row.belief_history_id
              AND validator_snapshot.purpose_scope IS DISTINCT FROM candidate_history_row.purpose_scope
        ) THEN
            RAISE EXCEPTION
                'Belief history lineage purpose Scope differs from its revision'
                USING ERRCODE = '23514';
        END IF;
    END LOOP;

    SELECT current_belief.*
    INTO current_row
    FROM engram.beliefs_current AS current_belief
    WHERE current_belief.tenant_id = affected_tenant_id
      AND current_belief.site_id = affected_site_id
      AND current_belief.belief_id = affected_belief_id;

    IF NOT FOUND THEN
        IF EXISTS (
            SELECT 1
            FROM engram.belief_history AS orphan_history
            WHERE orphan_history.tenant_id = affected_tenant_id
              AND orphan_history.site_id = affected_site_id
              AND orphan_history.belief_id = affected_belief_id
              AND orphan_history.belief_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief history requires a current projection'
                USING ERRCODE = '23503';
        END IF;
        RETURN NULL;
    END IF;

    IF current_row.belief_contract_version = 0 THEN
        IF EXISTS (
            SELECT 1
            FROM engram.belief_history AS incompatible_history
            WHERE incompatible_history.tenant_id = affected_tenant_id
              AND incompatible_history.site_id = affected_site_id
              AND incompatible_history.belief_id = affected_belief_id
              AND incompatible_history.belief_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief history requires a v1 current projection'
                USING ERRCODE = '23503';
        END IF;
        RETURN NULL;
    END IF;

    SELECT history.*
    INTO latest_history_row
    FROM engram.belief_history AS history
    WHERE history.tenant_id = current_row.tenant_id
      AND history.site_id = current_row.site_id
      AND history.belief_id = current_row.belief_id
      AND history.belief_history_id = current_row.latest_belief_history_id
      AND history.projection_revision = current_row.projection_revision
      AND history.belief_contract_version = 1;

    IF NOT FOUND THEN
        RAISE EXCEPTION 'current v1 Belief does not name its exact v1 history revision'
            USING ERRCODE = '23503';
    END IF;

    IF current_row.purpose_scope IS DISTINCT FROM latest_history_row.purpose_scope THEN
        RAISE EXCEPTION 'current v1 Belief purpose Scope differs from its revision'
            USING ERRCODE = '23514';
    END IF;

    IF ROW(
        current_row.subject_entity_id,
        current_row.predicate,
        current_row.organization_scope_id,
        current_row.household_scope_id,
        current_row.user_scope_id,
        current_row.robot_scope_id,
        current_row.task_scope_id,
        current_row.visibility_groups,
        current_row.privacy_class,
        current_row.projection_profile,
        current_row.stable_belief_key_bytes,
        current_row.stable_belief_key_sha256,
        current_row.selected_value,
        current_row.alternative_values,
        current_row.selected_value_protobuf,
        current_row.selected_value_sha256,
        current_row.alternative_value_protobufs,
        current_row.alternative_value_sha256s,
        current_row.probability,
        current_row.status,
        current_row.independent_evidence_count,
        current_row.actionability_summary,
        current_row.canonical_v1_bytes,
        current_row.canonical_v1_sha256,
        current_row.projection_input_sha256,
        current_row.projection_output_sha256,
        current_row.projection_revision,
        current_row.projection_artifact_name,
        current_row.projection_version,
        current_row.projection_artifact_sha256,
        current_row.adjudicator_artifact_name,
        current_row.adjudicator_version,
        current_row.adjudicator_artifact_sha256,
        current_row.valid_time,
        current_row.valid_from_seconds,
        current_row.valid_from_nanos,
        current_row.valid_until_seconds,
        current_row.valid_until_nanos,
        current_row.scope_time,
        current_row.scope_valid_from_seconds,
        current_row.scope_valid_from_nanos,
        current_row.scope_valid_until_seconds,
        current_row.scope_valid_until_nanos,
        current_row.evaluated_at_seconds,
        current_row.evaluated_at_nanos,
        current_row.computed_at,
        current_row.computed_at_seconds,
        current_row.computed_at_nanos,
        current_row.expected_supporting_claim_count,
        current_row.expected_contradicting_claim_count,
        current_row.expected_unresolved_claim_count,
        current_row.expected_claim_edge_count,
        current_row.expected_validator_snapshot_count,
        current_row.lineage_manifest_sha256
    ) IS DISTINCT FROM ROW(
        latest_history_row.subject_entity_id,
        latest_history_row.predicate,
        latest_history_row.organization_scope_id,
        latest_history_row.household_scope_id,
        latest_history_row.user_scope_id,
        latest_history_row.robot_scope_id,
        latest_history_row.task_scope_id,
        latest_history_row.visibility_groups,
        latest_history_row.privacy_class,
        latest_history_row.projection_profile,
        latest_history_row.stable_belief_key_bytes,
        latest_history_row.stable_belief_key_sha256,
        latest_history_row.selected_value,
        latest_history_row.alternative_values,
        latest_history_row.selected_value_protobuf,
        latest_history_row.selected_value_sha256,
        latest_history_row.alternative_value_protobufs,
        latest_history_row.alternative_value_sha256s,
        latest_history_row.probability,
        latest_history_row.status,
        latest_history_row.independent_evidence_count,
        latest_history_row.actionability_summary,
        latest_history_row.canonical_v1_bytes,
        latest_history_row.canonical_v1_sha256,
        latest_history_row.projection_input_sha256,
        latest_history_row.projection_output_sha256,
        latest_history_row.projection_revision,
        latest_history_row.projection_artifact_name,
        latest_history_row.projection_version,
        latest_history_row.projection_artifact_sha256,
        latest_history_row.adjudicator_artifact_name,
        latest_history_row.adjudicator_version,
        latest_history_row.adjudicator_artifact_sha256,
        latest_history_row.valid_time,
        latest_history_row.valid_from_seconds,
        latest_history_row.valid_from_nanos,
        latest_history_row.valid_until_seconds,
        latest_history_row.valid_until_nanos,
        latest_history_row.scope_time,
        latest_history_row.scope_valid_from_seconds,
        latest_history_row.scope_valid_from_nanos,
        latest_history_row.scope_valid_until_seconds,
        latest_history_row.scope_valid_until_nanos,
        latest_history_row.evaluated_at_seconds,
        latest_history_row.evaluated_at_nanos,
        latest_history_row.computed_at,
        latest_history_row.computed_at_seconds,
        latest_history_row.computed_at_nanos,
        latest_history_row.expected_supporting_claim_count,
        latest_history_row.expected_contradicting_claim_count,
        latest_history_row.expected_unresolved_claim_count,
        latest_history_row.expected_claim_edge_count,
        latest_history_row.expected_validator_snapshot_count,
        latest_history_row.lineage_manifest_sha256
    ) THEN
        RAISE EXCEPTION 'current v1 Belief differs from its named history revision'
            USING ERRCODE = '23514';
    END IF;

    SELECT
        count(*) FILTER (WHERE relationship = 'SUPPORTS'),
        count(*) FILTER (WHERE relationship = 'CONTRADICTS')
    INTO supporting_claim_count, contradicting_claim_count
    FROM engram.belief_current_claims AS current_claim
    WHERE current_claim.tenant_id = current_row.tenant_id
      AND current_claim.site_id = current_row.site_id
      AND current_claim.belief_id = current_row.belief_id
      AND current_claim.belief_contract_version = 1;

    SELECT count(*)
    INTO unresolved_claim_count
    FROM engram.belief_current_unresolved_claims AS unresolved_claim
    WHERE unresolved_claim.tenant_id = current_row.tenant_id
      AND unresolved_claim.site_id = current_row.site_id
      AND unresolved_claim.belief_id = current_row.belief_id;

    SELECT count(*)
    INTO claim_edge_count
    FROM engram.belief_current_claim_edges AS current_edge
    WHERE current_edge.tenant_id = current_row.tenant_id
      AND current_edge.site_id = current_row.site_id
      AND current_edge.belief_id = current_row.belief_id;

    IF supporting_claim_count <> current_row.expected_supporting_claim_count
       OR contradicting_claim_count
            <> current_row.expected_contradicting_claim_count
       OR unresolved_claim_count <> current_row.expected_unresolved_claim_count
       OR claim_edge_count <> current_row.expected_claim_edge_count THEN
        RAISE EXCEPTION 'current v1 Belief lineage does not match declared counts'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        SELECT 1
        FROM engram.belief_current_claims AS current_claim
        WHERE current_claim.tenant_id = current_row.tenant_id
          AND current_claim.site_id = current_row.site_id
          AND current_claim.belief_id = current_row.belief_id
          AND current_claim.belief_contract_version = 1
          AND current_claim.purpose_scope IS DISTINCT FROM current_row.purpose_scope
        UNION ALL
        SELECT 1
        FROM engram.belief_current_unresolved_claims AS current_unresolved
        WHERE current_unresolved.tenant_id = current_row.tenant_id
          AND current_unresolved.site_id = current_row.site_id
          AND current_unresolved.belief_id = current_row.belief_id
          AND current_unresolved.purpose_scope IS DISTINCT FROM current_row.purpose_scope
        UNION ALL
        SELECT 1
        FROM engram.belief_current_claim_edges AS current_edge
        WHERE current_edge.tenant_id = current_row.tenant_id
          AND current_edge.site_id = current_row.site_id
          AND current_edge.belief_id = current_row.belief_id
          AND current_edge.purpose_scope IS DISTINCT FROM current_row.purpose_scope
    ) THEN
        RAISE EXCEPTION
            'current v1 Belief lineage purpose Scope differs from its revision'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_unresolved.claim_id
            FROM engram.belief_current_unresolved_claims AS current_unresolved
            WHERE current_unresolved.tenant_id = current_row.tenant_id
              AND current_unresolved.site_id = current_row.site_id
              AND current_unresolved.belief_id = current_row.belief_id
            EXCEPT
            SELECT history_unresolved.claim_id
            FROM engram.belief_history_unresolved_claims AS history_unresolved
            WHERE history_unresolved.tenant_id = latest_history_row.tenant_id
              AND history_unresolved.site_id = latest_history_row.site_id
              AND history_unresolved.belief_history_id
                    = latest_history_row.belief_history_id
        ) UNION ALL (
            SELECT history_unresolved.claim_id
            FROM engram.belief_history_unresolved_claims AS history_unresolved
            WHERE history_unresolved.tenant_id = latest_history_row.tenant_id
              AND history_unresolved.site_id = latest_history_row.site_id
              AND history_unresolved.belief_history_id
                    = latest_history_row.belief_history_id
            EXCEPT
            SELECT current_unresolved.claim_id
            FROM engram.belief_current_unresolved_claims AS current_unresolved
            WHERE current_unresolved.tenant_id = current_row.tenant_id
              AND current_unresolved.site_id = current_row.site_id
              AND current_unresolved.belief_id = current_row.belief_id
        )
    ) THEN
        RAISE EXCEPTION
            'current and history unresolved Claim lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_claim.claim_id, current_claim.relationship
            FROM engram.belief_current_claims AS current_claim
            WHERE current_claim.tenant_id = current_row.tenant_id
              AND current_claim.site_id = current_row.site_id
              AND current_claim.belief_id = current_row.belief_id
              AND current_claim.belief_contract_version = 1
            EXCEPT
            SELECT history_claim.claim_id, history_claim.relationship
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = latest_history_row.tenant_id
              AND history_claim.site_id = latest_history_row.site_id
              AND history_claim.belief_history_id
                    = latest_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
        ) UNION ALL (
            SELECT history_claim.claim_id, history_claim.relationship
            FROM engram.belief_history_claims AS history_claim
            WHERE history_claim.tenant_id = latest_history_row.tenant_id
              AND history_claim.site_id = latest_history_row.site_id
              AND history_claim.belief_history_id
                    = latest_history_row.belief_history_id
              AND history_claim.belief_contract_version = 1
            EXCEPT
            SELECT current_claim.claim_id, current_claim.relationship
            FROM engram.belief_current_claims AS current_claim
            WHERE current_claim.tenant_id = current_row.tenant_id
              AND current_claim.site_id = current_row.site_id
              AND current_claim.belief_id = current_row.belief_id
              AND current_claim.belief_contract_version = 1
        )
    ) THEN
        RAISE EXCEPTION 'current and history Claim lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    IF EXISTS (
        (
            SELECT current_edge.edge_id
            FROM engram.belief_current_claim_edges AS current_edge
            WHERE current_edge.tenant_id = current_row.tenant_id
              AND current_edge.site_id = current_row.site_id
              AND current_edge.belief_id = current_row.belief_id
            EXCEPT
            SELECT history_edge.edge_id
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = latest_history_row.tenant_id
              AND history_edge.site_id = latest_history_row.site_id
              AND history_edge.belief_history_id
                    = latest_history_row.belief_history_id
        ) UNION ALL (
            SELECT history_edge.edge_id
            FROM engram.belief_history_claim_edges AS history_edge
            WHERE history_edge.tenant_id = latest_history_row.tenant_id
              AND history_edge.site_id = latest_history_row.site_id
              AND history_edge.belief_history_id
                    = latest_history_row.belief_history_id
            EXCEPT
            SELECT current_edge.edge_id
            FROM engram.belief_current_claim_edges AS current_edge
            WHERE current_edge.tenant_id = current_row.tenant_id
              AND current_edge.site_id = current_row.site_id
              AND current_edge.belief_id = current_row.belief_id
        )
    ) THEN
        RAISE EXCEPTION 'current and history Claim-edge lineage sets differ'
            USING ERRCODE = '23514';
    END IF;

    RETURN NULL;
END
$function$;

REVOKE ALL ON FUNCTION engram.verify_belief_projection_revision() FROM PUBLIC;
