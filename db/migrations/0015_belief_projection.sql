SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Existing Belief rows and their four pre-v1 write seams remain the exact v0
-- relational projection. The Inspector ownership writer still omits a contract
-- version, so engram_app remains a trusted temporary compatibility seam whose
-- writes take the v0 default. The exact projector opts into v1 explicitly.
-- Remove this compatibility only after every legacy writer is migrated.
ALTER TABLE engram.beliefs_current
    ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0;
ALTER TABLE engram.belief_history
    ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0;
ALTER TABLE engram.belief_current_claims
    ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0;
ALTER TABLE engram.belief_history_claims
    ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0;

-- A current v1 Belief is an exact, replayable materialization. The relational
-- JSON and timestamptz fields remain query projections; canonical protobuf
-- bytes, hashes, and seconds/nanos sidecars are authoritative.
ALTER TABLE engram.beliefs_current
    ADD COLUMN stable_belief_key_bytes bytea,
    ADD COLUMN stable_belief_key_sha256 bytea,
    ADD COLUMN selected_value_protobuf bytea,
    ADD COLUMN selected_value_sha256 bytea,
    ADD COLUMN alternative_value_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN alternative_value_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN canonical_v1_bytes bytea,
    ADD COLUMN canonical_v1_sha256 bytea,
    ADD COLUMN projection_input_sha256 bytea,
    ADD COLUMN projection_output_sha256 bytea,
    ADD COLUMN projection_revision bigint,
    ADD COLUMN latest_belief_history_id uuid,
    ADD COLUMN projection_artifact_name text,
    ADD COLUMN projection_artifact_sha256 bytea,
    ADD COLUMN adjudicator_artifact_name text,
    ADD COLUMN adjudicator_artifact_sha256 bytea,
    ADD COLUMN valid_from_seconds bigint,
    ADD COLUMN valid_from_nanos integer,
    ADD COLUMN valid_until_seconds bigint,
    ADD COLUMN valid_until_nanos integer,
    ADD COLUMN scope_valid_from_seconds bigint,
    ADD COLUMN scope_valid_from_nanos integer,
    ADD COLUMN scope_valid_until_seconds bigint,
    ADD COLUMN scope_valid_until_nanos integer,
    ADD COLUMN evaluated_at_seconds bigint,
    ADD COLUMN evaluated_at_nanos integer,
    ADD COLUMN computed_at_seconds bigint,
    ADD COLUMN computed_at_nanos integer,
    ADD COLUMN expected_supporting_claim_count integer,
    ADD COLUMN expected_contradicting_claim_count integer,
    ADD COLUMN expected_unresolved_claim_count integer,
    ADD COLUMN expected_claim_edge_count integer,
    ADD COLUMN expected_validator_snapshot_count integer,
    ADD COLUMN lineage_manifest_sha256 bytea,
    ADD COLUMN visibility_groups text[] NOT NULL DEFAULT ARRAY[]::text[],
    ADD COLUMN projection_profile text,
    ADD CONSTRAINT beliefs_current_contract_version_check CHECK (
        belief_contract_version IN (0, 1)
    ),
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
            AND predicate = 'owned_by'
            AND cardinality(purpose_scope) = 1
            AND engram.bounded_unique_ascii_tokens(
                visibility_groups,
                64,
                256
            )
            AND projection_profile = 'OWNED_BY_V1'
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_value_contract_check CHECK (
        (
            belief_contract_version = 0
            AND selected_value_protobuf IS NULL
            AND selected_value_sha256 IS NULL
        ) OR (
            belief_contract_version = 1
            AND (
                (
                    status = 'UNKNOWN'
                    AND selected_value IS NULL
                    AND selected_value_protobuf IS NULL
                    AND selected_value_sha256 IS NULL
                    AND cardinality(alternative_value_protobufs) = 0
                ) OR (
                    status = 'DISPUTED'
                    AND selected_value IS NULL
                    AND selected_value_protobuf IS NULL
                    AND selected_value_sha256 IS NULL
                    AND cardinality(alternative_value_protobufs) > 0
                ) OR (
                    status NOT IN ('UNKNOWN', 'DISPUTED')
                    AND selected_value IS NOT NULL
                    AND selected_value_protobuf IS NOT NULL
                    AND octet_length(selected_value_protobuf) BETWEEN 1 AND 1048576
                    AND selected_value_sha256 IS NOT NULL
                    AND octet_length(selected_value_sha256) = 32
                    AND selected_value_sha256 = public.digest(
                        selected_value_protobuf,
                        'sha256'
                    )
                )
            )
            AND engram.bounded_canonical_byte_values(
                alternative_value_protobufs,
                alternative_value_sha256s,
                64,
                1048576,
                4194304
            )
            AND jsonb_array_length(alternative_values)
                = cardinality(alternative_value_protobufs)
            AND probability NOT IN (
                'Infinity'::double precision,
                '-Infinity'::double precision,
                'NaN'::double precision
            )
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_valid_time_check CHECK (
        (
            belief_contract_version = 0
            AND valid_from_seconds IS NULL
            AND valid_from_nanos IS NULL
            AND valid_until_seconds IS NULL
            AND valid_until_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND valid_from_seconds IS NOT NULL
            AND valid_from_seconds BETWEEN -62135596800 AND 253402300799
            AND valid_from_nanos IS NOT NULL
            AND valid_from_nanos BETWEEN 0 AND 999999999
            AND (
                (valid_until_seconds IS NULL AND valid_until_nanos IS NULL)
                OR (
                    valid_until_seconds IS NOT NULL
                    AND valid_until_nanos IS NOT NULL
                    AND valid_until_seconds BETWEEN -62135596800 AND 253402300799
                    AND valid_until_nanos BETWEEN 0 AND 999999999
                    AND (valid_until_seconds, valid_until_nanos)
                        > (valid_from_seconds, valid_from_nanos)
                )
            )
            AND lower(valid_time) = engram.protobuf_timestamp_projection(
                valid_from_seconds,
                valid_from_nanos
            )
            AND (
                (valid_until_seconds IS NULL AND upper(valid_time) IS NULL)
                OR upper(valid_time) = engram.protobuf_timestamp_upper_projection(
                    valid_until_seconds,
                    valid_until_nanos
                )
            )
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_scope_time_check CHECK (
        (
            belief_contract_version = 0
            AND scope_valid_from_seconds IS NULL
            AND scope_valid_from_nanos IS NULL
            AND scope_valid_until_seconds IS NULL
            AND scope_valid_until_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND (
                (
                    scope_time IS NULL
                    AND scope_valid_from_seconds IS NULL
                    AND scope_valid_from_nanos IS NULL
                    AND scope_valid_until_seconds IS NULL
                    AND scope_valid_until_nanos IS NULL
                ) OR (
                    scope_time IS NOT NULL
                    AND scope_valid_from_seconds IS NOT NULL
                    AND scope_valid_from_seconds
                        BETWEEN -62135596800 AND 253402300799
                    AND scope_valid_from_nanos IS NOT NULL
                    AND scope_valid_from_nanos BETWEEN 0 AND 999999999
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND scope_valid_until_nanos IS NULL
                        ) OR (
                            scope_valid_until_seconds IS NOT NULL
                            AND scope_valid_until_nanos IS NOT NULL
                            AND scope_valid_until_seconds
                                BETWEEN -62135596800 AND 253402300799
                            AND scope_valid_until_nanos BETWEEN 0 AND 999999999
                            AND (
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            ) > (
                                scope_valid_from_seconds,
                                scope_valid_from_nanos
                            )
                        )
                    )
                    AND lower(scope_time) = engram.protobuf_timestamp_projection(
                        scope_valid_from_seconds,
                        scope_valid_from_nanos
                    )
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND upper(scope_time) IS NULL
                        ) OR upper(scope_time)
                            = engram.protobuf_timestamp_upper_projection(
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            )
                    )
                )
            )
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_evaluated_time_check CHECK (
        (
            belief_contract_version = 0
            AND evaluated_at_seconds IS NULL
            AND evaluated_at_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND evaluated_at_seconds IS NOT NULL
            AND evaluated_at_seconds BETWEEN -62135596800 AND 253402300799
            AND evaluated_at_nanos IS NOT NULL
            AND evaluated_at_nanos BETWEEN 0 AND 999999999
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_computed_time_check CHECK (
        (
            belief_contract_version = 0
            AND computed_at_seconds IS NULL
            AND computed_at_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND computed_at_seconds IS NOT NULL
            AND computed_at_seconds BETWEEN -62135596800 AND 253402300799
            AND computed_at_nanos IS NOT NULL
            AND computed_at_nanos BETWEEN 0 AND 999999999
            AND computed_at = engram.protobuf_timestamp_projection(
                computed_at_seconds,
                computed_at_nanos
            )
        )
    ),
    ADD CONSTRAINT beliefs_current_v1_lineage_counts_check CHECK (
        (
            belief_contract_version = 0
            AND expected_supporting_claim_count IS NULL
            AND expected_contradicting_claim_count IS NULL
            AND expected_unresolved_claim_count IS NULL
            AND expected_claim_edge_count IS NULL
            AND expected_validator_snapshot_count IS NULL
            AND lineage_manifest_sha256 IS NULL
        ) OR (
            belief_contract_version = 1
            AND expected_supporting_claim_count IS NOT NULL
            AND expected_supporting_claim_count BETWEEN 0 AND 65535
            AND expected_contradicting_claim_count IS NOT NULL
            AND expected_contradicting_claim_count BETWEEN 0 AND 65535
            AND expected_unresolved_claim_count IS NOT NULL
            AND expected_unresolved_claim_count BETWEEN 0 AND 65535
            AND expected_claim_edge_count IS NOT NULL
            AND expected_claim_edge_count BETWEEN 0 AND 65535
            AND expected_validator_snapshot_count IS NOT NULL
            AND expected_validator_snapshot_count BETWEEN 0 AND 65535
            AND lineage_manifest_sha256 IS NOT NULL
            AND octet_length(lineage_manifest_sha256) = 32
        )
    ),
    -- Starter v1 does not yet adjudicate evidence independence or
    -- actionability. Freeze both query projections until a later version can
    -- compute and persist them as part of the immutable revision contract.
    ADD CONSTRAINT beliefs_current_v1_deferred_fields_check CHECK (
        belief_contract_version = 0
        OR (
            independent_evidence_count = 0
            AND actionability_summary = '{}'::jsonb
        )
    );

-- Include exact key bytes in uniqueness so a SHA-256 collision cannot merge
-- distinct Belief keys. The leading hash keeps equality probes selective.
CREATE UNIQUE INDEX beliefs_current_v1_exact_key_unique
    ON engram.beliefs_current (
        tenant_id,
        site_id,
        stable_belief_key_sha256, stable_belief_key_bytes
    )
    WHERE belief_contract_version = 1;

-- History retains the exact projection rather than only a convenient JSON
-- snapshot. This makes every revision independently replayable and preserves
-- historical answers after the current row advances.
ALTER TABLE engram.belief_history
    ADD COLUMN subject_entity_id uuid,
    ADD COLUMN predicate text,
    ADD COLUMN organization_scope_id uuid,
    ADD COLUMN household_scope_id uuid,
    ADD COLUMN user_scope_id uuid,
    ADD COLUMN robot_scope_id uuid,
    ADD COLUMN task_scope_id uuid,
    ADD COLUMN visibility_groups text[] NOT NULL DEFAULT ARRAY[]::text[],
    ADD COLUMN privacy_class engram.privacy_class,
    ADD COLUMN projection_profile text,
    ADD COLUMN stable_belief_key_bytes bytea,
    ADD COLUMN stable_belief_key_sha256 bytea,
    ADD COLUMN selected_value jsonb,
    ADD COLUMN alternative_values jsonb,
    ADD COLUMN selected_value_protobuf bytea,
    ADD COLUMN selected_value_sha256 bytea,
    ADD COLUMN alternative_value_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN alternative_value_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[],
    ADD COLUMN probability double precision,
    ADD COLUMN status engram.belief_status,
    ADD COLUMN independent_evidence_count bigint NOT NULL DEFAULT 0,
    ADD COLUMN actionability_summary jsonb NOT NULL DEFAULT '{}'::jsonb,
    ADD COLUMN canonical_v1_bytes bytea,
    ADD COLUMN canonical_v1_sha256 bytea,
    ADD COLUMN projection_input_v1_bytes bytea,
    ADD COLUMN projection_input_sha256 bytea,
    ADD COLUMN replay_input_claim_count integer,
    ADD COLUMN replay_input_edge_count integer,
    ADD COLUMN replay_input_validator_count integer,
    ADD COLUMN projection_output_sha256 bytea,
    ADD COLUMN projection_revision bigint,
    ADD COLUMN projection_artifact_name text,
    ADD COLUMN projection_artifact_sha256 bytea,
    ADD COLUMN adjudicator_version text,
    ADD COLUMN adjudicator_artifact_name text,
    ADD COLUMN adjudicator_artifact_sha256 bytea,
    ADD COLUMN valid_time tstzrange,
    ADD COLUMN valid_from_seconds bigint,
    ADD COLUMN valid_from_nanos integer,
    ADD COLUMN valid_until_seconds bigint,
    ADD COLUMN valid_until_nanos integer,
    ADD COLUMN scope_time tstzrange,
    ADD COLUMN scope_valid_from_seconds bigint,
    ADD COLUMN scope_valid_from_nanos integer,
    ADD COLUMN scope_valid_until_seconds bigint,
    ADD COLUMN scope_valid_until_nanos integer,
    ADD COLUMN evaluated_at_seconds bigint,
    ADD COLUMN evaluated_at_nanos integer,
    ADD COLUMN computed_at timestamptz,
    ADD COLUMN computed_at_seconds bigint,
    ADD COLUMN computed_at_nanos integer,
    ADD COLUMN recorded_at_seconds bigint,
    ADD COLUMN recorded_at_nanos integer,
    ADD COLUMN expected_supporting_claim_count integer,
    ADD COLUMN expected_contradicting_claim_count integer,
    ADD COLUMN expected_unresolved_claim_count integer,
    ADD COLUMN expected_claim_edge_count integer,
    ADD COLUMN expected_validator_snapshot_count integer,
    ADD COLUMN lineage_manifest_sha256 bytea,
    ADD CONSTRAINT belief_history_contract_version_check CHECK (
        belief_contract_version IN (0, 1)
    ),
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
            AND predicate = 'owned_by'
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
            AND projection_profile = 'OWNED_BY_V1'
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
    ),
    ADD CONSTRAINT belief_history_v1_value_contract_check CHECK (
        (
            belief_contract_version = 0
            AND selected_value IS NULL
            AND alternative_values IS NULL
            AND selected_value_protobuf IS NULL
            AND selected_value_sha256 IS NULL
            AND probability IS NULL
            AND status IS NULL
        ) OR (
            belief_contract_version = 1
            AND alternative_values IS NOT NULL
            AND jsonb_typeof(alternative_values) = 'array'
            AND status IS NOT NULL
            AND (
                (
                    status = 'UNKNOWN'
                    AND selected_value IS NULL
                    AND selected_value_protobuf IS NULL
                    AND selected_value_sha256 IS NULL
                    AND cardinality(alternative_value_protobufs) = 0
                ) OR (
                    status = 'DISPUTED'
                    AND selected_value IS NULL
                    AND selected_value_protobuf IS NULL
                    AND selected_value_sha256 IS NULL
                    AND cardinality(alternative_value_protobufs) > 0
                ) OR (
                    status NOT IN ('UNKNOWN', 'DISPUTED')
                    AND selected_value IS NOT NULL
                    AND selected_value_protobuf IS NOT NULL
                    AND octet_length(selected_value_protobuf) BETWEEN 1 AND 1048576
                    AND selected_value_sha256 IS NOT NULL
                    AND octet_length(selected_value_sha256) = 32
                    AND selected_value_sha256 = public.digest(
                        selected_value_protobuf,
                        'sha256'
                    )
                )
            )
            AND engram.bounded_canonical_byte_values(
                alternative_value_protobufs,
                alternative_value_sha256s,
                64,
                1048576,
                4194304
            )
            AND jsonb_array_length(alternative_values)
                = cardinality(alternative_value_protobufs)
            AND probability IS NOT NULL
            AND probability BETWEEN 0.0 AND 1.0
            AND probability NOT IN (
                'Infinity'::double precision,
                '-Infinity'::double precision,
                'NaN'::double precision
            )
        )
    ),
    ADD CONSTRAINT belief_history_v1_valid_time_check CHECK (
        (
            belief_contract_version = 0
            AND valid_time IS NULL
            AND valid_from_seconds IS NULL
            AND valid_from_nanos IS NULL
            AND valid_until_seconds IS NULL
            AND valid_until_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND valid_time IS NOT NULL
            AND engram.emp_time_interval(valid_time)
            AND valid_from_seconds IS NOT NULL
            AND valid_from_seconds BETWEEN -62135596800 AND 253402300799
            AND valid_from_nanos IS NOT NULL
            AND valid_from_nanos BETWEEN 0 AND 999999999
            AND (
                (valid_until_seconds IS NULL AND valid_until_nanos IS NULL)
                OR (
                    valid_until_seconds IS NOT NULL
                    AND valid_until_nanos IS NOT NULL
                    AND valid_until_seconds BETWEEN -62135596800 AND 253402300799
                    AND valid_until_nanos BETWEEN 0 AND 999999999
                    AND (valid_until_seconds, valid_until_nanos)
                        > (valid_from_seconds, valid_from_nanos)
                )
            )
            AND lower(valid_time) = engram.protobuf_timestamp_projection(
                valid_from_seconds,
                valid_from_nanos
            )
            AND (
                (valid_until_seconds IS NULL AND upper(valid_time) IS NULL)
                OR upper(valid_time) = engram.protobuf_timestamp_upper_projection(
                    valid_until_seconds,
                    valid_until_nanos
                )
            )
        )
    ),
    ADD CONSTRAINT belief_history_v1_scope_time_check CHECK (
        (
            belief_contract_version = 0
            AND scope_time IS NULL
            AND scope_valid_from_seconds IS NULL
            AND scope_valid_from_nanos IS NULL
            AND scope_valid_until_seconds IS NULL
            AND scope_valid_until_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND (
                (
                    scope_time IS NULL
                    AND scope_valid_from_seconds IS NULL
                    AND scope_valid_from_nanos IS NULL
                    AND scope_valid_until_seconds IS NULL
                    AND scope_valid_until_nanos IS NULL
                ) OR (
                    scope_time IS NOT NULL
                    AND engram.emp_time_interval(scope_time)
                    AND scope_valid_from_seconds IS NOT NULL
                    AND scope_valid_from_seconds
                        BETWEEN -62135596800 AND 253402300799
                    AND scope_valid_from_nanos IS NOT NULL
                    AND scope_valid_from_nanos BETWEEN 0 AND 999999999
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND scope_valid_until_nanos IS NULL
                        ) OR (
                            scope_valid_until_seconds IS NOT NULL
                            AND scope_valid_until_nanos IS NOT NULL
                            AND scope_valid_until_seconds
                                BETWEEN -62135596800 AND 253402300799
                            AND scope_valid_until_nanos BETWEEN 0 AND 999999999
                            AND (
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            ) > (
                                scope_valid_from_seconds,
                                scope_valid_from_nanos
                            )
                        )
                    )
                    AND lower(scope_time) = engram.protobuf_timestamp_projection(
                        scope_valid_from_seconds,
                        scope_valid_from_nanos
                    )
                    AND (
                        (
                            scope_valid_until_seconds IS NULL
                            AND upper(scope_time) IS NULL
                        ) OR upper(scope_time)
                            = engram.protobuf_timestamp_upper_projection(
                                scope_valid_until_seconds,
                                scope_valid_until_nanos
                            )
                    )
                )
            )
        )
    ),
    ADD CONSTRAINT belief_history_v1_evaluated_time_check CHECK (
        (
            belief_contract_version = 0
            AND evaluated_at_seconds IS NULL
            AND evaluated_at_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND evaluated_at_seconds IS NOT NULL
            AND evaluated_at_seconds BETWEEN -62135596800 AND 253402300799
            AND evaluated_at_nanos IS NOT NULL
            AND evaluated_at_nanos BETWEEN 0 AND 999999999
        )
    ),
    ADD CONSTRAINT belief_history_v1_computed_time_check CHECK (
        (
            belief_contract_version = 0
            AND computed_at IS NULL
            AND computed_at_seconds IS NULL
            AND computed_at_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND computed_at IS NOT NULL
            AND computed_at_seconds IS NOT NULL
            AND computed_at_seconds BETWEEN -62135596800 AND 253402300799
            AND computed_at_nanos IS NOT NULL
            AND computed_at_nanos BETWEEN 0 AND 999999999
            AND computed_at = engram.protobuf_timestamp_projection(
                computed_at_seconds,
                computed_at_nanos
            )
        )
    ),
    ADD CONSTRAINT belief_history_v1_recorded_time_check CHECK (
        (
            belief_contract_version = 0
            AND recorded_at_seconds IS NULL
            AND recorded_at_nanos IS NULL
        ) OR (
            belief_contract_version = 1
            AND recorded_at_seconds IS NOT NULL
            AND recorded_at_seconds BETWEEN -62135596800 AND 253402300799
            AND recorded_at_nanos IS NOT NULL
            AND recorded_at_nanos BETWEEN 0 AND 999999999
            AND recorded_at = engram.protobuf_timestamp_projection(
                recorded_at_seconds,
                recorded_at_nanos
            )
        )
    ),
    ADD CONSTRAINT belief_history_v1_lineage_counts_check CHECK (
        (
            belief_contract_version = 0
            AND expected_supporting_claim_count IS NULL
            AND expected_contradicting_claim_count IS NULL
            AND expected_unresolved_claim_count IS NULL
            AND expected_claim_edge_count IS NULL
            AND expected_validator_snapshot_count IS NULL
            AND lineage_manifest_sha256 IS NULL
        ) OR (
            belief_contract_version = 1
            AND expected_supporting_claim_count IS NOT NULL
            AND expected_supporting_claim_count BETWEEN 0 AND 65535
            AND expected_contradicting_claim_count IS NOT NULL
            AND expected_contradicting_claim_count BETWEEN 0 AND 65535
            AND expected_unresolved_claim_count IS NOT NULL
            AND expected_unresolved_claim_count BETWEEN 0 AND 65535
            AND expected_claim_edge_count IS NOT NULL
            AND expected_claim_edge_count BETWEEN 0 AND 65535
            AND expected_validator_snapshot_count IS NOT NULL
            AND expected_validator_snapshot_count BETWEEN 0 AND 65535
            AND lineage_manifest_sha256 IS NOT NULL
            AND octet_length(lineage_manifest_sha256) = 32
        )
    ),
    ADD CONSTRAINT belief_history_v1_deferred_fields_check CHECK (
        belief_contract_version = 0
        OR (
            independent_evidence_count = 0
            AND actionability_summary = '{}'::jsonb
        )
    ),
    ADD CONSTRAINT belief_history_exact_revision_unique UNIQUE (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ),
    ADD CONSTRAINT belief_history_v1_subject_fkey FOREIGN KEY (
        tenant_id,
        site_id,
        subject_entity_id
    ) REFERENCES engram.entities (tenant_id, site_id, entity_id);

-- Replay membership is a typed immutable database contract. These exact
-- source/parent identities let native foreign keys bind every archived input
-- to the same canonical contract version and purpose Scope used by the
-- revision; the JSON manifest below is only a query projection.
ALTER TABLE engram.claims
    ADD CONSTRAINT claims_replay_identity_unique UNIQUE (
        tenant_id,
        site_id,
        claim_id,
        claim_contract_version,
        purpose_scope
    );

ALTER TABLE engram.claim_edges
    ADD CONSTRAINT claim_edges_replay_identity_unique UNIQUE (
        tenant_id,
        site_id,
        edge_id,
        claim_edge_contract_version,
        purpose_scope
    );

ALTER TABLE engram.belief_history
    ADD CONSTRAINT belief_history_v1_replay_parent_unique UNIQUE (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    );

CREATE UNIQUE INDEX belief_history_v1_revision_unique
    ON engram.belief_history (
        tenant_id,
        site_id,
        belief_id,
        projection_revision
    )
    WHERE belief_contract_version = 1;

CREATE FUNCTION engram.stamp_belief_history_recorded_at()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    recorded_clock timestamptz;
    recorded_epoch numeric;
BEGIN
    IF NEW.belief_contract_version = 1 THEN
        recorded_clock := clock_timestamp();
        recorded_epoch := extract(epoch FROM recorded_clock);
        NEW.recorded_at := recorded_clock;
        NEW.recorded_at_seconds := floor(recorded_epoch)::bigint;
        NEW.recorded_at_nanos := (
            (recorded_epoch - floor(recorded_epoch)) * 1000000000
        )::integer;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER stamp_belief_history_recorded_at
    BEFORE INSERT ON engram.belief_history
    FOR EACH ROW EXECUTE FUNCTION engram.stamp_belief_history_recorded_at();

ALTER TABLE engram.beliefs_current
    ADD CONSTRAINT beliefs_current_latest_history_fk
    FOREIGN KEY (tenant_id, site_id, latest_belief_history_id, belief_id)
    REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id
    )
    DEFERRABLE INITIALLY DEFERRED;

-- Current lineage is pinned to the exact immutable history revision it
-- materializes. Legacy relationship rows retain their v0 shape.
ALTER TABLE engram.belief_current_claims
    ADD COLUMN belief_history_id uuid,
    ADD COLUMN projection_revision bigint,
    ADD CONSTRAINT belief_current_claims_v1_contract_check CHECK (
        (
            belief_contract_version = 0
            AND belief_history_id IS NULL
            AND projection_revision IS NULL
        ) OR (
            belief_contract_version = 1
            AND belief_history_id IS NOT NULL
            AND uuid_extract_version(belief_history_id) IS NOT DISTINCT FROM 7
            AND projection_revision IS NOT NULL
            AND projection_revision BETWEEN 1 AND 9223372036854775807
        )
    ),
    ADD CONSTRAINT belief_current_claims_history_revision_fk
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    )
    DEFERRABLE INITIALLY DEFERRED;

ALTER TABLE engram.belief_history_claims
    ADD COLUMN belief_id uuid,
    ADD COLUMN projection_revision bigint,
    ADD CONSTRAINT belief_history_claims_v1_contract_check CHECK (
        (
            belief_contract_version = 0
            AND belief_id IS NULL
            AND projection_revision IS NULL
        ) OR (
            belief_contract_version = 1
            AND belief_id IS NOT NULL
            AND uuid_extract_version(belief_id) IS NOT DISTINCT FROM 7
            AND projection_revision IS NOT NULL
            AND projection_revision BETWEEN 1 AND 9223372036854775807
        )
    ),
    ADD CONSTRAINT belief_history_claims_history_revision_fk
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    )
    DEFERRABLE INITIALLY DEFERRED;

CREATE TABLE engram.belief_current_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    edge_id uuid NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_id, edge_id),
    FOREIGN KEY (tenant_id, site_id, belief_id)
        REFERENCES engram.beliefs_current (tenant_id, site_id, belief_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT belief_current_claim_edges_v1_contract_check CHECK (
        belief_contract_version = 1
        AND uuid_extract_version(edge_id) IS NOT DISTINCT FROM 7
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

CREATE TABLE engram.belief_history_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    edge_id uuid NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_history_id, edge_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ),
    CONSTRAINT belief_history_claim_edges_v1_contract_check CHECK (
        belief_contract_version = 1
        AND uuid_extract_version(edge_id) IS NOT DISTINCT FROM 7
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

-- UNKNOWN must remain explainable without pretending unresolved Claims
-- support or contradict a value. Keep that third epistemic set exact and
-- separate from the closed Claim-relation enum.
CREATE TABLE engram.belief_current_unresolved_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    claim_id uuid NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, belief_id)
        REFERENCES engram.beliefs_current (tenant_id, site_id, belief_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CONSTRAINT belief_current_unresolved_claims_v1_contract_check CHECK (
        belief_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

CREATE TABLE engram.belief_history_unresolved_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    claim_id uuid NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CONSTRAINT belief_history_unresolved_claims_v1_contract_check CHECK (
        belief_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

-- Validator results are immutable projection inputs. Exact target bytes are
-- part of the identity, so results of one validator kind can independently
-- cover many Claims or Claim pairs without collapsing onto a kind-only key.
CREATE TABLE engram.belief_history_validator_snapshots (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    validator_kind text NOT NULL,
    validation_target_bytes bytea NOT NULL,
    validation_target_sha256 bytea NOT NULL,
    validator_contract_version smallint NOT NULL,
    validator_version text NOT NULL,
    verdict text NOT NULL,
    reason_codes text[] NOT NULL,
    canonical_result_bytes bytea NOT NULL,
    canonical_result_sha256 bytea NOT NULL,
    validator_input_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        belief_history_id,
        validator_kind,
        validation_target_sha256,
        validation_target_bytes
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ),
    CONSTRAINT belief_history_validator_snapshots_v1_contract_check CHECK (
        belief_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND octet_length(validator_kind) BETWEEN 1 AND 128
        AND validator_kind = btrim(validator_kind)
        AND validator_kind COLLATE "C" ~ '^[!-~]+$'
        AND octet_length(validation_target_bytes) BETWEEN 1 AND 1024
        AND octet_length(validation_target_sha256) = 32
        AND validation_target_sha256 = public.digest(validation_target_bytes, 'sha256')
        AND validator_contract_version = 0
        AND octet_length(validator_version) BETWEEN 1 AND 256
        AND validator_version = btrim(validator_version)
        AND validator_version COLLATE "C" ~ '^[!-~]+$'
        AND verdict IN ('SUPPORT', 'CONTRADICT', 'UNKNOWN')
        AND engram.bounded_unique_ascii_tokens(reason_codes, 64, 128)
        AND octet_length(canonical_result_bytes) BETWEEN 1 AND 1048576
        AND octet_length(canonical_result_sha256) = 32
        AND canonical_result_sha256 = public.digest(canonical_result_bytes, 'sha256')
        AND octet_length(validator_input_sha256) = 32
        AND cardinality(purpose_scope) > 0
    )
);

CREATE INDEX belief_history_validator_snapshots_revision_idx
    ON engram.belief_history_validator_snapshots (
        tenant_id,
        site_id,
        belief_id,
        projection_revision
    );

-- Complete replay membership is stored relationally for every projection
-- revision. It is intentionally distinct from the normalized current-segment
-- lineage above: a valid revision can use future or otherwise unresolved
-- inputs while its supporting/contradicting/unresolved query sets remain empty.
CREATE TABLE engram.belief_history_replay_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    claim_id uuid NOT NULL,
    claim_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (
        tenant_id,
        site_id,
        claim_id,
        claim_contract_version,
        purpose_scope
    ) REFERENCES engram.claims (
        tenant_id,
        site_id,
        claim_id,
        claim_contract_version,
        purpose_scope
    ),
    CONSTRAINT belief_history_replay_claims_v1_contract_check CHECK (
        belief_contract_version = 1
        AND claim_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

CREATE INDEX belief_history_replay_claims_revision_idx
    ON engram.belief_history_replay_claims (
        tenant_id,
        site_id,
        belief_id,
        projection_revision
    );

CREATE TABLE engram.belief_history_replay_claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    edge_id uuid NOT NULL,
    claim_edge_contract_version smallint NOT NULL DEFAULT 1,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_history_id, edge_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (
        tenant_id,
        site_id,
        edge_id,
        claim_edge_contract_version,
        purpose_scope
    ) REFERENCES engram.claim_edges (
        tenant_id,
        site_id,
        edge_id,
        claim_edge_contract_version,
        purpose_scope
    ),
    CONSTRAINT belief_history_replay_claim_edges_v1_contract_check CHECK (
        belief_contract_version = 1
        AND claim_edge_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND cardinality(purpose_scope) > 0
    )
);

CREATE INDEX belief_history_replay_claim_edges_revision_idx
    ON engram.belief_history_replay_claim_edges (
        tenant_id,
        site_id,
        belief_id,
        projection_revision
    );

-- Every canonical validator binding supplied to the projector is archived,
-- including bindings that do not contribute to the current-segment lineage.
-- The exact target/result bytes and evaluation timestamp are typed columns,
-- not an opaque JSON-only core schema.
CREATE TABLE engram.belief_history_replay_validators (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    belief_contract_version smallint NOT NULL DEFAULT 1,
    validator_kind text NOT NULL,
    validation_target_bytes bytea NOT NULL,
    validation_target_sha256 bytea NOT NULL,
    validation_target_kind text NOT NULL,
    target_claim_id uuid NOT NULL,
    second_target_claim_id uuid,
    relation_edge_id uuid,
    evaluated_at_seconds bigint NOT NULL,
    evaluated_at_nanos integer NOT NULL,
    validator_contract_version smallint NOT NULL,
    validator_version text NOT NULL,
    verdict text NOT NULL,
    reason_codes text[] NOT NULL,
    canonical_result_bytes bytea NOT NULL,
    canonical_result_sha256 bytea NOT NULL,
    validator_input_sha256 bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        belief_history_id,
        validator_kind,
        validation_target_sha256,
        validation_target_bytes,
        evaluated_at_seconds,
        evaluated_at_nanos
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision,
        belief_contract_version,
        purpose_scope
    ) DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        target_claim_id
    ) REFERENCES engram.belief_history_replay_claims (
        tenant_id,
        site_id,
        belief_history_id,
        claim_id
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        second_target_claim_id
    ) REFERENCES engram.belief_history_replay_claims (
        tenant_id,
        site_id,
        belief_history_id,
        claim_id
    ),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        relation_edge_id
    ) REFERENCES engram.belief_history_replay_claim_edges (
        tenant_id,
        site_id,
        belief_history_id,
        edge_id
    ),
    CONSTRAINT belief_history_replay_validators_v1_contract_check CHECK (
        belief_contract_version = 1
        AND projection_revision BETWEEN 1 AND 9223372036854775807
        AND octet_length(validator_kind) BETWEEN 1 AND 128
        AND validator_kind = btrim(validator_kind)
        AND validator_kind COLLATE "C" ~ '^[!-~]+$'
        AND octet_length(validation_target_bytes) BETWEEN 1 AND 1024
        AND octet_length(validation_target_sha256) = 32
        AND validation_target_sha256 = public.digest(validation_target_bytes, 'sha256')
        AND (
            (
                validator_kind IN (
                    'SCHEMA',
                    'SIGNATURE',
                    'SOURCE_REGISTRATION',
                    'EXPIRY'
                )
                AND validation_target_kind = 'CLAIM'
                AND second_target_claim_id IS NULL
                AND relation_edge_id IS NULL
            ) OR (
                validator_kind = 'EXACT_CONTRADICTION'
                AND validation_target_kind = 'CLAIM_PAIR'
                AND second_target_claim_id IS NOT NULL
                AND target_claim_id < second_target_claim_id
                AND relation_edge_id IS NOT NULL
            ) OR (
                validator_kind = 'SIMPLE_TEMPORAL'
                AND validation_target_kind = 'CLAIM_PAIR'
                AND second_target_claim_id IS NOT NULL
                AND target_claim_id < second_target_claim_id
            )
        )
        AND evaluated_at_seconds BETWEEN -62135596800 AND 253402300799
        AND evaluated_at_nanos BETWEEN 0 AND 999999999
        AND validator_contract_version = 0
        AND octet_length(validator_version) BETWEEN 1 AND 256
        AND validator_version = btrim(validator_version)
        AND validator_version COLLATE "C" ~ '^[!-~]+$'
        AND verdict IN ('SUPPORT', 'CONTRADICT', 'UNKNOWN')
        AND engram.bounded_unique_ascii_tokens(reason_codes, 64, 128)
        AND octet_length(canonical_result_bytes) BETWEEN 1 AND 1048576
        AND octet_length(canonical_result_sha256) = 32
        AND canonical_result_sha256 = public.digest(canonical_result_bytes, 'sha256')
        AND octet_length(validator_input_sha256) = 32
        AND cardinality(purpose_scope) > 0
    )
);

CREATE INDEX belief_history_replay_validators_revision_idx
    ON engram.belief_history_replay_validators (
        tenant_id,
        site_id,
        belief_id,
        projection_revision
    );

-- The normalized current-segment lineage predates the exact replay foreign
-- keys above. Retain its invoker-context source guard and fail closed before
-- accepting a lineage row whose canonical source is unavailable through RLS.
CREATE FUNCTION engram.require_belief_lineage_source_v1()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
DECLARE
    lineage_parent_visible boolean := TRUE;
BEGIN
    IF TG_TABLE_NAME = 'belief_current_claims' THEN
        SELECT EXISTS (
            SELECT 1
            FROM engram.beliefs_current AS parent_belief
            WHERE parent_belief.tenant_id = NEW.tenant_id
              AND parent_belief.site_id = NEW.site_id
              AND parent_belief.belief_id = NEW.belief_id
              AND parent_belief.belief_contract_version = NEW.belief_contract_version
        ) INTO lineage_parent_visible;
    ELSIF TG_TABLE_NAME = 'belief_history_claims' THEN
        SELECT EXISTS (
            SELECT 1
            FROM engram.belief_history AS parent_history
            WHERE parent_history.tenant_id = NEW.tenant_id
              AND parent_history.site_id = NEW.site_id
              AND parent_history.belief_history_id = NEW.belief_history_id
              AND parent_history.belief_contract_version = NEW.belief_contract_version
        ) INTO lineage_parent_visible;
    END IF;

    IF NOT lineage_parent_visible THEN
        RAISE EXCEPTION 'Belief lineage parent is unavailable'
            USING ERRCODE = '23503';
    END IF;

    IF TG_TABLE_NAME IN (
        'belief_current_claims',
        'belief_history_claims',
        'belief_current_unresolved_claims',
        'belief_history_unresolved_claims'
    ) THEN
        IF NEW.belief_contract_version = 1
           AND NOT EXISTS (
               SELECT 1
               FROM engram.claims AS source_claim
               WHERE source_claim.tenant_id = NEW.tenant_id
                 AND source_claim.site_id = NEW.site_id
                 AND source_claim.claim_id = NEW.claim_id
                 AND source_claim.claim_contract_version = 1
           ) THEN
            RAISE EXCEPTION 'v1 Belief lineage requires a canonical v1 Claim'
                USING ERRCODE = '23503';
        END IF;
    ELSIF TG_TABLE_NAME IN (
        'belief_current_claim_edges',
        'belief_history_claim_edges'
    ) THEN
        IF NOT EXISTS (
            SELECT 1
            FROM engram.claim_edges AS source_edge
            WHERE source_edge.tenant_id = NEW.tenant_id
              AND source_edge.site_id = NEW.site_id
              AND source_edge.edge_id = NEW.edge_id
              AND source_edge.claim_edge_contract_version = 1
        ) THEN
            RAISE EXCEPTION 'v1 Belief lineage requires a canonical v1 Claim edge'
                USING ERRCODE = '23503';
        END IF;
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER require_belief_current_claim_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_current_claims
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();
CREATE TRIGGER require_belief_history_claim_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_history_claims
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();
CREATE TRIGGER require_belief_current_unresolved_claim_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_current_unresolved_claims
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();
CREATE TRIGGER require_belief_history_unresolved_claim_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_history_unresolved_claims
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();
CREATE TRIGGER require_belief_current_edge_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_current_claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();
CREATE TRIGGER require_belief_history_edge_source_v1
    BEFORE INSERT OR UPDATE ON engram.belief_history_claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.require_belief_lineage_source_v1();

-- Reconcile at commit so callers may insert history, lineage, and current rows
-- in any transaction-local order. Current-segment lineage counts intentionally
-- accept zero, while every replayable Belief revision names at least one input
-- Claim in its complete replay manifest.
CREATE FUNCTION engram.verify_belief_projection_revision()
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
                    OR source_claim.value_kind
                        IS DISTINCT FROM 'ENTITY'::engram.claim_value_kind
                    OR source_claim.unit IS NOT NULL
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

CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT OR UPDATE OR DELETE ON engram.beliefs_current
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT OR UPDATE OR DELETE ON engram.belief_current_claims
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_claims
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT OR UPDATE OR DELETE ON engram.belief_current_unresolved_claims
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_unresolved_claims
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT OR UPDATE OR DELETE ON engram.belief_current_claim_edges
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_claim_edges
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_validator_snapshots
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_replay_claims
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_replay_claim_edges
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();
CREATE CONSTRAINT TRIGGER verify_belief_projection_revision
    AFTER INSERT ON engram.belief_history_replay_validators
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION engram.verify_belief_projection_revision();

CREATE FUNCTION engram.reject_v1_belief_current_delete()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF OLD.belief_contract_version = 1 THEN
        RAISE EXCEPTION 'v1 current Beliefs are superseded, never deleted'
            USING ERRCODE = '55000';
    END IF;
    RETURN OLD;
END
$function$;

CREATE TRIGGER reject_v1_belief_current_delete
    BEFORE DELETE ON engram.beliefs_current
    FOR EACH ROW EXECUTE FUNCTION engram.reject_v1_belief_current_delete();

-- A v1 stable key binds the complete Scope projection. The existing table
-- identity guard protects tenant/site/subject/predicate/belief_id; this guard
-- additionally prevents a v1 key from being detached from the Scope and RLS
-- projections that produced it. Legacy v0 rows retain their historical
-- update behavior, but no row may change contract versions.
CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite()
RETURNS trigger
LANGUAGE plpgsql
SET search_path = pg_catalog
AS $function$
BEGIN
    IF OLD.belief_contract_version IS DISTINCT FROM NEW.belief_contract_version THEN
        RAISE EXCEPTION 'Belief contract version is immutable'
            USING ERRCODE = '55000';
    END IF;

    -- An unchanged output is handled before persistence. Every application
    -- update therefore represents a new immutable history revision and must
    -- move the current projection strictly forward.
    IF current_user = 'engram_app'
       AND OLD.belief_contract_version = 1
       AND NEW.projection_revision <= OLD.projection_revision THEN
        RAISE EXCEPTION 'v1 current Belief revision must advance'
            USING ERRCODE = '55000';
    END IF;

    -- Changed inputs may be reprojected at the same evaluation instant, but a
    -- current v1 Belief must never move its authoritative world-time target
    -- backwards.
    IF current_user = 'engram_app'
       AND OLD.belief_contract_version = 1
       AND (NEW.evaluated_at_seconds, NEW.evaluated_at_nanos)
            < (OLD.evaluated_at_seconds, OLD.evaluated_at_nanos) THEN
        RAISE EXCEPTION 'v1 current Belief evaluation time cannot regress'
            USING ERRCODE = '55000';
    END IF;

    IF OLD.belief_contract_version = 1
       AND (
            OLD.stable_belief_key_bytes IS DISTINCT FROM NEW.stable_belief_key_bytes
            OR OLD.stable_belief_key_sha256 IS DISTINCT FROM NEW.stable_belief_key_sha256
            OR OLD.organization_scope_id IS DISTINCT FROM NEW.organization_scope_id
            OR OLD.household_scope_id IS DISTINCT FROM NEW.household_scope_id
            OR OLD.user_scope_id IS DISTINCT FROM NEW.user_scope_id
            OR OLD.robot_scope_id IS DISTINCT FROM NEW.robot_scope_id
            OR OLD.task_scope_id IS DISTINCT FROM NEW.task_scope_id
            OR OLD.purpose_scope IS DISTINCT FROM NEW.purpose_scope
            OR OLD.visibility_groups IS DISTINCT FROM NEW.visibility_groups
            OR OLD.projection_profile IS DISTINCT FROM NEW.projection_profile
            OR OLD.scope_time IS DISTINCT FROM NEW.scope_time
            OR OLD.scope_valid_from_seconds IS DISTINCT FROM NEW.scope_valid_from_seconds
            OR OLD.scope_valid_from_nanos IS DISTINCT FROM NEW.scope_valid_from_nanos
            OR OLD.scope_valid_until_seconds IS DISTINCT FROM NEW.scope_valid_until_seconds
            OR OLD.scope_valid_until_nanos IS DISTINCT FROM NEW.scope_valid_until_nanos
            OR OLD.privacy_class IS DISTINCT FROM NEW.privacy_class
       ) THEN
        RAISE EXCEPTION 'v1 Belief key and Scope projections are immutable'
            USING ERRCODE = '55000';
    END IF;

    RETURN NEW;
END
$function$;

CREATE TRIGGER reject_v1_belief_key_projection_rewrite
    BEFORE UPDATE ON engram.beliefs_current
    FOR EACH ROW EXECUTE FUNCTION engram.reject_v1_belief_key_projection_rewrite();

-- The outbox is emitted by the same transaction that inserts immutable
-- history. Applications can consume it but cannot manufacture queue entries.
CREATE TABLE engram.belief_projection_outbox (
    outbox_sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    projection_revision bigint NOT NULL,
    projection_output_sha256 bytea NOT NULL,
    enqueued_at timestamptz NOT NULL,
    enqueued_at_seconds bigint NOT NULL,
    enqueued_at_nanos integer NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, belief_history_id),
    FOREIGN KEY (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ) REFERENCES engram.belief_history (
        tenant_id,
        site_id,
        belief_history_id,
        belief_id,
        projection_revision
    ),
    CHECK (projection_revision BETWEEN 1 AND 9223372036854775807),
    CHECK (octet_length(projection_output_sha256) = 32),
    CHECK (enqueued_at_seconds BETWEEN -62135596800 AND 253402300799),
    CHECK (enqueued_at_nanos BETWEEN 0 AND 999999999),
    CHECK (
        enqueued_at = engram.protobuf_timestamp_projection(
            enqueued_at_seconds,
            enqueued_at_nanos
        )
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX belief_projection_outbox_scope_sequence_idx
    ON engram.belief_projection_outbox (
        tenant_id,
        site_id,
        outbox_sequence
    );

CREATE FUNCTION engram.enqueue_belief_projection_outbox()
RETURNS trigger
LANGUAGE plpgsql
SECURITY DEFINER
SET search_path = pg_catalog
AS $function$
DECLARE
    enqueued_clock timestamptz;
    enqueued_epoch numeric;
BEGIN
    IF NEW.belief_contract_version = 1 THEN
        enqueued_clock := clock_timestamp();
        enqueued_epoch := extract(epoch FROM enqueued_clock);
        INSERT INTO engram.belief_projection_outbox (
            tenant_id,
            site_id,
            belief_id,
            belief_history_id,
            projection_revision,
            projection_output_sha256,
            enqueued_at,
            enqueued_at_seconds,
            enqueued_at_nanos,
            purpose_scope
        ) VALUES (
            NEW.tenant_id,
            NEW.site_id,
            NEW.belief_id,
            NEW.belief_history_id,
            NEW.projection_revision,
            NEW.projection_output_sha256,
            enqueued_clock,
            floor(enqueued_epoch)::bigint,
            ((enqueued_epoch - floor(enqueued_epoch)) * 1000000000)::integer,
            NEW.purpose_scope
        );
    END IF;
    RETURN NEW;
END
$function$;

CREATE TRIGGER enqueue_belief_projection_outbox
    AFTER INSERT ON engram.belief_history
    FOR EACH ROW EXECUTE FUNCTION engram.enqueue_belief_projection_outbox();

ALTER TABLE engram.belief_current_claim_edges ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_current_claim_edges FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_claim_edges ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_claim_edges FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_current_unresolved_claims ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_current_unresolved_claims FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_unresolved_claims ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_unresolved_claims FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_validator_snapshots ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_validator_snapshots FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_claims ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_claims FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_claim_edges ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_claim_edges FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_validators ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_history_replay_validators FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_projection_outbox ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.belief_projection_outbox FORCE ROW LEVEL SECURITY;

DO $lineage_rls$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'belief_current_claim_edges',
        'belief_history_claim_edges',
        'belief_current_unresolved_claims',
        'belief_history_unresolved_claims',
        'belief_history_validator_snapshots',
        'belief_history_replay_claims',
        'belief_history_replay_claim_edges',
        'belief_history_replay_validators'
    ]
    LOOP
        EXECUTE format(
            'CREATE POLICY engram_context_guard ON engram.%1$I '
            'AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly '
            'USING (engram.context_matches(tenant_id, site_id, purpose_scope)) '
            'WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope))',
            table_name
        );
        EXECUTE format(
            'CREATE POLICY engram_app_operation ON engram.%1$I '
            'AS PERMISSIVE FOR ALL TO engram_app '
            'USING (true) WITH CHECK (true)',
            table_name
        );
        EXECUTE format(
            'CREATE POLICY engram_readonly_operation ON engram.%1$I '
            'AS PERMISSIVE FOR SELECT TO engram_readonly USING (true)',
            table_name
        );
    END LOOP;
END
$lineage_rls$;

CREATE POLICY engram_context_guard
    ON engram.belief_projection_outbox
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation
    ON engram.belief_projection_outbox
    AS PERMISSIVE FOR SELECT TO engram_app
    USING (true);
CREATE POLICY engram_readonly_operation
    ON engram.belief_projection_outbox
    AS PERMISSIVE FOR SELECT TO engram_readonly
    USING (true);
CREATE POLICY engram_owner_trigger_insert
    ON engram.belief_projection_outbox
    AS PERMISSIVE FOR INSERT TO engram_owner
    WITH CHECK (true);

DO $append_only_guards$
DECLARE
    table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY[
        'belief_history_claim_edges',
        'belief_history_unresolved_claims',
        'belief_history_validator_snapshots',
        'belief_history_replay_claims',
        'belief_history_replay_claim_edges',
        'belief_history_replay_validators',
        'belief_projection_outbox'
    ]
    LOOP
        EXECUTE format(
            'CREATE TRIGGER reject_immutable_mutation '
            'BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()',
            table_name
        );
    END LOOP;
END
$append_only_guards$;

REVOKE ALL ON engram.belief_current_claim_edges FROM PUBLIC;
REVOKE ALL ON engram.belief_history_claim_edges FROM PUBLIC;
REVOKE ALL ON engram.belief_current_unresolved_claims FROM PUBLIC;
REVOKE ALL ON engram.belief_history_unresolved_claims FROM PUBLIC;
REVOKE ALL ON engram.belief_history_validator_snapshots FROM PUBLIC;
REVOKE ALL ON engram.belief_history_replay_claims FROM PUBLIC;
REVOKE ALL ON engram.belief_history_replay_claim_edges FROM PUBLIC;
REVOKE ALL ON engram.belief_history_replay_validators FROM PUBLIC;
REVOKE ALL ON engram.belief_projection_outbox FROM PUBLIC;
REVOKE ALL ON SEQUENCE
    engram.belief_projection_outbox_outbox_sequence_seq
    FROM PUBLIC, engram_app, engram_readonly;
REVOKE SELECT, UPDATE ON SEQUENCE
    engram.belief_projection_outbox_outbox_sequence_seq
    FROM engram_owner;

REVOKE ALL ON FUNCTION engram.stamp_belief_history_recorded_at() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.require_belief_lineage_source_v1() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.verify_belief_projection_revision() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.reject_v1_belief_current_delete() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.reject_v1_belief_key_projection_rewrite() FROM PUBLIC;
REVOKE ALL ON FUNCTION engram.enqueue_belief_projection_outbox() FROM PUBLIC;

GRANT SELECT, INSERT, DELETE ON engram.belief_current_claim_edges TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_claim_edges TO engram_app;
GRANT SELECT, INSERT, DELETE ON engram.belief_current_unresolved_claims TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_unresolved_claims TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_validator_snapshots TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_replay_claims TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_replay_claim_edges TO engram_app;
GRANT SELECT, INSERT ON engram.belief_history_replay_validators TO engram_app;
GRANT SELECT ON engram.belief_projection_outbox TO engram_app;
GRANT SELECT ON engram.belief_current_claim_edges TO engram_readonly;
GRANT SELECT ON engram.belief_history_claim_edges TO engram_readonly;
GRANT SELECT ON engram.belief_current_unresolved_claims TO engram_readonly;
GRANT SELECT ON engram.belief_history_unresolved_claims TO engram_readonly;
GRANT SELECT ON engram.belief_history_validator_snapshots TO engram_readonly;
GRANT SELECT ON engram.belief_history_replay_claims TO engram_readonly;
GRANT SELECT ON engram.belief_history_replay_claim_edges TO engram_readonly;
GRANT SELECT ON engram.belief_history_replay_validators TO engram_readonly;
GRANT SELECT ON engram.belief_projection_outbox TO engram_readonly;

GRANT UPDATE (
    selected_value_protobuf,
    selected_value_sha256,
    alternative_value_protobufs,
    alternative_value_sha256s,
    canonical_v1_bytes,
    canonical_v1_sha256,
    projection_input_sha256,
    projection_output_sha256,
    projection_revision,
    latest_belief_history_id,
    projection_artifact_name,
    projection_artifact_sha256,
    adjudicator_artifact_name,
    adjudicator_artifact_sha256,
    valid_from_seconds,
    valid_from_nanos,
    valid_until_seconds,
    valid_until_nanos,
    scope_valid_from_seconds,
    scope_valid_from_nanos,
    scope_valid_until_seconds,
    scope_valid_until_nanos,
    evaluated_at_seconds,
    evaluated_at_nanos,
    computed_at_seconds,
    computed_at_nanos,
    expected_supporting_claim_count,
    expected_contradicting_claim_count,
    expected_unresolved_claim_count,
    expected_claim_edge_count,
    expected_validator_snapshot_count,
    lineage_manifest_sha256,
    visibility_groups
) ON engram.beliefs_current TO engram_app;
