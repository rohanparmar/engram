\set ON_ERROR_STOP on

CREATE FUNCTION pg_temp.assert_true(condition boolean, message text)
RETURNS void
LANGUAGE plpgsql
AS $function$
BEGIN
    IF condition IS DISTINCT FROM true THEN
        RAISE EXCEPTION 'assertion failed: %', message;
    END IF;
END
$function$;

CREATE FUNCTION pg_temp.expect_error(expected_state text, statement text)
RETURNS void
LANGUAGE plpgsql
AS $function$
BEGIN
    BEGIN
        EXECUTE statement;
        RAISE EXCEPTION 'statement unexpectedly succeeded: %', statement;
    EXCEPTION
        WHEN OTHERS THEN
            IF SQLSTATE <> expected_state THEN
                RAISE EXCEPTION 'expected SQLSTATE %, got % for %: %',
                    expected_state,
                    SQLSTATE,
                    statement,
                    SQLERRM;
            END IF;
    END;
END
$function$;

SELECT pg_temp.assert_true(
    (
        SELECT count(*) = 4
           AND bool_and(
               NOT rolcanlogin
               AND NOT rolsuper
               AND NOT rolinherit
               AND NOT rolcreatedb
               AND NOT rolcreaterole
               AND NOT rolreplication
               AND NOT rolbypassrls
           )
        FROM pg_roles
        WHERE rolname IN (
            'engram_owner', 'engram_app', 'engram_readonly', 'engram_consent_receiver'
        )
    ),
    'required roles must exist with least-privilege attributes'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM pg_auth_members AS membership
        JOIN pg_roles AS granted_role ON granted_role.oid = membership.roleid
        JOIN pg_roles AS member_role ON member_role.oid = membership.member
        WHERE granted_role.rolname IN (
                  'engram_owner',
                  'engram_app',
                  'engram_readonly',
                  'engram_consent_receiver'
              )
           OR member_role.rolname IN (
                  'engram_owner',
                  'engram_app',
                  'engram_readonly',
                  'engram_consent_receiver'
              )
    ),
    'capability roles must not participate in any unreviewed role membership'
);

WITH expected_columns (table_name, column_name, type_name) AS (
    VALUES
        ('events', 'source_sequence', 'numeric(20,0)'),
        ('events', 'clock_uncertainty_ms', 'bigint'),
        ('events', 'hlc_physical_ms', 'bigint'),
        ('events', 'hlc_logical', 'bigint'),
        ('events', 'hlc_node_id', 'bytea'),
        ('events', 'hlc_source_clock_uncertainty_ms', 'bigint'),
        ('events', 'schema_version', 'text'),
        ('event_admission_records', 'observed_at_seconds', 'bigint'),
        ('event_admission_records', 'observed_at_nanos', 'integer'),
        ('event_admission_records', 'recorded_at_seconds', 'bigint'),
        ('event_admission_records', 'recorded_at_nanos', 'integer'),
        ('event_admission_records', 'policy_epoch', 'numeric(20,0)'),
        ('event_projection_outbox', 'outbox_sequence', 'bigint'),
        ('event_quarantine', 'quarantine_id', 'uuid'),
        ('event_quarantine', 'claimed_source_actor_id', 'uuid'),
        ('event_quarantine', 'claimed_privacy_class', 'engram.privacy_class'),
        ('event_quarantine', 'claimed_retention_class', 'engram.retention_class'),
        ('event_quarantine', 'admission_scope', 'text'),
        ('site_event_local_policy', 'policy_epoch', 'numeric(20,0)'),
        ('hub_sync_heads', 'active_session_epoch', 'numeric(20,0)'),
        ('hub_sync_sessions', 'session_epoch', 'numeric(20,0)'),
        ('hub_sync_checkpoints', 'created_by_session_epoch', 'numeric(20,0)'),
        ('hub_sync_operations', 'applied_session_epoch', 'numeric(20,0)'),
        ('hub_sync_event_results', 'source_sequence', 'numeric(20,0)'),
        ('evidence_objects', 'byte_size', 'numeric(20,0)'),
        ('evidence_objects', 'key_reference', 'bytea'),
        ('evidence_segments', 'start_time', 'timestamp with time zone'),
        ('evidence_segments', 'end_time', 'timestamp with time zone'),
        ('evidence_segments', 'frame_start', 'numeric(20,0)'),
        ('evidence_segments', 'frame_end', 'numeric(20,0)'),
        ('evidence_segments', 'transcript_span', 'text'),
        ('mcap_catalogs', 'file_bytes', 'numeric(20,0)'),
        ('mcap_catalogs', 'content_sha256', 'bytea'),
        ('mcap_catalogs', 'catalog_sha256', 'bytea'),
        ('mcap_catalogs', 'locator_kind', 'text'),
        ('mcap_catalogs', 'local_root_id', 'text'),
        ('mcap_catalogs', 'relative_path', 'text'),
        ('mcap_catalogs', 'endpoint_origin', 'text'),
        ('mcap_catalogs', 'bucket', 'text'),
        ('mcap_catalogs', 'object_key', 'text'),
        ('mcap_catalogs', 'schema_count', 'numeric(20,0)'),
        ('mcap_catalogs', 'channel_count', 'numeric(20,0)'),
        ('mcap_catalogs', 'message_count', 'numeric(20,0)'),
        ('mcap_catalogs', 'metadata_count', 'numeric(20,0)'),
        ('mcap_schemas', 'record_ordinal', 'numeric(20,0)'),
        ('mcap_schemas', 'data_bytes', 'numeric(20,0)'),
        ('mcap_channels', 'record_ordinal', 'numeric(20,0)'),
        ('mcap_messages', 'message_ordinal', 'numeric(20,0)'),
        ('mcap_messages', 'record_ordinal', 'numeric(20,0)'),
        ('mcap_messages', 'channel_message_ordinal', 'numeric(20,0)'),
        ('mcap_messages', 'log_time_ns', 'numeric(20,0)'),
        ('mcap_messages', 'publish_time_ns', 'numeric(20,0)'),
        ('mcap_messages', 'data_bytes', 'numeric(20,0)'),
        ('mcap_metadata_records', 'record_ordinal', 'numeric(20,0)'),
        ('event_mcap_evidence_references', 'reference_ordinal', 'integer'),
        ('event_mcap_evidence_references', 'time_start_ns', 'numeric(20,0)'),
        ('event_mcap_evidence_references', 'time_end_exclusive_ns', 'numeric(20,0)'),
        ('event_mcap_evidence_references', 'frame_start', 'numeric(20,0)'),
        ('event_mcap_evidence_references', 'frame_end_exclusive', 'numeric(20,0)'),
        ('entities', 'merge_target_entity_id', 'uuid'),
        ('entities', 'current_merge_id', 'uuid'),
        ('identity_hypotheses', 'hypothesis_id', 'uuid'),
        ('identity_hypotheses', 'probability_tolerance', 'double precision'),
        ('identity_hypotheses', 'automatic_merge_threshold', 'double precision'),
        ('identity_hypotheses', 'automatic_merge_tolerance', 'double precision'),
        ('identity_hypotheses', 'expected_candidate_count', 'integer'),
        ('identity_hypotheses', 'expected_evidence_segment_count', 'integer'),
        ('identity_hypothesis_candidates', 'candidate_id', 'uuid'),
        ('entity_merges', 'merge_id', 'uuid'),
        ('entity_merges', 'expected_source_count', 'integer'),
        ('entity_merges', 'expected_evidence_segment_count', 'integer'),
        ('entity_merges', 'expected_affected_claim_count', 'integer'),
        ('entity_merge_sources', 'prior_status', 'engram.entity_status'),
        ('entity_splits', 'split_id', 'uuid'),
        ('entity_splits', 'expected_target_count', 'integer'),
        ('entity_splits', 'expected_evidence_segment_count', 'integer'),
        ('entity_splits', 'expected_affected_claim_count', 'integer'),
        ('beliefs_current', 'independent_evidence_count', 'bigint'),
        ('belief_history', 'belief_history_id', 'uuid'),
        ('belief_history', 'belief_id', 'uuid'),
        ('belief_history_claims', 'belief_history_id', 'uuid'),
        ('action_proposal_beliefs', 'belief_history_id', 'uuid'),
        ('authorization_decisions', 'policy_result', 'engram.evaluation_result_kind'),
        ('authorization_decisions', 'authority_result', 'engram.evaluation_result_kind'),
        ('authorization_decisions', 'memtrust_result', 'engram.evaluation_result_kind'),
        ('authorization_decisions', 'final_decision', 'engram.decision_kind'),
        ('authorization_decisions', 'risk_group', 'engram.risk_group_kind'),
        ('authorization_decisions', 'authority_epoch', 'numeric(20,0)'),
        ('action_outcomes', 'robot_telemetry_evidence_segment_id', 'uuid'),
        ('action_outcome_evidence', 'evidence_segment_id', 'uuid'),
        ('procedures', 'version', 'text'),
        ('procedure_demonstrations', 'procedure_version', 'text'),
        ('procedure_demonstrations', 'evidence_segment_id', 'uuid'),
        ('procedure_source_outcomes', 'procedure_version', 'text'),
        ('commitments', 'priority', 'bigint'),
        ('audit_events', 'audit_event_id', 'uuid')
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected_columns AS expected
        LEFT JOIN pg_class AS relation
          ON relation.relname = expected.table_name
        LEFT JOIN pg_namespace AS namespace
          ON namespace.oid = relation.relnamespace
         AND namespace.nspname = 'engram'
        LEFT JOIN pg_attribute AS attribute
          ON attribute.attrelid = relation.oid
         AND attribute.attname = expected.column_name
         AND attribute.attnum > 0
         AND NOT attribute.attisdropped
        WHERE attribute.attrelid IS NULL
           OR format_type(attribute.atttypid, attribute.atttypmod)
              <> expected.type_name
    ),
    'EMP integer and identifier domains must remain exact in the relational projection'
);
SELECT pg_temp.assert_true(
    (
        SELECT count(*) = 6 AND bool_and(column_default = 'uuidv7()')
        FROM information_schema.columns
        WHERE table_schema = 'engram'
          AND (table_name, column_name) IN (
              ('belief_history', 'belief_history_id'),
              ('audit_events', 'audit_event_id'),
              ('identity_hypotheses', 'hypothesis_id'),
              ('identity_hypothesis_candidates', 'candidate_id'),
              ('entity_merges', 'merge_id'),
              ('entity_splits', 'split_id')
          )
    ),
    'generated durable history and audit identifiers must use UUIDv7'
);
SELECT pg_temp.assert_true(
    engram.emp_time_interval(
        tstzrange('2026-08-04 UTC', '2026-08-05 UTC', '[)')
    )
    AND engram.emp_time_interval(
        tstzrange('2026-08-04 UTC', NULL, '[)')
    )
    AND NOT engram.emp_time_interval(
        tstzrange(NULL, '2026-08-05 UTC', '()')
    )
    AND NOT engram.emp_time_interval(
        tstzrange('2026-08-04 UTC', '2026-08-05 UTC', '[]')
    )
    AND NOT engram.emp_time_interval(
        tstzrange('-infinity', '2026-08-05 UTC', '[)')
    )
    AND NOT engram.emp_time_interval(
        tstzrange('2026-08-04 UTC', 'infinity', '[)')
    ),
    'EMP TimeInterval projection must accept only finite [start,end) or finite [start,)'
);
WITH expected (table_name, column_name) AS (
    VALUES
        ('entity_aliases', 'valid_time'),
        ('claims', 'valid_time'),
        ('claims', 'scope_time'),
        ('beliefs_current', 'valid_time'),
        ('beliefs_current', 'scope_time')
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected
        WHERE NOT EXISTS (
            SELECT 1
            FROM pg_constraint AS constraint_record
            JOIN pg_class AS relation
              ON relation.oid = constraint_record.conrelid
            JOIN pg_namespace AS namespace
              ON namespace.oid = relation.relnamespace
            WHERE namespace.nspname = 'engram'
              AND relation.relname = expected.table_name
              AND constraint_record.contype = 'c'
              AND pg_get_constraintdef(constraint_record.oid)
                  LIKE '%' || 'emp_time_interval(' || expected.column_name || ')' || '%'
        )
    ),
    'every EMP TimeInterval projection column must use the shared interval check'
);

SELECT pg_temp.assert_true(
    NOT has_table_privilege('engram_app', 'engram.tenants', 'SELECT')
    AND NOT has_table_privilege('engram_readonly', 'engram.tenants', 'SELECT'),
    'unscoped tenants table must be withheld from runtime roles'
);
SELECT pg_temp.assert_true(
    has_table_privilege('engram_app', 'engram.events', 'INSERT')
    AND NOT has_table_privilege('engram_app', 'engram.events', 'UPDATE')
    AND NOT has_table_privilege('engram_app', 'engram.events', 'DELETE')
    AND NOT has_table_privilege('engram_app', 'engram.events', 'TRUNCATE')
    AND has_table_privilege('engram_app', 'engram.claims', 'INSERT')
    AND NOT has_table_privilege('engram_app', 'engram.claims', 'UPDATE')
    AND NOT has_table_privilege('engram_app', 'engram.claims', 'DELETE')
    AND NOT has_table_privilege('engram_app', 'engram.claims', 'TRUNCATE'),
    'events and claims must be insert-only for engram_app'
);
SELECT pg_temp.assert_true(
    has_column_privilege('engram_app', 'engram.entities', 'display_name', 'UPDATE')
    AND has_column_privilege(
        'engram_app',
        'engram.entities',
        'merge_target_entity_id',
        'UPDATE'
    )
    AND has_column_privilege(
        'engram_app',
        'engram.entities',
        'current_merge_id',
        'UPDATE'
    )
    AND NOT has_column_privilege('engram_app', 'engram.entities', 'entity_id', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.entities', 'tenant_id', 'UPDATE')
    AND has_column_privilege('engram_app', 'engram.beliefs_current', 'probability', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.beliefs_current', 'belief_id', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.beliefs_current', 'subject_entity_id', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.action_outcomes', 'status', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.action_outcomes', 'decision_id', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.action_outcomes', 'action_proposal_id', 'UPDATE')
    AND has_column_privilege('engram_app', 'engram.commitments', 'status', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.commitments', 'created_event_id', 'UPDATE')
    AND NOT has_column_privilege('engram_app', 'engram.commitments', 'requested_effect', 'UPDATE')
    AND NOT has_table_privilege('engram_app', 'engram.entities', 'DELETE')
    AND NOT has_table_privilege('engram_app', 'engram.belief_current_claims', 'UPDATE'),
    'mutable projections need narrow updates while durable identity and lineage stay immutable'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM pg_class AS relation
        JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
        WHERE namespace.nspname = 'engram'
          AND relation.relkind IN ('r', 'p')
          AND (
              has_table_privilege('engram_app', relation.oid, 'TRUNCATE')
              OR has_table_privilege('engram_app', relation.oid, 'REFERENCES')
              OR has_table_privilege('engram_readonly', relation.oid, 'INSERT')
              OR has_table_privilege('engram_readonly', relation.oid, 'UPDATE')
              OR has_table_privilege('engram_readonly', relation.oid, 'DELETE')
              OR has_table_privilege('engram_readonly', relation.oid, 'TRUNCATE')
              OR has_table_privilege('engram_readonly', relation.oid, 'REFERENCES')
          )
    ),
    'runtime roles must have no REFERENCES/TRUNCATE and readonly must have no DML'
);
SELECT pg_temp.assert_true(
    NOT has_schema_privilege('engram_app', 'engram', 'CREATE')
    AND NOT has_schema_privilege('engram_app', 'public', 'CREATE')
    AND NOT has_schema_privilege('engram_readonly', 'engram', 'CREATE')
    AND NOT has_schema_privilege('engram_readonly', 'public', 'CREATE'),
    'runtime roles must not create objects in product or public schemas'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM pg_class AS relation
        CROSS JOIN LATERAL aclexplode(
            COALESCE(relation.relacl, acldefault('r', relation.relowner))
        ) AS access
        JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
        WHERE namespace.nspname IN ('engram', 'engram_meta')
          AND access.grantee = 0
    ),
    'PUBLIC must have no table privileges in Engram schemas'
);

CREATE TEMP TABLE expected_scoped_tables (
    table_name text PRIMARY KEY,
    receiver_only boolean NOT NULL DEFAULT false
);
INSERT INTO expected_scoped_tables (table_name, receiver_only) VALUES
    ('homewalk_consent_enrollments', true),
    ('homewalk_consent_heads', true),
    ('homewalk_consent_manifest_bindings', true),
    ('homewalk_consent_sources', true),
    ('homewalk_consent_deletion_outbox', true),
    ('homewalk_consent_read_requests', true);
INSERT INTO expected_scoped_tables (table_name) VALUES
    ('swarm_missions'),
    ('swarm_tasks'),
    ('swarm_robots'),
    ('swarm_resources'),
    ('swarm_mission_history'),
    ('swarm_operations'),
    ('swarm_execution_profiles'),
    ('swarm_execution_requests'),
    ('swarm_command_outbox'),
    ('swarm_execution_reports'),
    ('swarm_observations'),
    ('swarm_execution_verifications'),
    ('swarm_execution_policies'),
    ('homewalk_capability_grants'),
    ('homewalk_capability_revocations'),
    ('homewalk_source_admissions'),
    ('homewalk_imports'),
    ('homewalk_import_keys'),
    ('homewalk_import_receipts'),
    ('homewalk_model_registrar_profiles'),
    ('homewalk_model_bindings'),
    ('homewalk_external_identities'),
    ('homewalk_identity_reviews'),
    ('homewalk_identity_evidence'),
    ('homewalk_image_teachings'),
    ('homewalk_image_identities'),
    ('sites'),
    ('actors'),
    ('events'),
    ('evidence_objects'),
    ('evidence_segments'),
    ('event_causal_parents'),
    ('event_evidence_segments'),
    ('event_admission_records'),
    ('event_projection_outbox'),
    ('event_quarantine'),
    ('site_event_local_policy'),
    ('hub_sync_heads'),
    ('hub_sync_sessions'),
    ('hub_sync_checkpoints'),
    ('hub_sync_operations'),
    ('hub_sync_event_results'),
    ('hub_sync_runtime_observations'),
    ('sync_control_audit_events'),
    ('sync_control_requests'),
    ('sync_control_outcomes'),
    ('hub_evidence_upload_tickets'),
    ('hub_evidence_upload_observations'),
    ('hub_evidence_durability_receipts'),
    ('robot_manifest_versions'),
    ('robot_manifest_active'),
    ('robot_manifest_activations'),
    ('mcap_catalogs'),
    ('mcap_schemas'),
    ('mcap_channels'),
    ('mcap_messages'),
    ('mcap_metadata_records'),
    ('event_mcap_evidence_references'),
    ('entities'),
    ('entity_aliases'),
    ('identity_hypotheses'),
    ('identity_hypothesis_candidates'),
    ('identity_hypothesis_evidence_segments'),
    ('entity_merges'),
    ('entity_merge_sources'),
    ('entity_merge_evidence_segments'),
    ('entity_merge_affected_claims'),
    ('entity_splits'),
    ('entity_split_targets'),
    ('entity_split_evidence_segments'),
    ('entity_split_affected_claims'),
    ('claims'),
    ('claim_edges'),
    ('beliefs_current'),
    ('belief_history'),
    ('belief_current_claims'),
    ('belief_history_claims'),
    ('belief_current_claim_edges'),
    ('belief_history_claim_edges'),
    ('belief_current_unresolved_claims'),
    ('belief_history_unresolved_claims'),
    ('belief_history_validator_snapshots'),
    ('belief_history_replay_claims'),
    ('belief_history_replay_claim_edges'),
    ('belief_history_replay_validators'),
    ('belief_projection_outbox'),
    ('memory_correction_audit'),
    ('identity_resolution_outcomes'),
    ('action_proposals'),
    ('action_proposal_beliefs'),
    ('action_proposal_claims'),
    ('authorization_decisions'),
    ('action_outcomes'),
    ('action_outcome_evidence'),
    ('procedures'),
    ('procedure_demonstrations'),
    ('procedure_source_outcomes'),
    ('procedure_run_reservations'),
    ('procedure_run_receipts'),
    ('procedure_run_cancel_requests'),
    ('procedure_run_assessments'),
    ('procedure_assessment_access_receipts'),
    ('commitments'),
    ('audit_events');

CREATE TEMP TABLE expected_app_table_privileges (
    table_name text NOT NULL,
    privilege_type text NOT NULL,
    PRIMARY KEY (table_name, privilege_type)
);
INSERT INTO expected_app_table_privileges
SELECT table_name, 'SELECT' FROM expected_scoped_tables WHERE NOT receiver_only;
DELETE FROM expected_app_table_privileges
WHERE table_name = 'sync_control_outcomes'
  AND privilege_type = 'SELECT';
INSERT INTO expected_app_table_privileges (table_name, privilege_type) VALUES
    ('swarm_missions', 'INSERT'),
    ('swarm_missions', 'UPDATE'),
    ('swarm_tasks', 'INSERT'),
    ('swarm_tasks', 'UPDATE'),
    ('swarm_tasks', 'DELETE'),
    ('swarm_robots', 'INSERT'),
    ('swarm_robots', 'UPDATE'),
    ('swarm_robots', 'DELETE'),
    ('swarm_resources', 'INSERT'),
    ('swarm_resources', 'UPDATE'),
    ('swarm_resources', 'DELETE'),
    ('swarm_mission_history', 'INSERT'),
    ('swarm_operations', 'INSERT'),
    ('swarm_execution_profiles', 'INSERT'),
    ('swarm_execution_requests', 'INSERT'),
    ('swarm_command_outbox', 'INSERT'),
    ('swarm_execution_reports', 'INSERT'),
    ('swarm_observations', 'INSERT'),
    ('swarm_execution_verifications', 'INSERT'),
    ('swarm_execution_policies', 'INSERT'),
    ('swarm_command_outbox', 'UPDATE'),
    ('homewalk_capability_grants', 'INSERT'),
    ('homewalk_capability_revocations', 'INSERT'),
    ('homewalk_source_admissions', 'INSERT'),
    ('homewalk_imports', 'INSERT'),
    ('homewalk_import_keys', 'INSERT'),
    ('homewalk_import_receipts', 'INSERT'),
    ('homewalk_model_registrar_profiles', 'INSERT'),
    ('homewalk_model_bindings', 'INSERT'),
    ('homewalk_external_identities', 'INSERT'),
    ('homewalk_identity_reviews', 'INSERT'),
    ('homewalk_identity_evidence', 'INSERT'),
    ('homewalk_image_teachings', 'INSERT'),
    ('homewalk_image_identities', 'INSERT'),
    ('events', 'INSERT'),
    ('evidence_objects', 'INSERT'),
    ('evidence_segments', 'INSERT'),
    ('event_causal_parents', 'INSERT'),
    ('event_evidence_segments', 'INSERT'),
    ('event_admission_records', 'INSERT'),
    ('event_quarantine', 'INSERT'),
    ('site_event_local_policy', 'INSERT'),
    ('hub_sync_heads', 'INSERT'),
    ('hub_sync_sessions', 'INSERT'),
    ('hub_sync_checkpoints', 'INSERT'),
    ('hub_sync_operations', 'INSERT'),
    ('hub_sync_event_results', 'INSERT'),
    ('hub_sync_runtime_observations', 'INSERT'),
    ('hub_evidence_upload_tickets', 'INSERT'),
    ('hub_evidence_upload_observations', 'INSERT'),
    ('hub_evidence_durability_receipts', 'INSERT'),
    ('robot_manifest_versions', 'INSERT'),
    ('robot_manifest_active', 'INSERT'),
    ('mcap_catalogs', 'INSERT'),
    ('mcap_schemas', 'INSERT'),
    ('mcap_channels', 'INSERT'),
    ('mcap_messages', 'INSERT'),
    ('mcap_metadata_records', 'INSERT'),
    ('event_mcap_evidence_references', 'INSERT'),
    ('entities', 'INSERT'),
    ('entity_aliases', 'INSERT'),
    ('identity_hypotheses', 'INSERT'),
    ('identity_hypothesis_candidates', 'INSERT'),
    ('identity_hypothesis_evidence_segments', 'INSERT'),
    ('entity_merges', 'INSERT'),
    ('entity_merge_sources', 'INSERT'),
    ('entity_merge_evidence_segments', 'INSERT'),
    ('entity_merge_affected_claims', 'INSERT'),
    ('entity_splits', 'INSERT'),
    ('entity_split_targets', 'INSERT'),
    ('entity_split_evidence_segments', 'INSERT'),
    ('entity_split_affected_claims', 'INSERT'),
    ('claims', 'INSERT'),
    ('claim_edges', 'INSERT'),
    ('beliefs_current', 'INSERT'),
    ('beliefs_current', 'DELETE'),
    ('belief_current_claims', 'INSERT'),
    ('belief_current_claims', 'DELETE'),
    ('belief_history', 'INSERT'),
    ('belief_history_claims', 'INSERT'),
    ('belief_current_claim_edges', 'INSERT'),
    ('belief_current_claim_edges', 'DELETE'),
    ('belief_history_claim_edges', 'INSERT'),
    ('belief_current_unresolved_claims', 'INSERT'),
    ('belief_current_unresolved_claims', 'DELETE'),
    ('belief_history_unresolved_claims', 'INSERT'),
    ('belief_history_validator_snapshots', 'INSERT'),
    ('belief_history_replay_claims', 'INSERT'),
    ('belief_history_replay_claim_edges', 'INSERT'),
    ('belief_history_replay_validators', 'INSERT'),
    ('identity_resolution_outcomes', 'INSERT'),
    ('action_proposals', 'INSERT'),
    ('action_proposal_beliefs', 'INSERT'),
    ('action_proposal_claims', 'INSERT'),
    ('authorization_decisions', 'INSERT'),
    ('action_outcomes', 'INSERT'),
    ('action_outcome_evidence', 'INSERT'),
    ('procedures', 'INSERT'),
    ('procedure_demonstrations', 'INSERT'),
    ('procedure_source_outcomes', 'INSERT'),
    ('procedure_run_reservations', 'INSERT'),
    ('procedure_run_receipts', 'INSERT'),
    ('procedure_run_cancel_requests', 'INSERT'),
    ('procedure_run_assessments', 'INSERT'),
    ('procedure_assessment_access_receipts', 'INSERT'),
    ('commitments', 'INSERT'),
    ('audit_events', 'INSERT');

WITH actual AS (
    SELECT relation.relname::text AS table_name, access.privilege_type
    FROM pg_class AS relation
    JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
    CROSS JOIN LATERAL aclexplode(
        COALESCE(relation.relacl, acldefault('r', relation.relowner))
    ) AS access
    JOIN pg_roles AS grantee ON grantee.oid = access.grantee
    WHERE namespace.nspname = 'engram'
      AND relation.relkind IN ('r', 'p')
      AND grantee.rolname = 'engram_app'
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        (SELECT table_name, privilege_type FROM actual)
        EXCEPT
        (SELECT table_name, privilege_type FROM expected_app_table_privileges)
    )
    AND NOT EXISTS (
        (SELECT table_name, privilege_type FROM expected_app_table_privileges)
        EXCEPT
        (SELECT table_name, privilege_type FROM actual)
    ),
    'engram_app table privileges must match the exact reviewed matrix'
);

CREATE TEMP TABLE expected_readonly_table_privileges (
    table_name text NOT NULL,
    privilege_type text NOT NULL,
    PRIMARY KEY (table_name, privilege_type)
);
INSERT INTO expected_readonly_table_privileges
SELECT table_name, 'SELECT'
FROM expected_scoped_tables
WHERE NOT receiver_only AND table_name NOT IN (
    'swarm_missions',
    'swarm_tasks',
    'swarm_robots',
    'swarm_resources',
    'swarm_mission_history',
    'swarm_operations',
    'swarm_execution_profiles',
    'swarm_execution_requests',
    'swarm_command_outbox',
    'swarm_execution_reports',
    'swarm_observations',
    'swarm_execution_verifications',
    'swarm_execution_policies',
    'homewalk_capability_grants',
    'homewalk_capability_revocations',
    'homewalk_source_admissions',
    'homewalk_imports',
    'homewalk_import_keys',
    'homewalk_import_receipts',
    'homewalk_model_registrar_profiles',
    'homewalk_model_bindings',
    'homewalk_external_identities',
    'homewalk_identity_reviews',
    'homewalk_identity_evidence',
    'homewalk_image_teachings',
    'homewalk_image_identities',
    'site_event_local_policy',
    'event_quarantine',
    'hub_sync_heads',
    'hub_sync_sessions',
    'hub_sync_checkpoints',
    'hub_sync_operations',
    'hub_sync_event_results'
);

WITH actual AS (
    SELECT relation.relname::text AS table_name, access.privilege_type
    FROM pg_class AS relation
    JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
    CROSS JOIN LATERAL aclexplode(
        COALESCE(relation.relacl, acldefault('r', relation.relowner))
    ) AS access
    JOIN pg_roles AS grantee ON grantee.oid = access.grantee
    WHERE namespace.nspname = 'engram'
      AND relation.relkind IN ('r', 'p')
      AND grantee.rolname = 'engram_readonly'
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        (SELECT table_name, privilege_type FROM actual)
        EXCEPT
        (
            SELECT table_name, privilege_type
            FROM expected_readonly_table_privileges
        )
    )
    AND NOT EXISTS (
        (
            SELECT table_name, privilege_type
            FROM expected_readonly_table_privileges
        )
        EXCEPT
        (SELECT table_name, privilege_type FROM actual)
    ),
    'engram_readonly table privileges must match the exact reviewed matrix'
);

CREATE TEMP TABLE expected_app_column_privileges (
    table_name text NOT NULL,
    column_name text NOT NULL,
    privilege_type text NOT NULL DEFAULT 'UPDATE',
    PRIMARY KEY (table_name, column_name, privilege_type)
);
INSERT INTO expected_app_column_privileges (table_name, column_name) VALUES
    ('entities', 'entity_type'),
    ('entities', 'canonical_name'),
    ('entities', 'display_name'),
    ('entities', 'status'),
    ('entities', 'retired_at'),
    ('entities', 'metadata'),
    ('entities', 'privacy_scope'),
    ('entities', 'purpose_scope'),
    ('entities', 'merge_target_entity_id'),
    ('entities', 'current_merge_id'),
    ('beliefs_current', 'selected_value'),
    ('beliefs_current', 'alternative_values'),
    ('beliefs_current', 'probability'),
    ('beliefs_current', 'status'),
    ('beliefs_current', 'valid_time'),
    ('beliefs_current', 'computed_at'),
    ('beliefs_current', 'projection_version'),
    ('beliefs_current', 'adjudicator_version'),
    ('beliefs_current', 'independent_evidence_count'),
    ('beliefs_current', 'organization_scope_id'),
    ('beliefs_current', 'household_scope_id'),
    ('beliefs_current', 'user_scope_id'),
    ('beliefs_current', 'robot_scope_id'),
    ('beliefs_current', 'task_scope_id'),
    ('beliefs_current', 'purpose_scope'),
    ('beliefs_current', 'scope_time'),
    ('beliefs_current', 'privacy_class'),
    ('beliefs_current', 'actionability_summary'),
    ('beliefs_current', 'selected_value_protobuf'),
    ('beliefs_current', 'selected_value_sha256'),
    ('beliefs_current', 'alternative_value_protobufs'),
    ('beliefs_current', 'alternative_value_sha256s'),
    ('beliefs_current', 'canonical_v1_bytes'),
    ('beliefs_current', 'canonical_v1_sha256'),
    ('beliefs_current', 'projection_input_sha256'),
    ('beliefs_current', 'projection_output_sha256'),
    ('beliefs_current', 'projection_revision'),
    ('beliefs_current', 'latest_belief_history_id'),
    ('beliefs_current', 'projection_artifact_name'),
    ('beliefs_current', 'projection_artifact_sha256'),
    ('beliefs_current', 'adjudicator_artifact_name'),
    ('beliefs_current', 'adjudicator_artifact_sha256'),
    ('beliefs_current', 'valid_from_seconds'),
    ('beliefs_current', 'valid_from_nanos'),
    ('beliefs_current', 'valid_until_seconds'),
    ('beliefs_current', 'valid_until_nanos'),
    ('beliefs_current', 'scope_valid_from_seconds'),
    ('beliefs_current', 'scope_valid_from_nanos'),
    ('beliefs_current', 'scope_valid_until_seconds'),
    ('beliefs_current', 'scope_valid_until_nanos'),
    ('beliefs_current', 'evaluated_at_seconds'),
    ('beliefs_current', 'evaluated_at_nanos'),
    ('beliefs_current', 'computed_at_seconds'),
    ('beliefs_current', 'computed_at_nanos'),
    ('beliefs_current', 'expected_supporting_claim_count'),
    ('beliefs_current', 'expected_contradicting_claim_count'),
    ('beliefs_current', 'expected_unresolved_claim_count'),
    ('beliefs_current', 'expected_claim_edge_count'),
    ('beliefs_current', 'expected_validator_snapshot_count'),
    ('beliefs_current', 'lineage_manifest_sha256'),
    ('beliefs_current', 'visibility_groups'),
    ('commitments', 'assigned_to'),
    ('commitments', 'deadline'),
    ('commitments', 'priority'),
    ('commitments', 'status'),
    ('commitments', 'completion_event_id'),
    ('commitments', 'cancel_event_id'),
    ('commitments', 'purpose_scope');

INSERT INTO expected_app_column_privileges (table_name, column_name) VALUES
    ('hub_sync_heads', 'active_session_id'),
    ('hub_sync_heads', 'active_session_epoch'),
    ('hub_sync_heads', 'current_cursor_token'),
    ('hub_sync_heads', 'cursor_receipt_id'),
    ('hub_sync_heads', 'resolved_through_source_sequence'),
    ('hub_sync_heads', 'durable_watermark'),
    ('hub_sync_heads', 'updated_at'),
    ('robot_manifest_active', 'active_manifest_version'),
    ('robot_manifest_active', 'activation_generation');

INSERT INTO expected_app_column_privileges (
    table_name,
    column_name,
    privilege_type
) VALUES
    ('memory_correction_audit', 'correction_event_id', 'INSERT'),
    ('memory_correction_audit', 'tenant_id', 'INSERT'),
    ('memory_correction_audit', 'site_id', 'INSERT'),
    ('memory_correction_audit', 'target_claim_id', 'INSERT'),
    ('memory_correction_audit', 'new_claim_id', 'INSERT'),
    ('memory_correction_audit', 'corrects_edge_id', 'INSERT'),
    ('memory_correction_audit', 'evidence_edge_id', 'INSERT'),
    ('memory_correction_audit', 'actor_id', 'INSERT'),
    ('memory_correction_audit', 'authority_id', 'INSERT'),
    ('memory_correction_audit', 'authority_epoch', 'INSERT'),
    ('memory_correction_audit', 'trace_id', 'INSERT'),
    ('memory_correction_audit', 'purpose_scope', 'INSERT'),
    ('memory_correction_audit', 'audit_contract_version', 'INSERT'),
    ('memory_correction_audit', 'image_root_claim_id', 'INSERT'),
    ('memory_correction_audit', 'controller_grant_id', 'INSERT');

INSERT INTO expected_app_column_privileges (
    table_name,
    column_name,
    privilege_type
) VALUES
    ('sync_control_outcomes', 'outcome_id', 'SELECT'),
    ('sync_control_outcomes', 'tenant_id', 'SELECT'),
    ('sync_control_outcomes', 'site_id', 'SELECT'),
    ('sync_control_outcomes', 'robot_id', 'SELECT'),
    ('sync_control_outcomes', 'robot_boot_id', 'SELECT'),
    ('sync_control_outcomes', 'control_request_id', 'SELECT'),
    ('sync_control_outcomes', 'status', 'SELECT'),
    ('sync_control_outcomes', 'observed_at', 'SELECT'),
    ('sync_control_outcomes', 'reason_code', 'SELECT'),
    ('sync_control_outcomes', 'purpose', 'SELECT'),
    ('sync_control_outcomes', 'purpose_scope', 'SELECT');

WITH actual AS (
    SELECT
        relation.relname::text AS table_name,
        attribute.attname::text AS column_name,
        access.privilege_type
    FROM pg_attribute AS attribute
    JOIN pg_class AS relation ON relation.oid = attribute.attrelid
    JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
    CROSS JOIN LATERAL aclexplode(attribute.attacl) AS access
    JOIN pg_roles AS grantee ON grantee.oid = access.grantee
    WHERE namespace.nspname = 'engram'
      AND relation.relkind IN ('r', 'p')
      AND attribute.attnum > 0
      AND NOT attribute.attisdropped
      AND grantee.rolname = 'engram_app'
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        (SELECT table_name, column_name, privilege_type FROM actual)
        EXCEPT
        (SELECT table_name, column_name, privilege_type FROM expected_app_column_privileges)
    )
    AND NOT EXISTS (
        (SELECT table_name, column_name, privilege_type FROM expected_app_column_privileges)
        EXCEPT
        (SELECT table_name, column_name, privilege_type FROM actual)
    ),
    'engram_app column privileges must match the exact reviewed matrix'
);

SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected_scoped_tables AS expected
        LEFT JOIN pg_class AS relation
          ON relation.relname = expected.table_name
        LEFT JOIN pg_namespace AS namespace
          ON namespace.oid = relation.relnamespace
         AND namespace.nspname = 'engram'
        WHERE relation.oid IS NULL
           OR NOT relation.relrowsecurity
           OR NOT relation.relforcerowsecurity
    ),
    'every scoped table must enable and force RLS'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT relation.relname
        FROM pg_class AS relation
        JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
        LEFT JOIN expected_scoped_tables AS expected
          ON expected.table_name = relation.relname
        WHERE namespace.nspname = 'engram'
          AND relation.relkind IN ('r', 'p')
          AND relation.relname <> 'tenants'
          AND expected.table_name IS NULL
    ),
    'the scoped-table expectation must reject unreviewed new product tables'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected_scoped_tables AS expected
        JOIN pg_class AS relation ON relation.relname = expected.table_name
        JOIN pg_namespace AS namespace
          ON namespace.oid = relation.relnamespace
         AND namespace.nspname = 'engram'
        JOIN pg_roles AS owner ON owner.oid = relation.relowner
        WHERE owner.rolname <> 'engram_owner'
    ),
    'every scoped relation must be owned by the NOLOGIN owner'
);

WITH expected_function (function_name) AS (
    VALUES
        ('guard_entity_insert'),
        ('guard_entity_alias_insert'),
        ('guard_entity_registry_header_insert'),
        ('guard_entity_registry_reference_insert'),
        ('guard_identity_hypothesis_member_append'),
        ('guard_entity_merge_member_append'),
        ('guard_entity_split_member_append'),
        ('guard_entity_projection_transition_v2'),
        ('guard_claim_entity_references'),
        ('guard_human_entity_split_event'),
        ('guard_identity_resolution_outcome_insert'),
        ('require_identity_resolution_outcome'),
        ('require_entity_merge_members_v2'),
        ('guard_memory_correction_audit_parents')
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected_function AS expected
        LEFT JOIN pg_proc AS procedure
          ON procedure.proname = expected.function_name
        LEFT JOIN pg_namespace AS namespace
          ON namespace.oid = procedure.pronamespace
         AND namespace.nspname = 'engram'
        LEFT JOIN pg_roles AS owner ON owner.oid = procedure.proowner
        WHERE procedure.oid IS NULL
           OR namespace.oid IS NULL
           OR procedure.prosecdef
           OR procedure.proconfig IS DISTINCT FROM ARRAY['search_path=pg_catalog']
           OR owner.rolname <> 'engram_owner'
    ),
    'entity-registry trigger functions must be fixed-path invokers'
);

WITH expected_function (function_name) AS (
    VALUES
        ('guard_entity_insert'),
        ('guard_entity_alias_insert'),
        ('guard_entity_registry_header_insert'),
        ('guard_entity_registry_reference_insert'),
        ('guard_identity_hypothesis_member_append'),
        ('guard_entity_merge_member_append'),
        ('guard_entity_split_member_append'),
        ('guard_entity_projection_transition_v2'),
        ('guard_claim_entity_references'),
        ('guard_human_entity_split_event'),
        ('guard_identity_resolution_outcome_insert'),
        ('require_identity_resolution_outcome'),
        ('require_entity_merge_members_v2'),
        ('guard_memory_correction_audit_parents')
), registry_function AS (
    SELECT procedure.oid, procedure.proacl, procedure.proowner
    FROM expected_function AS expected
    JOIN pg_proc AS procedure ON procedure.proname = expected.function_name
    JOIN pg_namespace AS namespace
      ON namespace.oid = procedure.pronamespace
     AND namespace.nspname = 'engram'
)
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM registry_function AS procedure
        CROSS JOIN LATERAL aclexplode(
            COALESCE(procedure.proacl, acldefault('f', procedure.proowner))
        ) AS access
        LEFT JOIN pg_roles AS grantee ON grantee.oid = access.grantee
        WHERE access.privilege_type = 'EXECUTE'
          AND (
              access.grantee = 0
              OR grantee.rolname IN ('engram_app', 'engram_readonly')
          )
    )
    AND NOT EXISTS (
        SELECT 1
        FROM registry_function AS procedure
        WHERE has_function_privilege('engram_app', procedure.oid, 'EXECUTE')
           OR has_function_privilege('engram_readonly', procedure.oid, 'EXECUTE')
    ),
    'entity-registry trigger functions must not be directly executable'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM expected_scoped_tables AS expected
        WHERE NOT expected.receiver_only AND (NOT EXISTS (
            SELECT 1
            FROM pg_policies AS policy
            WHERE policy.schemaname = 'engram'
              AND policy.tablename = expected.table_name
              AND policy.policyname = 'engram_context_guard'
              AND policy.permissive = 'RESTRICTIVE'
              AND policy.cmd = 'ALL'
              AND policy.roles @> ARRAY['engram_app', 'engram_readonly']::name[]
              AND policy.qual IS NOT NULL
              AND policy.with_check IS NOT NULL
        )
        OR NOT EXISTS (
            SELECT 1
            FROM pg_policies AS policy
            WHERE policy.schemaname = 'engram'
              AND policy.tablename = expected.table_name
              AND policy.policyname = 'engram_app_operation'
              AND policy.permissive = 'PERMISSIVE'
              AND policy.cmd = CASE
                  WHEN expected.table_name = 'belief_projection_outbox'
                      THEN 'SELECT'
                  ELSE 'ALL'
              END
        )
        OR NOT EXISTS (
            SELECT 1
            FROM pg_policies AS policy
            WHERE policy.schemaname = 'engram'
              AND policy.tablename = expected.table_name
              AND policy.policyname = 'engram_readonly_operation'
              AND policy.permissive = 'PERMISSIVE'
              AND policy.cmd = 'SELECT'
        ))
    ),
    'every ordinary scoped table needs a restrictive context guard and explicit operation policy'
);

-- Consent is a distinct credential domain: no direct app/readonly access to
-- private journal metadata. The receiver can also SELECT exactly five original
-- source tables; it cannot mutate those sources or read unrelated state.
WITH expected AS (
    SELECT table_name, privilege_type
    FROM expected_scoped_tables
    CROSS JOIN (VALUES ('SELECT'), ('INSERT')) AS grants(privilege_type)
    WHERE receiver_only
    UNION ALL
    SELECT table_name, 'SELECT' FROM (VALUES
        ('events'), ('event_admission_records'), ('actors'),
        ('evidence_objects'), ('site_event_local_policy')
    ) AS sources(table_name)
), actual AS (
    SELECT relation.relname::text AS table_name, access.privilege_type
    FROM pg_class AS relation
    JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
    CROSS JOIN LATERAL aclexplode(
        COALESCE(relation.relacl, acldefault('r', relation.relowner))
    ) AS access
    JOIN pg_roles AS grantee ON grantee.oid = access.grantee
    WHERE namespace.nspname IN ('engram', 'engram_meta')
      AND relation.relkind IN ('r', 'p')
      AND grantee.rolname = 'engram_consent_receiver'
)
SELECT pg_temp.assert_true(
    NOT EXISTS ((SELECT * FROM actual) EXCEPT (SELECT * FROM expected))
    AND NOT EXISTS ((SELECT * FROM expected) EXCEPT (SELECT * FROM actual))
    AND NOT EXISTS (
        SELECT 1 FROM expected_scoped_tables AS expected
        WHERE expected.receiver_only AND (
            has_any_column_privilege('engram_app', 'engram.' || expected.table_name, 'SELECT,INSERT,UPDATE,REFERENCES')
            OR has_any_column_privilege('engram_readonly', 'engram.' || expected.table_name, 'SELECT,INSERT,UPDATE,REFERENCES')
        )
    ),
    'the receiver has only private journal select/append and five source SELECT grants; app/readonly cannot access private consent'
);
WITH expected AS (
    SELECT source.table_name, rules.policyname, rules.permissive, rules.qual
    FROM (VALUES
        ('events'), ('event_admission_records'), ('actors'),
        ('evidence_objects'), ('site_event_local_policy')
    ) AS source(table_name)
    CROSS JOIN (VALUES
        ('consent_source_context_guard', 'RESTRICTIVE', 'context_matches(tenant_id, site_id, purpose_scope)'),
        ('consent_source_read', 'PERMISSIVE', 'true')
    ) AS rules(policyname, permissive, qual)
), actual AS (
    SELECT policy.tablename AS table_name, policy.policyname,
           policy.permissive, replace(policy.qual, 'engram.', '') AS qual
    FROM pg_policies AS policy
    WHERE policy.schemaname = 'engram'
      AND policy.roles @> ARRAY['engram_consent_receiver']::name[]
      AND NOT EXISTS (
          SELECT 1 FROM expected_scoped_tables AS scoped
          WHERE scoped.receiver_only AND scoped.table_name = policy.tablename
      )
)
SELECT pg_temp.assert_true(
    NOT EXISTS ((SELECT * FROM actual) EXCEPT (SELECT * FROM expected))
    AND NOT EXISTS ((SELECT * FROM expected) EXCEPT (SELECT * FROM actual))
    AND NOT EXISTS (
        SELECT 1 FROM pg_policies AS policy
        JOIN expected ON expected.table_name = policy.tablename
                     AND expected.policyname = policy.policyname
        WHERE policy.schemaname = 'engram' AND (
            policy.cmd <> 'SELECT' OR policy.with_check IS NOT NULL
            OR policy.roles <> ARRAY['engram_consent_receiver']::name[]
        )
    )
    AND has_function_privilege(
        'engram_consent_receiver', 'engram.context_matches(uuid,uuid,text[])', 'EXECUTE'
    ),
    'receiver source reads have exactly the canonical restrictive context and SELECT-only operation policies'
);
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1 FROM expected_scoped_tables AS expected
        WHERE expected.receiver_only AND (
            (SELECT count(*) FROM pg_policies AS policy
             WHERE policy.schemaname = 'engram' AND policy.tablename = expected.table_name) <> 2
            OR NOT EXISTS (
                SELECT 1 FROM pg_policies AS policy
                WHERE policy.schemaname = 'engram' AND policy.tablename = expected.table_name
                  AND policy.policyname = 'consent_owner_scope'
                  AND policy.permissive = 'RESTRICTIVE' AND policy.cmd = 'ALL'
                  AND policy.roles = ARRAY['engram_consent_receiver']::name[]
                  AND policy.qual IS NOT NULL AND policy.with_check = policy.qual
            )
            OR NOT EXISTS (
                SELECT 1 FROM pg_policies AS policy
                WHERE policy.schemaname = 'engram' AND policy.tablename = expected.table_name
                  AND policy.policyname = 'consent_receiver_operation'
                  AND policy.permissive = 'PERMISSIVE' AND policy.cmd = 'ALL'
                  AND policy.roles = ARRAY['engram_consent_receiver']::name[]
                  AND policy.qual = 'true' AND policy.with_check = 'true'
            )
        )
    )
    AND NOT has_schema_privilege('engram_consent_receiver', 'engram', 'CREATE')
    AND NOT has_schema_privilege('engram_consent_receiver', 'public', 'CREATE'),
    'private consent tables require exactly their receiver-scoped restrictive and operation policies'
);
SELECT pg_temp.assert_true(
    (
        SELECT procedure.prosecdef
           AND procedure.proconfig = ARRAY['search_path=pg_catalog, engram']
           AND owner.rolname = 'engram_consent_receiver'
        FROM pg_proc AS procedure
        JOIN pg_roles AS owner ON owner.oid = procedure.proowner
        WHERE procedure.oid = 'engram.read_current_consent(bytea,uuid)'::regprocedure
    )
    AND has_function_privilege('engram_app', 'engram.read_current_consent(bytea,uuid)', 'EXECUTE')
    AND NOT has_function_privilege('engram_readonly', 'engram.read_current_consent(bytea,uuid)', 'EXECUTE')
    AND NOT has_function_privilege('engram_app', 'engram.lock_current_consent(uuid,uuid,text,uuid)', 'EXECUTE')
    AND NOT has_function_privilege('engram_readonly', 'engram.lock_current_consent(uuid,uuid,text,uuid)', 'EXECUTE'),
    'the app-only consent read bridge must run as the limited non-owner receiver with a fixed search path'
);

SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1
        FROM pg_class AS relation
        JOIN pg_namespace AS namespace ON namespace.oid = relation.relnamespace
        WHERE namespace.nspname = 'engram'
          AND relation.relkind IN ('r', 'p')
          AND relation.relname NOT IN (
              'swarm_tasks',
              'swarm_robots',
              'swarm_resources',
              'beliefs_current',
              'belief_current_claims',
              'belief_current_claim_edges',
              'belief_current_unresolved_claims'
          )
          AND NOT EXISTS (
              SELECT 1
              FROM pg_trigger AS trigger
              JOIN pg_proc AS procedure ON procedure.oid = trigger.tgfoid
              JOIN pg_namespace AS procedure_namespace
                ON procedure_namespace.oid = procedure.pronamespace
              WHERE trigger.tgrelid = relation.oid
                AND NOT trigger.tgisinternal
                AND trigger.tgenabled <> 'D'
                AND (trigger.tgtype & 2) = 2
                AND (trigger.tgtype & 8) = 8
                AND (trigger.tgtype & 32) = 32
                AND procedure_namespace.nspname = 'engram'
                AND procedure.proname = 'reject_immutable_mutation'
          )
    ),
    'every non-projection durable table must reject hard delete and truncate'
);
SELECT pg_temp.assert_true(
    EXISTS (
        SELECT 1
        FROM pg_trigger AS trigger
        JOIN pg_proc AS procedure ON procedure.oid = trigger.tgfoid
        WHERE trigger.tgrelid = 'engram_meta.schema_migrations'::regclass
          AND NOT trigger.tgisinternal
          AND trigger.tgenabled <> 'D'
          AND (trigger.tgtype & 2) = 2
          AND (trigger.tgtype & 8) = 8
          AND (trigger.tgtype & 16) = 16
          AND (trigger.tgtype & 32) = 32
          AND procedure.proname = 'reject_immutable_mutation'
    ),
    'migration history must reject update, delete, and truncate'
);

INSERT INTO engram.tenants (tenant_id, display_name) VALUES
    ('01900000-0000-7000-8000-000000000001', 'Tenant A'),
    ('01900000-0000-7000-8000-000000000002', 'Tenant B');
INSERT INTO engram.sites (site_id, tenant_id, display_name, purpose_scope) VALUES
    (
        '01900000-0000-7000-8000-000000000103',
        '01900000-0000-7000-8000-000000000001',
        'Site A2',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000001',
        'Site A',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000102',
        '01900000-0000-7000-8000-000000000002',
        'Site B',
        ARRAY['inspection']
    );
INSERT INTO engram.actors (
    actor_id,
    tenant_id,
    site_id,
    actor_type,
    display_name,
    purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000203',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000103',
        'ROBOT',
        'Robot A2',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000201',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'ROBOT',
        'Robot A',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000204',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'OPERATOR',
        'Operator A',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000202',
        '01900000-0000-7000-8000-000000000002',
        '01900000-0000-7000-8000-000000000102',
        'ROBOT',
        'Robot B',
        ARRAY['inspection']
    );
SELECT set_config(
    'engram.tenant_id',
    '01900000-0000-7000-8000-000000000001',
    false
);
SELECT set_config(
    'engram.site_id',
    '01900000-0000-7000-8000-000000000101',
    false
);
SELECT set_config('engram.purpose', 'maintenance', false);
INSERT INTO engram.entities (
    entity_id,
    tenant_id,
    site_id,
    entity_type,
    display_name,
    privacy_scope,
    purpose_scope
) VALUES (
        '01900000-0000-7000-8000-000000000301',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'OBJECT',
        'Object A',
        ARRAY['site'],
        ARRAY['maintenance']
    );
SELECT set_config(
    'engram.site_id',
    '01900000-0000-7000-8000-000000000103',
    false
);
INSERT INTO engram.entities (
    entity_id,
    tenant_id,
    site_id,
    entity_type,
    display_name,
    privacy_scope,
    purpose_scope
) VALUES (
        '01900000-0000-7000-8000-000000000303',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000103',
        'OBJECT',
        'Object A2',
        ARRAY['site'],
        ARRAY['maintenance']
    );
SELECT set_config(
    'engram.tenant_id',
    '01900000-0000-7000-8000-000000000002',
    false
);
SELECT set_config(
    'engram.site_id',
    '01900000-0000-7000-8000-000000000102',
    false
);
SELECT set_config('engram.purpose', 'inspection', false);
INSERT INTO engram.entities (
    entity_id,
    tenant_id,
    site_id,
    entity_type,
    display_name,
    privacy_scope,
    purpose_scope
) VALUES (
        '01900000-0000-7000-8000-000000000302',
        '01900000-0000-7000-8000-000000000002',
        '01900000-0000-7000-8000-000000000102',
        'OBJECT',
        'Object B',
        ARRAY['site'],
        ARRAY['inspection']
    );
RESET engram.tenant_id;
RESET engram.site_id;
RESET engram.purpose;

INSERT INTO engram.events (
    event_id,
    tenant_id,
    site_id,
    source_actor_id,
    observed_at,
    clock_uncertainty_ms,
    hlc_physical_ms,
    hlc_logical,
    hlc_node_id,
    hlc_source_clock_uncertainty_ms,
    event_type,
    schema_version,
    payload,
    content_hash,
    privacy_class,
    retention_class,
    purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000401',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000201',
        '2026-08-04T00:00:00Z',
        0,
        1785801600000,
        0,
        convert_to('robot-a', 'UTF8'),
        0,
        'engram.test.observation',
        '1',
        decode('01', 'hex'),
        decode(repeat('11', 32), 'hex'),
        'SITE_INTERNAL',
        'AUDIT_REQUIRED',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000408',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000103',
        '01900000-0000-7000-8000-000000000203',
        '2026-08-04T00:00:00Z',
        0,
        1785801600000,
        0,
        convert_to('robot-a2', 'UTF8'),
        0,
        'engram.test.observation',
        '1',
        decode('08', 'hex'),
        decode(repeat('88', 32), 'hex'),
        'SITE_INTERNAL',
        'AUDIT_REQUIRED',
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000402',
        '01900000-0000-7000-8000-000000000002',
        '01900000-0000-7000-8000-000000000102',
        '01900000-0000-7000-8000-000000000202',
        '2026-08-04T00:00:00Z',
        0,
        1785801600000,
        0,
        convert_to('robot-b', 'UTF8'),
        0,
        'engram.test.observation',
        '1',
        decode('02', 'hex'),
        decode(repeat('22', 32), 'hex'),
        'SITE_INTERNAL',
        'AUDIT_REQUIRED',
        ARRAY['inspection']
    );

INSERT INTO engram.site_event_local_policy (
    tenant_id,
    site_id,
    policy_snapshot_sha256,
    policy_epoch,
    exact_policy,
    admission_scope,
    purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    decode(repeat('c1', 32), 'hex'),
    1,
    decode('01', 'hex'),
    'local-development-only',
    ARRAY['maintenance']
);
INSERT INTO engram.event_admission_records (
    event_id,
    tenant_id,
    site_id,
    observed_at_seconds,
    observed_at_nanos,
    recorded_at_seconds,
    recorded_at_nanos,
    payload_type_url,
    protobuf,
    schema_receipt,
    integrity_profile,
    integrity_receipt,
    source_policy_profile,
    source_policy_receipt,
    admission_scope,
    policy_snapshot_sha256,
    policy_epoch,
    purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000401',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    1785801600,
    0,
    1785801600,
    0,
    'type.googleapis.com/engram.v1.EventEnvelope',
    decode('01', 'hex'),
    set_byte(decode(repeat('00', 161), 'hex'), 0, 1),
    'engram-integrity-v1',
    overlay(
        set_byte(decode(repeat('00', 125), 'hex'), 0, 1)
        PLACING digest(decode('01', 'hex'), 'sha256') FROM 34
    ),
    'engram-source-policy-v1',
    set_byte(
        overlay(
            set_byte(decode(repeat('00', 42), 'hex'), 0, 1)
            PLACING decode(repeat('c1', 32), 'hex') FROM 2
        ),
        41,
        1
    ),
    'local-development-only',
    decode(repeat('c1', 32), 'hex'),
    1,
    ARRAY['maintenance']
);

SET ROLE engram_app;
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'absent context must return no rows'
);

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'partial tenant-only context must return no rows'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'missing purpose context must return no rows'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = 'not-a-uuid';
SET LOCAL engram.site_id = 'also-not-a-uuid';
SET LOCAL engram.actor_id = '';
SET LOCAL engram.purpose = '';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'malformed and empty context must fail closed without raising'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000002';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'wrong tenant must return no rows'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000103';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000203';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.assert_true(
    NOT EXISTS (
        SELECT 1 FROM engram.events
        WHERE event_id = '01900000-0000-7000-8000-000000000401'
    )
    AND EXISTS (
        SELECT 1 FROM engram.events
        WHERE event_id = '01900000-0000-7000-8000-000000000408'
    ),
    'same-tenant site context must expose only its own site row'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'inspection';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'wrong purpose must return no rows'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 1 FROM engram.events),
    'complete matching context must see exactly its row'
);
COMMIT;
RESET ROLE;
SELECT pg_temp.assert_true(
    NOT has_table_privilege(
        'engram_app',
        'engram.sync_control_audit_events',
        'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_app',
        'engram.sync_control_requests',
        'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_app',
        'engram.sync_control_outcomes',
        'INSERT'
    )
    AND NOT has_function_privilege(
        'engram_app',
        'engram.sync_control_request_hash(uuid,uuid,uuid,uuid,uuid,uuid,bytea,text,text,text,timestamptz,timestamptz,text,uuid,text)',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_app',
        'engram.guard_sync_control_audit_event()',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_app',
        'engram.guard_sync_control_request_audit()',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_app',
        'engram.guard_sync_control_outcome_transition()',
        'EXECUTE'
    ),
    'the general application role must not mint sync-control facts'
);
SELECT pg_temp.assert_true(
    NOT has_table_privilege(
        'engram_readonly',
        'engram.sync_control_audit_events',
        'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_readonly',
        'engram.sync_control_requests',
        'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_readonly',
        'engram.sync_control_outcomes',
        'INSERT'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.sync_control_request_hash(uuid,uuid,uuid,uuid,uuid,uuid,bytea,text,text,text,timestamptz,timestamptz,text,uuid,text)',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.guard_sync_control_audit_event()',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.guard_sync_control_request_audit()',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.guard_sync_control_outcome_transition()',
        'EXECUTE'
    ),
    'the read-only role must not mint or directly invoke sync-control facts'
);
-- The behavioral fixture temporarily grants the future authenticated writer's
-- narrow capabilities after the committed ACL matrix has been verified.
GRANT INSERT ON engram.sync_control_audit_events TO engram_app;
GRANT INSERT ON engram.sync_control_requests TO engram_app;
GRANT SELECT, INSERT ON engram.sync_control_outcomes TO engram_app;
GRANT EXECUTE ON FUNCTION engram.sync_control_request_hash(
    uuid, uuid, uuid, uuid, uuid, uuid, bytea, text, text, text,
    timestamptz, timestamptz, text, uuid, text
) TO engram_app;
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.purpose = 'maintenance';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
INSERT INTO engram.hub_sync_heads (
    tenant_id, site_id, robot_id, robot_boot_id,
    active_session_id, active_session_epoch, current_cursor_token,
    cursor_receipt_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e04', 1,
    decode(repeat('e4', 32), 'hex'),
    '01900000-0000-7000-8000-000000000e08',
    ARRAY['maintenance']
);
INSERT INTO engram.hub_sync_sessions (
    tenant_id, site_id, robot_id, robot_boot_id,
    session_id, session_epoch, selected_protocol_version, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e04', 1,
    '1.0.0-draft.1', ARRAY['maintenance']
);
INSERT INTO engram.hub_sync_checkpoints (
    tenant_id, site_id, robot_id, robot_boot_id,
    cursor_token, cursor_receipt_id,
    created_by_session_id, created_by_session_epoch, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    decode(repeat('e4', 32), 'hex'),
    '01900000-0000-7000-8000-000000000e08',
    '01900000-0000-7000-8000-000000000e04', 1,
    ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.sync_control_requests (
            control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
            requested_by, trace_id, lane, command_type, reason, requested_at,
            expires_at, authorization_profile, audit_event_id, purpose,
            purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000204',
            decode(repeat('a1', 16), 'hex'),
            'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'maintenance window',
            '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
            'engram.local-sync-control-capability/v1',
            '01900000-0000-7000-8000-000000000e02',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_audit_events (
            audit_event_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, requested_by, trace_id, lane, command_type, reason,
            requested_at, expires_at, authorization_profile,
            authorization_result, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e12',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e11',
            '01900000-0000-7000-8000-000000000201',
            decode(repeat('a1', 16), 'hex'),
            'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'wrong requesting actor',
            '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
            'engram.local-sync-control-capability/v1', 'AUTHORIZED',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_audit_events (
            audit_event_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, requested_by, trace_id, lane, command_type, reason,
            requested_at, expires_at, authorization_profile,
            authorization_result, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e14',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d02',
            '01900000-0000-7000-8000-000000000e13',
            '01900000-0000-7000-8000-000000000204',
            decode(repeat('a1', 16), 'hex'),
            'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'unknown robot boot',
            '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
            'engram.local-sync-control-capability/v1', 'AUTHORIZED',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.sync_control_audit_events (
    audit_event_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, requested_by, trace_id, lane, command_type, reason,
    requested_at, expires_at, authorization_profile, authorization_result,
    purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e02',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e01',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a1', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'maintenance window',
    '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
    'engram.local-sync-control-capability/v1', 'AUTHORIZED',
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.sync_control_requests (
            control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
            requested_by, trace_id, lane, command_type, reason, requested_at,
            expires_at, authorization_profile, audit_event_id, purpose,
            purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000204',
            decode(repeat('a1', 16), 'hex'),
            'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'changed window',
            '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
            'engram.local-sync-control-capability/v1',
            '01900000-0000-7000-8000-000000000e02',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.sync_control_requests (
    control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
    requested_by, trace_id, lane, command_type, reason, requested_at, expires_at,
    authorization_profile, audit_event_id, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e01',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a1', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'maintenance window',
    '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
    'engram.local-sync-control-capability/v1',
    '01900000-0000-7000-8000-000000000e02',
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.assert_true(
    EXISTS (
        SELECT 1
        FROM engram.sync_control_requests
        WHERE control_request_id = '01900000-0000-7000-8000-000000000e01'
          AND audit_event_id = '01900000-0000-7000-8000-000000000e02'
    ),
    'a sync control request must become visible only with its exact prior audit'
);
SELECT pg_temp.expect_error(
    '23505',
    $statement$
        INSERT INTO engram.sync_control_requests (
            control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
            requested_by, trace_id, lane, command_type, reason, requested_at,
            expires_at, authorization_profile, audit_event_id, purpose,
            purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000204',
            decode(repeat('a1', 16), 'hex'),
            'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'maintenance window',
            '2026-08-17T00:00:00Z', '2026-08-17T00:05:00Z',
            'engram.local-sync-control-capability/v1',
            '01900000-0000-7000-8000-000000000e02',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, session_id,
            session_epoch, directive_id, directive_revision, ack_message_id,
            ack_operation_digest, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e03',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'APPLIED', '2026-08-17T00:01:00Z',
            '01900000-0000-7000-8000-000000000e04', 1,
            '01900000-0000-7000-8000-000000000e05', 1,
            '01900000-0000-7000-8000-000000000e06',
            decode(repeat('e3', 32), 'hex'),
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e07',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'EXPIRED', '2026-08-17T00:04:00Z',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, session_id,
            session_epoch, directive_id, directive_revision,
            purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e14',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'DISPATCHED', '2026-08-17T00:05:00Z',
            '01900000-0000-7000-8000-000000000e04', 1,
            '01900000-0000-7000-8000-000000000e05', 1,
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id, session_epoch,
    directive_id, directive_revision, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e03',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e01',
    decode(repeat('a1', 16), 'hex'),
    'DISPATCHED', '2026-08-17T00:01:00Z',
    '01900000-0000-7000-8000-000000000e04', 1,
    '01900000-0000-7000-8000-000000000e05', 1,
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, session_id,
            session_epoch, directive_id, directive_revision,
            purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e15',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'DISPATCHED', '2026-08-17T00:01:30Z',
            '01900000-0000-7000-8000-000000000e04', 1,
            '01900000-0000-7000-8000-000000000e05', 1,
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, session_id,
            session_epoch, directive_id, directive_revision, ack_message_id,
            ack_operation_digest, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e09',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'APPLIED', '2026-08-17T00:00:30Z',
            '01900000-0000-7000-8000-000000000e04', 1,
            '01900000-0000-7000-8000-000000000e05', 1,
            '01900000-0000-7000-8000-000000000e06',
            decode(repeat('e3', 32), 'hex'),
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id, session_epoch,
    directive_id, directive_revision, ack_message_id,
    ack_operation_digest, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e09',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e01',
    decode(repeat('a1', 16), 'hex'),
    'APPLIED', '2026-08-17T00:02:00Z',
    '01900000-0000-7000-8000-000000000e04', 1,
    '01900000-0000-7000-8000-000000000e05', 1,
    '01900000-0000-7000-8000-000000000e06',
    decode(repeat('e3', 32), 'hex'),
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.sync_control_outcomes (
            outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
            control_request_id, trace_id, status, observed_at, session_id,
            session_epoch, directive_id, directive_revision, ack_message_id,
            ack_operation_digest, reason_code, purpose, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000e16',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000d01',
            '01900000-0000-7000-8000-000000000e01',
            decode(repeat('a1', 16), 'hex'),
            'REJECTED', '2026-08-17T00:03:00Z',
            '01900000-0000-7000-8000-000000000e04', 1,
            '01900000-0000-7000-8000-000000000e05', 1,
            '01900000-0000-7000-8000-000000000e17',
            decode(repeat('e4', 32), 'hex'), 'ALREADY_TERMINAL',
            'maintenance', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id, session_epoch,
    directive_id, directive_revision, ack_message_id,
    ack_operation_digest, reason_code, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e1a',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e01',
    decode(repeat('a1', 16), 'hex'),
    'CONFLICT', '2026-08-17T00:04:00Z',
    '01900000-0000-7000-8000-000000000e04', 1,
    '01900000-0000-7000-8000-000000000e05', 1,
    '01900000-0000-7000-8000-000000000e1b',
    decode(repeat('e5', 32), 'hex'), 'LATE_CONFLICT',
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.assert_true(
    (SELECT array_agg(status ORDER BY observed_at, outcome_id)
       FROM engram.sync_control_outcomes
      WHERE control_request_id = '01900000-0000-7000-8000-000000000e01')
        = ARRAY['DISPATCHED', 'APPLIED', 'CONFLICT']
    AND (
        SELECT count(*) = 1
        FROM engram.sync_control_outcomes
        WHERE control_request_id = '01900000-0000-7000-8000-000000000e01'
          AND status = 'APPLIED'
    ),
    'a conflict is diagnostic and cannot replace the primary terminal result'
);
INSERT INTO engram.sync_control_audit_events (
    audit_event_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, requested_by, trace_id, lane, command_type, reason,
    requested_at, expires_at, authorization_profile, authorization_result,
    purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e18',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e17',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a2', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'second maintenance window',
    '2026-08-17T01:00:00Z', '2026-08-17T01:05:00Z',
    'engram.local-sync-control-capability/v1', 'AUTHORIZED',
    'maintenance', ARRAY['maintenance']
);
INSERT INTO engram.sync_control_requests (
    control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
    requested_by, trace_id, lane, command_type, reason, requested_at, expires_at,
    authorization_profile, audit_event_id, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e17',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a2', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'second maintenance window',
    '2026-08-17T01:00:00Z', '2026-08-17T01:05:00Z',
    'engram.local-sync-control-capability/v1',
    '01900000-0000-7000-8000-000000000e18',
    'maintenance', ARRAY['maintenance']
);
-- The accepted Draft writer emits only one directive revision per session.
-- Keep this independent SUPERSEDED-history fixture in its own retained
-- session instead of manufacturing a second revision in session e04.
INSERT INTO engram.hub_sync_sessions (
    tenant_id, site_id, robot_id, robot_boot_id,
    session_id, session_epoch, selected_protocol_version, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e26', 2,
    '1.0.0-draft.1', ARRAY['maintenance']
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e19',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e17',
    decode(repeat('a2', 16), 'hex'),
    'EXPIRED', '2026-08-17T01:05:00Z',
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.assert_true(
    EXISTS (
        SELECT 1
        FROM engram.sync_control_outcomes
        WHERE control_request_id = '01900000-0000-7000-8000-000000000e17'
          AND status = 'EXPIRED'
    ),
    'an unactioned request may expire exactly at its deadline'
);
INSERT INTO engram.sync_control_audit_events (
    audit_event_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, requested_by, trace_id, lane, command_type, reason,
    requested_at, expires_at, authorization_profile, authorization_result,
    purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e20',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e21',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a3', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'superseded maintenance window',
    '2026-08-17T02:00:00Z', '2026-08-17T02:05:00Z',
    'engram.local-sync-control-capability/v1', 'AUTHORIZED',
    'maintenance', ARRAY['maintenance']
);
INSERT INTO engram.sync_control_requests (
    control_request_id, tenant_id, site_id, robot_id, robot_boot_id,
    requested_by, trace_id, lane, command_type, reason, requested_at,
    expires_at, authorization_profile, audit_event_id, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e21',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000204',
    decode(repeat('a3', 16), 'hex'),
    'EVIDENCE', 'PAUSE_EVIDENCE_UPLOAD', 'superseded maintenance window',
    '2026-08-17T02:00:00Z', '2026-08-17T02:05:00Z',
    'engram.local-sync-control-capability/v1',
    '01900000-0000-7000-8000-000000000e20',
    'maintenance', ARRAY['maintenance']
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id,
    session_epoch, directive_id, directive_revision, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e22',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e21',
    decode(repeat('a3', 16), 'hex'),
    'DISPATCHED', '2026-08-17T02:01:00Z',
    '01900000-0000-7000-8000-000000000e26', 2,
    '01900000-0000-7000-8000-000000000e23', 1,
    'maintenance', ARRAY['maintenance']
);
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id,
    session_epoch, directive_id, directive_revision, ack_message_id,
    ack_operation_digest, purpose, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000e24',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000e21',
    decode(repeat('a3', 16), 'hex'),
    'SUPERSEDED', '2026-08-17T02:02:00Z',
    '01900000-0000-7000-8000-000000000e26', 2,
    '01900000-0000-7000-8000-000000000e23', 1,
    '01900000-0000-7000-8000-000000000e25',
    decode(repeat('e6', 32), 'hex'),
    'maintenance', ARRAY['maintenance']
);
SELECT pg_temp.assert_true(
    (SELECT array_agg(status ORDER BY observed_at, outcome_id)
       FROM engram.sync_control_outcomes
      WHERE control_request_id = '01900000-0000-7000-8000-000000000e21')
        = ARRAY['DISPATCHED', 'SUPERSEDED']
    AND (
        SELECT count(DISTINCT trace_id) = 1
        FROM engram.sync_control_outcomes
        WHERE control_request_id = '01900000-0000-7000-8000-000000000e21'
    ),
    'a protocol supersession remains a trace-bound terminal fact'
);
COMMIT;

RESET ROLE;
REVOKE INSERT ON engram.sync_control_audit_events FROM engram_app;
REVOKE INSERT ON engram.sync_control_requests FROM engram_app;
REVOKE SELECT, INSERT ON engram.sync_control_outcomes FROM engram_app;
GRANT SELECT (
    outcome_id,
    tenant_id,
    site_id,
    robot_id,
    robot_boot_id,
    control_request_id,
    status,
    observed_at,
    reason_code,
    purpose,
    purpose_scope
) ON engram.sync_control_outcomes TO engram_app;
REVOKE EXECUTE ON FUNCTION engram.sync_control_request_hash(
    uuid, uuid, uuid, uuid, uuid, uuid, bytea, text, text, text,
    timestamptz, timestamptz, text, uuid, text
) FROM engram_app;
SET ROLE engram_app;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'inspection';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.sync_control_audit_events)
    AND (SELECT count(*) = 0 FROM engram.sync_control_requests)
    AND (SELECT count(outcome_id) = 0 FROM engram.sync_control_outcomes),
    'sync control facts must remain hidden from a same-site wrong purpose'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000002';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000102';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000202';
SET LOCAL engram.purpose = 'inspection';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.sync_control_audit_events)
    AND (SELECT count(*) = 0 FROM engram.sync_control_requests)
    AND (SELECT count(outcome_id) = 0 FROM engram.sync_control_outcomes),
    'sync control audit, request, and outcome rows must remain RLS-hidden'
);
ROLLBACK;

BEGIN;
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'SET LOCAL context must not bleed into the next pooled transaction'
);
ROLLBACK;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.event_quarantine (
            tenant_id, site_id, claimed_source_actor_id, protobuf,
            wire_sha256, reason_code, claimed_privacy_class,
            claimed_retention_class, privacy_class, retention_class,
            admission_scope, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000299',
            decode('01', 'hex'), digest(decode('01', 'hex'), 'sha256'),
            'UNKNOWN_SCHEMA', 'PUBLIC', 'DELETE_ON_COMPLETION',
            'PUBLIC', 'AUDIT_REQUIRED', 'local-development-only',
            ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.event_quarantine (
            tenant_id, site_id, claimed_source_actor_id, protobuf,
            wire_sha256, reason_code, claimed_privacy_class,
            claimed_retention_class, privacy_class, retention_class,
            admission_scope, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000299',
            decode('02', 'hex'), digest(decode('02', 'hex'), 'sha256'),
            'UNKNOWN_SCHEMA', 'PUBLIC', 'DELETE_ON_COMPLETION',
            'SAFETY_CRITICAL', 'DELETE_ON_COMPLETION',
            'local-development-only', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, observed_at,
            clock_uncertainty_ms, hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000403',
            '01900000-0000-7000-8000-000000000002',
            '01900000-0000-7000-8000-000000000102',
            '01900000-0000-7000-8000-000000000202',
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-b', 'UTF8'), 0,
            'engram.test.cross_scope', '1', decode('03', 'hex'),
            decode(repeat('33', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['inspection']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.entities
        SET tenant_id = '01900000-0000-7000-8000-000000000002',
            site_id = '01900000-0000-7000-8000-000000000102'
        WHERE entity_id = '01900000-0000-7000-8000-000000000301'
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.entities
        SET purpose_scope = ARRAY['inspection']
        WHERE entity_id = '01900000-0000-7000-8000-000000000301'
    $statement$
);
ROLLBACK;

BEGIN;
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'a failed cross-scope transaction must leave the pooled session context-free'
);
ROLLBACK;
RESET ROLE;

SET ROLE engram_readonly;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.assert_true(
    (SELECT count(*) = 1 FROM engram.events),
    'readonly role must read only the matching tenant/site/purpose row'
);
ROLLBACK;
RESET ROLE;

SET ROLE engram_owner;
SELECT pg_temp.assert_true(
    (SELECT count(*) = 0 FROM engram.events),
    'FORCE RLS must also default-deny the NOLOGIN object owner'
);
SELECT pg_temp.expect_error(
    '55000',
    'TRUNCATE engram.audit_events'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.entities'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.action_outcomes'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.sync_control_audit_events'
);
SELECT pg_temp.expect_error(
    '55000',
    'UPDATE engram.sync_control_audit_events SET reason = reason'
);
SELECT pg_temp.expect_error(
    '55000',
    'TRUNCATE engram.sync_control_audit_events CASCADE'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.sync_control_requests'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.sync_control_outcomes'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.commitments'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.tenants'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.evidence_objects'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.evidence_segments'
);
SELECT pg_temp.expect_error(
    '55000',
    'DELETE FROM engram.action_outcome_evidence'
);
SELECT pg_temp.expect_error(
    '55000',
    'UPDATE engram_meta.schema_migrations SET checksum = checksum'
);
RESET ROLE;

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.evidence_objects (
            evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size,
            sha256, created_at, encrypted, key_reference, retention_class,
            privacy_class, source_actor_id, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000b01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            'DOCUMENT', 's3://engram/test', 'application/octet-stream', 1,
            decode(repeat('bb', 32), 'hex'), '2026-08-04T00:00:00Z', true,
            NULL, 'AUDIT_REQUIRED', 'SITE_INTERNAL',
            '01900000-0000-7000-8000-000000000201', ARRAY['maintenance']
        )
    $statement$
);

INSERT INTO engram.evidence_objects (
    evidence_id, tenant_id, site_id, kind, uri, mime_type, byte_size, sha256,
    created_at, retention_class, privacy_class, source_actor_id, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000b02',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'TELEMETRY', 's3://engram/site-a/telemetry', 'application/octet-stream',
        8, decode(repeat('b2', 32), 'hex'), '2026-08-04T00:00:00Z',
        'AUDIT_REQUIRED', 'SITE_INTERNAL',
        '01900000-0000-7000-8000-000000000201', ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000b04',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000103',
        'TELEMETRY', 's3://engram/site-a2/telemetry', 'application/octet-stream',
        8, decode(repeat('b4', 32), 'hex'), '2026-08-04T00:00:00Z',
        'AUDIT_REQUIRED', 'SITE_INTERNAL',
        '01900000-0000-7000-8000-000000000203', ARRAY['maintenance']
    );
INSERT INTO engram.evidence_segments (
    evidence_segment_id, tenant_id, site_id, evidence_id, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000b03',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000b02', ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000b05',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000103',
        '01900000-0000-7000-8000-000000000b04', ARRAY['maintenance']
    );

SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
-- new targetless MERGED entity must fail
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.entities (
            entity_id, tenant_id, site_id, entity_type, display_name, status,
            privacy_scope, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000313',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            'OBJECT', 'History-free merge', 'MERGED',
            ARRAY['site'], ARRAY['maintenance']
        )
    $statement$
);
-- EntityAlias hidden parent must fail
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.entity_aliases (
            alias_id, tenant_id, site_id, entity_id, alias_kind, alias_value,
            valid_time, source_event_id, version, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000001031',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000303',
            'LABEL', 'hidden parent',
            tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401', 1,
            ARRAY['maintenance']
        )
    $statement$
);
-- registry headers must be exact single current purpose
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.identity_hypotheses (
            hypothesis_id, tenant_id, site_id, observed_entity_id,
            observation_event_id, proposed_by_actor_id, status,
            probability_tolerance, automatic_merge_threshold,
            automatic_merge_tolerance, expected_candidate_count,
            expected_evidence_segment_count, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000001002',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301',
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201',
            'UNRESOLVED', 0.000001, 0.8, 0.000001, 2, 1,
            ARRAY['maintenance', 'inspection']
        )
    $statement$
);
INSERT INTO engram.entities (
    entity_id, tenant_id, site_id, entity_type, display_name, status,
    privacy_scope, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000311',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'OBJECT', 'Registry target one', 'ACTIVE',
        ARRAY['site'], ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000312',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        'OBJECT', 'Registry target two', 'ACTIVE',
        ARRAY['site'], ARRAY['maintenance']
    );
INSERT INTO engram.identity_hypotheses (
    hypothesis_id, tenant_id, site_id, observed_entity_id,
    observation_event_id, proposed_by_actor_id, status,
    probability_tolerance, automatic_merge_threshold,
    automatic_merge_tolerance, expected_candidate_count,
    expected_evidence_segment_count, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000001001',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000301',
    '01900000-0000-7000-8000-000000000401',
    '01900000-0000-7000-8000-000000000201',
    'UNRESOLVED', 0.000001, 0.8, 0.000001, 2, 1,
    ARRAY['maintenance']
);
INSERT INTO engram.identity_hypothesis_candidates (
    candidate_id, tenant_id, site_id, hypothesis_id,
    candidate_entity_id, new_entity, probability, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000001011',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000001001',
        '01900000-0000-7000-8000-000000000311', false, 0.9,
        ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000001012',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000001001',
        NULL, true, 0.1, ARRAY['maintenance']
    );
INSERT INTO engram.identity_hypothesis_evidence_segments (
    tenant_id, site_id, hypothesis_id, evidence_segment_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000001001',
    '01900000-0000-7000-8000-000000000b03', ARRAY['maintenance']
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
-- post-seal aggregate member append must fail
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.identity_hypothesis_candidates (
            candidate_id, tenant_id, site_id, hypothesis_id,
            candidate_entity_id, new_entity, probability, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000001013',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000001001',
            '01900000-0000-7000-8000-000000000312', false, 0.1,
            ARRAY['maintenance']
        )
    $statement$
);
-- projection transition without matching history must fail
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        UPDATE engram.entities
        SET status = 'MERGED',
            merge_target_entity_id = '01900000-0000-7000-8000-000000000311'
        WHERE entity_id = '01900000-0000-7000-8000-000000000301'
    $statement$
);
-- claim purpose must remain within referenced Entity purpose
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000001022',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000311',
            'registry_test', 'value', tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201',
            'HUMAN', 'test-v1', 0.8,
            ARRAY['maintenance', 'inspection'], 'SITE_INTERNAL'
        )
    $statement$
);
ROLLBACK;
RESET ROLE;

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.entity_aliases (
            alias_id, tenant_id, site_id, entity_id, alias_kind, alias_value,
            valid_time, source_event_id, version, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000f01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'LABEL', 'object a',
            tstzrange(NULL, '2026-08-05 UTC', '()'),
            '01900000-0000-7000-8000-000000000401', 1,
            ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000606',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in', 'cabinet',
            tstzrange('2026-08-04 UTC', '2026-08-05 UTC', '[]'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, scope_time, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000607',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in', 'cabinet',
            tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'],
            tstzrange(NULL, '2026-08-05 UTC', '()'), 'SITE_INTERNAL'
        )
    $statement$
);

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            extension_value, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000608',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'structured',
            'null'::jsonb, tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            extension_value, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000609',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'structured',
            '[]'::jsonb, tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            extension_value, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-00000000060a',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'structured',
            '1'::jsonb, tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
INSERT INTO engram.claims (
    claim_id, tenant_id, site_id, subject_entity_id, predicate,
    value_kind, value_protobuf, value_sha256, extension_value,
    valid_time, valid_from_seconds, valid_from_nanos,
    source_event_id, proposed_by_actor_id, proposer_type, proposer_version,
    initial_confidence, purpose_scope, privacy_class, append_request_sha256
) VALUES (
    '01900000-0000-7000-8000-00000000060b',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000301', 'structured',
    'JSON', decode('01', 'hex'), digest(decode('01', 'hex'), 'sha256'),
    '{"key":"value"}'::jsonb,
    tstzrange('2026-08-04 UTC', NULL, '[)'), 1785801600, 0,
    '01900000-0000-7000-8000-000000000401',
    '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
    0.8, ARRAY['maintenance'], 'SITE_INTERNAL',
    decode(repeat('a1', 32), 'hex')
);
COMMIT;
RESET ROLE;

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, robot_id,
            observed_at, clock_uncertainty_ms, hlc_physical_ms, hlc_logical,
            hlc_node_id, hlc_source_clock_uncertainty_ms, event_type,
            schema_version, payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000404',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000201',
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.partial_sequence', '1', decode('04', 'hex'),
            decode(repeat('44', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, observed_at,
            clock_uncertainty_ms, hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '550e8400-e29b-41d4-a716-446655440000',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.uuid4', '1', decode('04', 'hex'),
            decode(repeat('44', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, observed_at,
            clock_uncertainty_ms, hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '00000000-0000-0000-0000-000000000000',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.nil_uuid', '1', decode('04', 'hex'),
            decode(repeat('44', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, observed_at,
            clock_uncertainty_ms, hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000405',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.short_hash', '1', decode('05', 'hex'),
            decode('00', 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);

INSERT INTO engram.events (
    event_id, tenant_id, site_id, source_actor_id, robot_id, robot_boot_id,
    source_sequence, observed_at, clock_uncertainty_ms, hlc_physical_ms,
    hlc_logical, hlc_node_id, hlc_source_clock_uncertainty_ms, event_type,
    schema_version, payload, content_hash, privacy_class, retention_class,
    purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000406',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000501',
    18446744073709551615,
    '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
    convert_to('robot-a', 'UTF8'), 0,
    'engram.test.sequence', '1', decode('06', 'hex'),
    decode(repeat('66', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
    ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23505',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, robot_id,
            robot_boot_id, source_sequence, observed_at, clock_uncertainty_ms,
            hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000407',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000501', 18446744073709551615,
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.duplicate_sequence', '1', decode('07', 'hex'),
            decode(repeat('77', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.events (
            event_id, tenant_id, site_id, source_actor_id, robot_id,
            robot_boot_id, source_sequence, observed_at, clock_uncertainty_ms,
            hlc_physical_ms, hlc_logical, hlc_node_id,
            hlc_source_clock_uncertainty_ms, event_type, schema_version,
            payload, content_hash, privacy_class,
            retention_class, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-00000000040a',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000501', 18446744073709551616,
            '2026-08-04T00:00:00Z', 0, 1785801600000, 0,
            convert_to('robot-a', 'UTF8'), 0,
            'engram.test.sequence_overflow', '1', decode('0a', 'hex'),
            decode(repeat('aa', 32), 'hex'), 'SITE_INTERNAL', 'AUDIT_REQUIRED',
            ARRAY['maintenance']
        )
    $statement$
);

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, scalar_integer, valid_time, source_event_id,
            proposed_by_actor_id, proposer_type, proposer_version,
            initial_confidence, purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000601',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in',
            'cabinet', 1, tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000604',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in',
            'cabinet', tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', ' MODEL ', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000602',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in',
            'cabinet', tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'MODEL', 'test-v1',
            0.8, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.claims (
            claim_id, tenant_id, site_id, subject_entity_id, predicate,
            scalar_text, valid_time, source_event_id, proposed_by_actor_id,
            proposer_type, proposer_version, initial_confidence,
            purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000603',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in',
            'cabinet', tstzrange('2026-08-04 UTC', NULL, '[)'),
            '01900000-0000-7000-8000-000000000401',
            '01900000-0000-7000-8000-000000000201', 'HUMAN', 'test-v1',
            1.1, ARRAY['maintenance'], 'SITE_INTERNAL'
        )
    $statement$
);

-- Exercise the existing positive fixture through an explicitly scoped writer;
-- deferred source guards do not inherit an earlier transaction's context.
BEGIN;
SET LOCAL ROLE engram_app;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
INSERT INTO engram.beliefs_current (
    belief_id, tenant_id, site_id, subject_entity_id, predicate,
    probability, status, valid_time, computed_at, projection_version,
    adjudicator_version, purpose_scope, privacy_class
) VALUES (
    '01900000-0000-7000-8000-000000000702',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000301', 'located_in', 0.7,
    'PROVISIONAL', tstzrange('2026-08-04 UTC', NULL, '[)'), now(),
    'projection-v1', 'adjudicator-v1', ARRAY['maintenance'], 'SITE_INTERNAL'
);
COMMIT;

SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.beliefs_current (
            belief_id, tenant_id, site_id, subject_entity_id, predicate,
            probability, status, valid_time, computed_at, projection_version,
            adjudicator_version, purpose_scope, privacy_class
        ) VALUES (
            '01900000-0000-7000-8000-000000000701',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000301', 'located_in', 1.1,
            'PROVISIONAL', tstzrange('2026-08-04 UTC', NULL, '[)'), now(),
            'projection-v1', 'adjudicator-v1', ARRAY['maintenance'],
            'SITE_INTERNAL'
        )
    $statement$
);

INSERT INTO engram.action_proposals (
    action_proposal_id, tenant_id, site_id, robot_id, skill, parameters,
    expected_effects, planner_version, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000801',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000201',
        'pick', '{}'::jsonb, '[]'::jsonb, 'planner-v1', ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000802',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000201',
        'place', '{}'::jsonb, '[]'::jsonb, 'planner-v1', ARRAY['maintenance']
    );
-- Legacy history must use the visible current parent under the app role.
BEGIN;
SET LOCAL ROLE engram_app;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
INSERT INTO engram.belief_history (
    belief_history_id, belief_id, tenant_id, site_id, snapshot,
    projection_version, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000d01',
    '01900000-0000-7000-8000-000000000702',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '{"probability": 0.7}'::jsonb, 'projection-v1', ARRAY['maintenance']
);
COMMIT;
INSERT INTO engram.action_proposal_beliefs (
    tenant_id, site_id, action_proposal_id, belief_id, belief_history_id,
    purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000801',
    '01900000-0000-7000-8000-000000000702',
    '01900000-0000-7000-8000-000000000d01', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.action_proposal_beliefs (
            tenant_id, site_id, action_proposal_id, belief_id,
            belief_history_id, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000802',
            '01900000-0000-7000-8000-000000000703',
            '01900000-0000-7000-8000-000000000d01', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.authorization_decisions (
    decision_id, tenant_id, site_id, action_proposal_id, policy_result,
    authority_result, memtrust_result, final_decision, reason_codes, risk_group,
    risk_budget, risk_upper_bound, validity_estimates, expires_at,
    policy_version, authority_epoch, purpose_scope
) VALUES
    (
        '01900000-0000-7000-8000-000000000901',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000801',
        'ALLOW', 'ALLOW', 'ALLOW', 'USE', ARRAY['TEST'], 'LOW', 0.2, 0.1,
        '[]'::jsonb,
        '2026-08-05T00:00:00Z', 'policy-v1', 1, ARRAY['maintenance']
    ),
    (
        '01900000-0000-7000-8000-000000000902',
        '01900000-0000-7000-8000-000000000001',
        '01900000-0000-7000-8000-000000000101',
        '01900000-0000-7000-8000-000000000802',
        'ALLOW', 'ALLOW', 'ALLOW', 'USE', ARRAY['TEST'], 'LOW', 0.2, 0.1,
        '[]'::jsonb,
        '2026-08-05T00:00:00Z', 'policy-v1', 1, ARRAY['maintenance']
    );
SELECT pg_temp.expect_error(
    '22P02',
    $statement$
        INSERT INTO engram.authorization_decisions (
            decision_id, tenant_id, site_id, action_proposal_id, policy_result,
            authority_result, memtrust_result, final_decision, reason_codes,
            risk_group, risk_budget, risk_upper_bound, validity_estimates,
            expires_at, policy_version, authority_epoch, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000903',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000801',
            'ALLOW', 'ALLOW', 'ALLOW', 'USE', ARRAY['TEST'], 'NOT_A_RISK',
            0.2, 0.1, '[]'::jsonb, '2026-08-05T00:00:00Z', 'policy-v1',
            1, ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.authorization_decisions (
            decision_id, tenant_id, site_id, action_proposal_id, policy_result,
            authority_result, memtrust_result, final_decision, reason_codes,
            risk_group, risk_budget, risk_upper_bound, validity_estimates,
            expires_at, policy_version, authority_epoch, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000904',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000801',
            'ALLOW', 'ALLOW', 'ALLOW', 'USE', ARRAY['TEST'], 'LOW',
            0.2, 0.1, '{}'::jsonb, '2026-08-05T00:00:00Z', 'policy-v1',
            1, ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.authorization_decisions (
            decision_id, tenant_id, site_id, action_proposal_id, policy_result,
            authority_result, memtrust_result, final_decision, reason_codes,
            risk_group, risk_budget, risk_upper_bound, validity_estimates,
            model_versions, expires_at, policy_version, authority_epoch,
            purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000905',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000801',
            'ALLOW', 'ALLOW', 'ALLOW', 'USE', ARRAY['TEST'], 'LOW',
            0.2, 0.1, '[]'::jsonb, '{}'::jsonb,
            '2026-08-05T00:00:00Z', 'policy-v1', 1, ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.action_outcomes (
            action_outcome_id, tenant_id, site_id, action_proposal_id,
            decision_id, started_at, status, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000a01',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000801',
            '01900000-0000-7000-8000-000000000902',
            '2026-08-04T00:00:00Z', 'STARTED', ARRAY['maintenance']
        )
    $statement$
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.action_outcomes (
            action_outcome_id, tenant_id, site_id, action_proposal_id,
            decision_id, started_at, status,
            robot_telemetry_evidence_segment_id, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000a03',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000801',
            '01900000-0000-7000-8000-000000000901',
            '2026-08-04T00:00:00Z', 'STARTED',
            '01900000-0000-7000-8000-000000000b05', ARRAY['maintenance']
        )
    $statement$
);

INSERT INTO engram.action_outcomes (
    action_outcome_id, tenant_id, site_id, action_proposal_id, decision_id,
    started_at, status, robot_telemetry_evidence_segment_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000a02',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000801',
    '01900000-0000-7000-8000-000000000901',
    '2026-08-04T00:00:00Z', 'STARTED',
    '01900000-0000-7000-8000-000000000b03', ARRAY['maintenance']
);
INSERT INTO engram.action_outcome_evidence (
    tenant_id, site_id, action_outcome_id, evidence_segment_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000a02',
    '01900000-0000-7000-8000-000000000b03', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.action_outcome_evidence (
            tenant_id, site_id, action_outcome_id, evidence_segment_id,
            purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000a02',
            '01900000-0000-7000-8000-000000000b05', ARRAY['maintenance']
        )
    $statement$
);

INSERT INTO engram.procedures (
    tenant_id, site_id, procedure_id, version, goal, source_event_id,
    purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000e01', 'procedure-v1',
    'inspect cabinet', '01900000-0000-7000-8000-000000000401',
    ARRAY['maintenance']
);
SELECT pg_temp.assert_true(
    (
        SELECT
            jsonb_typeof(parameters) = 'array'
            AND jsonb_typeof(preconditions) = 'array'
            AND jsonb_typeof(desired_effects) = 'array'
            AND jsonb_typeof(constraints) = 'array'
            AND jsonb_typeof(skill_slots) = 'array'
            AND jsonb_typeof(checkpoints) = 'array'
            AND jsonb_typeof(failure_recovery) = 'array'
            AND jsonb_typeof(embodiment_requirements) = 'array'
            AND jsonb_typeof(success_statistics) = 'object'
            AND jsonb_typeof(validity_conditions) = 'array'
        FROM engram.procedures
        WHERE procedure_id = '01900000-0000-7000-8000-000000000e01'
    ),
    'ProcedureVersion JSON defaults must match repeated and Struct containers'
);
SELECT pg_temp.expect_error(
    '23514',
    format(
        $format$
            INSERT INTO engram.procedures (
                tenant_id, site_id, procedure_id, version, goal,
                source_event_id, purpose_scope, %I
            ) VALUES (
                '01900000-0000-7000-8000-000000000001',
                '01900000-0000-7000-8000-000000000101',
                '01900000-0000-7000-8000-000000000e02', 'invalid-shape',
                'invalid shape fixture',
                '01900000-0000-7000-8000-000000000401',
                ARRAY['maintenance'], %L::jsonb
            )
        $format$,
        column_name,
        invalid_json
    )
)
FROM (
    VALUES
        ('parameters', '{}'),
        ('preconditions', '{}'),
        ('desired_effects', '{}'),
        ('constraints', '{}'),
        ('skill_slots', '{}'),
        ('checkpoints', '{}'),
        ('failure_recovery', '{}'),
        ('embodiment_requirements', '{}'),
        ('success_statistics', '[]'),
        ('validity_conditions', '{}')
) AS invalid_shapes (column_name, invalid_json);

INSERT INTO engram.procedure_demonstrations (
    tenant_id, site_id, procedure_id, procedure_version,
    evidence_segment_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000e01', 'procedure-v1',
    '01900000-0000-7000-8000-000000000b03', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.procedure_demonstrations (
            tenant_id, site_id, procedure_id, procedure_version,
            evidence_segment_id, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000e01', 'procedure-v1',
            '01900000-0000-7000-8000-000000000b05', ARRAY['maintenance']
        )
    $statement$
);
INSERT INTO engram.procedure_source_outcomes (
    tenant_id, site_id, procedure_id, procedure_version,
    action_outcome_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000e01', 'procedure-v1',
    '01900000-0000-7000-8000-000000000a02', ARRAY['maintenance']
);
INSERT INTO engram.commitments (
    commitment_id, tenant_id, site_id, requested_by, beneficiary, purpose,
    requested_effect, priority, created_event_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000c01',
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-000000000301',
    'inspect cabinet', '{}'::jsonb, 4294967295,
    '01900000-0000-7000-8000-000000000401', ARRAY['maintenance']
);
SELECT pg_temp.expect_error(
    '23503',
    $statement$
        INSERT INTO engram.commitments (
            commitment_id, tenant_id, site_id, requested_by, beneficiary,
            purpose, requested_effect, created_event_id, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000c02',
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-000000000303',
            'cross-site beneficiary', '{}'::jsonb,
            '01900000-0000-7000-8000-000000000401', ARRAY['maintenance']
        )
    $statement$
);

SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
UPDATE engram.entities
SET display_name = 'Object A resolved'
WHERE entity_id = '01900000-0000-7000-8000-000000000301';
UPDATE engram.beliefs_current
SET probability = 0.8, computed_at = clock_timestamp()
WHERE belief_id = '01900000-0000-7000-8000-000000000702';
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.action_outcomes
        SET ended_at = '2026-08-04T00:01:00Z', status = 'SUCCEEDED'
        WHERE action_outcome_id = '01900000-0000-7000-8000-000000000a02'
    $statement$
);
UPDATE engram.commitments
SET assigned_to = '01900000-0000-7000-8000-000000000201',
    status = 'IN_PROGRESS'
WHERE commitment_id = '01900000-0000-7000-8000-000000000c01';
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.entities
        SET entity_id = '01900000-0000-7000-8000-000000000304'
        WHERE entity_id = '01900000-0000-7000-8000-000000000301'
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.beliefs_current
        SET subject_entity_id = '01900000-0000-7000-8000-000000000303'
        WHERE belief_id = '01900000-0000-7000-8000-000000000702'
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.action_outcomes
        SET decision_id = '01900000-0000-7000-8000-000000000902'
        WHERE action_outcome_id = '01900000-0000-7000-8000-000000000a02'
    $statement$
);
SELECT pg_temp.expect_error(
    '42501',
    $statement$
        UPDATE engram.commitments
        SET requested_effect = '{"changed": true}'::jsonb
        WHERE commitment_id = '01900000-0000-7000-8000-000000000c01'
    $statement$
);
COMMIT;
RESET ROLE;

SET ROLE engram_owner;
SELECT set_config('engram.tenant_id', '01900000-0000-7000-8000-000000000001', false);
SELECT set_config('engram.site_id', '01900000-0000-7000-8000-000000000101', false);
SELECT set_config('engram.actor_id', '01900000-0000-7000-8000-000000000201', false);
SELECT set_config('engram.purpose', 'maintenance', false);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.tenants
        SET tenant_id = '01900000-0000-7000-8000-000000000003'
        WHERE tenant_id = '01900000-0000-7000-8000-000000000001'
    $statement$
);
RESET ROLE;
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.sites
        SET tenant_id = '01900000-0000-7000-8000-000000000002'
        WHERE site_id = '01900000-0000-7000-8000-000000000101'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.actors
        SET actor_type = 'HUMAN'
        WHERE actor_id = '01900000-0000-7000-8000-000000000201'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.events
        SET observed_at = observed_at + interval '1 second'
        WHERE event_id = '01900000-0000-7000-8000-000000000401'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.entities
        SET entity_id = '01900000-0000-7000-8000-000000000304'
        WHERE entity_id = '01900000-0000-7000-8000-000000000301'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.beliefs_current
        SET predicate = 'rewritten_predicate'
        WHERE belief_id = '01900000-0000-7000-8000-000000000702'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.action_outcomes
        SET decision_id = '01900000-0000-7000-8000-000000000902'
        WHERE action_outcome_id = '01900000-0000-7000-8000-000000000a02'
    $statement$
);
SELECT pg_temp.expect_error(
    '55000',
    $statement$
        UPDATE engram.commitments
        SET created_event_id = '01900000-0000-7000-8000-000000000406'
        WHERE commitment_id = '01900000-0000-7000-8000-000000000c01'
    $statement$
);
RESET engram.tenant_id;
RESET engram.site_id;
RESET engram.actor_id;
RESET engram.purpose;

-- A durable Hub-sync lease can advance only to the next epoch under a new
-- UUIDv7 session. An older session can never be restored as the active head.
BEGIN;
INSERT INTO engram.hub_sync_heads (
    tenant_id, site_id, robot_id, robot_boot_id,
    active_session_id, active_session_epoch, current_cursor_token,
    cursor_receipt_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    '01900000-0000-7000-8000-00000000f101', 1,
    decode(repeat('a1', 32), 'hex'),
    '01900000-0000-7000-8000-00000000f201',
    ARRAY['maintenance']
);
INSERT INTO engram.hub_sync_sessions (
    tenant_id, site_id, robot_id, robot_boot_id,
    session_id, session_epoch, selected_protocol_version, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    '01900000-0000-7000-8000-00000000f101', 1,
    '1.0.0-draft.1', ARRAY['maintenance']
);
INSERT INTO engram.hub_sync_checkpoints (
    tenant_id, site_id, robot_id, robot_boot_id,
    cursor_token, cursor_receipt_id,
    created_by_session_id, created_by_session_epoch, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    decode(repeat('a1', 32), 'hex'),
    '01900000-0000-7000-8000-00000000f201',
    '01900000-0000-7000-8000-00000000f101', 1,
    ARRAY['maintenance']
);
COMMIT;

BEGIN;
INSERT INTO engram.hub_sync_sessions (
    tenant_id, site_id, robot_id, robot_boot_id,
    session_id, session_epoch, selected_protocol_version,
    presented_cursor_token, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    '01900000-0000-7000-8000-00000000f102', 2,
    '1.0.0-draft.1', decode(repeat('a1', 32), 'hex'),
    ARRAY['maintenance']
);
UPDATE engram.hub_sync_heads
SET active_session_id = '01900000-0000-7000-8000-00000000f102',
    active_session_epoch = 2
WHERE tenant_id = '01900000-0000-7000-8000-000000000001'
  AND site_id = '01900000-0000-7000-8000-000000000101'
  AND robot_id = '01900000-0000-7000-8000-000000000201'
  AND robot_boot_id = '01900000-0000-7000-8000-00000000f001';
COMMIT;

SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000201';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        UPDATE engram.hub_sync_heads
        SET active_session_id = '01900000-0000-7000-8000-00000000f101',
            active_session_epoch = 1
        WHERE tenant_id = '01900000-0000-7000-8000-000000000001'
          AND site_id = '01900000-0000-7000-8000-000000000101'
          AND robot_id = '01900000-0000-7000-8000-000000000201'
          AND robot_boot_id = '01900000-0000-7000-8000-00000000f001'
    $statement$
);
SELECT pg_temp.expect_error(
    '23514',
    $statement$
        INSERT INTO engram.hub_sync_sessions (
            tenant_id, site_id, robot_id, robot_boot_id,
            session_id, session_epoch, selected_protocol_version,
            presented_cursor_token, purpose_scope
        ) VALUES (
            '01900000-0000-7000-8000-000000000001',
            '01900000-0000-7000-8000-000000000101',
            '01900000-0000-7000-8000-000000000201',
            '01900000-0000-7000-8000-00000000f001',
            '550e8400-e29b-41d4-a716-446655440000', 3,
            '1.0.0-draft.1', decode(repeat('a1', 32), 'hex'),
            ARRAY['maintenance']
        )
    $statement$
);
UPDATE engram.hub_sync_heads
SET updated_at = clock_timestamp()
WHERE tenant_id = '01900000-0000-7000-8000-000000000001'
  AND site_id = '01900000-0000-7000-8000-000000000101'
  AND robot_id = '01900000-0000-7000-8000-000000000201'
  AND robot_boot_id = '01900000-0000-7000-8000-00000000f001';
COMMIT;
RESET ROLE;

-- The authenticated Pause admission seam writes both immutable facts through
-- one owner-owned function. It never grants the application direct INSERT or
-- hash-helper privileges.
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_admission_created ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f501',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'operator pause for maintenance',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT count(*) = 1 FROM sync_pause_admission_created)
    AND (SELECT admission_result = 'CREATED' FROM sync_pause_admission_created)
    AND (SELECT status = 'PENDING_EDGE_CONTACT' FROM sync_pause_admission_created)
    AND (SELECT outcome_id IS NULL FROM sync_pause_admission_created)
    AND (SELECT control_request_id = '01900000-0000-7000-8000-00000000f501' FROM sync_pause_admission_created)
    AND (SELECT audit_event_id IS NOT NULL FROM sync_pause_admission_created)
    AND (SELECT requested_at = date_trunc('milliseconds', requested_at)
           AND expires_at = date_trunc('milliseconds', expires_at)
           AND expires_at > requested_at
           AND expires_at <= requested_at + interval '10 minutes'
         FROM sync_pause_admission_created),
    'valid Pause admission must return one created pending row with bounded whole-millisecond time'
);
SELECT pg_temp.assert_true(
    (SELECT count(*) = 1
       FROM engram.sync_control_audit_events
      WHERE control_request_id = '01900000-0000-7000-8000-00000000f501')
    AND (SELECT count(*) = 1
       FROM engram.sync_control_requests
      WHERE control_request_id = '01900000-0000-7000-8000-00000000f501')
    AND (SELECT count(outcome_id) = 0
       FROM engram.sync_control_outcomes
      WHERE control_request_id = '01900000-0000-7000-8000-00000000f501')
    AND (SELECT octet_length(trace_id) = 16
              AND trace_id <> decode(repeat('00', 16), 'hex')
           FROM engram.sync_control_requests
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f501'),
    'created Pause admission must atomically expose one audit and one request, with no outcome and a nonzero trace'
);
CREATE TEMP TABLE sync_pause_admission_replay ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f501',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'operator pause for maintenance',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'EXACT_REPLAY'
              AND control_request_id = (SELECT control_request_id FROM sync_pause_admission_created)
              AND audit_event_id = (SELECT audit_event_id FROM sync_pause_admission_created)
              AND outcome_id IS NULL
              AND status = 'PENDING_EDGE_CONTACT'
              AND requested_at = (SELECT requested_at FROM sync_pause_admission_created)
              AND expires_at = (SELECT expires_at FROM sync_pause_admission_created)
           FROM sync_pause_admission_replay),
    'exact Pause replay must return the original identities, pending status, and times'
);
CREATE TEMP TABLE sync_pause_admission_conflict ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f501',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'changed reason must conflict',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'IDEMPOTENCY_CONFLICT'
              AND control_request_id = (SELECT control_request_id FROM sync_pause_admission_created)
              AND audit_event_id = (SELECT audit_event_id FROM sync_pause_admission_created)
              AND outcome_id IS NULL
              AND status = 'PENDING_EDGE_CONTACT'
           FROM sync_pause_admission_conflict)
    AND (SELECT count(*) = 1
           FROM engram.sync_control_requests
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f501'),
    'changed Pause reuse must return a structured conflict without appending another request'
);
CREATE TEMP TABLE sync_pause_admission_hidden ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f502',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f099',
    'hidden robot boot',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'NOT_FOUND'
              AND status = 'NOT_FOUND'
              AND control_request_id IS NULL
              AND audit_event_id IS NULL
              AND outcome_id IS NULL
           FROM sync_pause_admission_hidden)
    AND (SELECT count(*) = 0
           FROM engram.sync_control_requests
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f502'),
    'a hidden robot boot must return structured not-found without writing facts'
);
SET LOCAL engram.purpose = 'inspection';
CREATE TEMP TABLE sync_pause_admission_wrong_purpose ON COMMIT DROP AS
SELECT admission_result, status
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f503',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'wrong purpose',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'NOT_FOUND' AND status = 'NOT_FOUND'
       FROM sync_pause_admission_wrong_purpose),
    'a same-site wrong-purpose Pause target must remain hidden'
);
COMMIT;
RESET ROLE;

-- A diagnostic CONFLICT must not become the public replay status. The
-- immutable primary DISPATCHED fact remains the latest public status.
GRANT SELECT, INSERT ON engram.sync_control_outcomes TO engram_app;
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id,
    session_epoch, directive_id, directive_revision, purpose, purpose_scope
)
SELECT
    '01900000-0000-7000-8000-00000000f504',
    request.tenant_id,
    request.site_id,
    request.robot_id,
    request.robot_boot_id,
    request.control_request_id,
    request.trace_id,
    'DISPATCHED',
    request.requested_at + interval '1 millisecond',
    '01900000-0000-7000-8000-00000000f101',
    1,
    '01900000-0000-7000-8000-00000000f505',
    1,
    request.purpose,
    request.purpose_scope
FROM engram.sync_control_requests AS request
WHERE request.control_request_id = '01900000-0000-7000-8000-00000000f501';
INSERT INTO engram.sync_control_outcomes (
    outcome_id, tenant_id, site_id, robot_id, robot_boot_id,
    control_request_id, trace_id, status, observed_at, session_id,
    session_epoch, directive_id, directive_revision, ack_message_id,
    ack_operation_digest, reason_code, purpose, purpose_scope
)
SELECT
    '01900000-0000-7000-8000-00000000f506',
    request.tenant_id,
    request.site_id,
    request.robot_id,
    request.robot_boot_id,
    request.control_request_id,
    request.trace_id,
    'CONFLICT',
    request.requested_at + interval '2 milliseconds',
    '01900000-0000-7000-8000-00000000f101',
    1,
    '01900000-0000-7000-8000-00000000f505',
    1,
    '01900000-0000-7000-8000-00000000f507',
    decode(repeat('f7', 32), 'hex'),
    'LATE_CONFLICT',
    request.purpose,
    request.purpose_scope
FROM engram.sync_control_requests AS request
WHERE request.control_request_id = '01900000-0000-7000-8000-00000000f501';
CREATE TEMP TABLE sync_pause_admission_diagnostic_replay ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f501',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'operator pause for maintenance',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'EXACT_REPLAY'
              AND outcome_id = '01900000-0000-7000-8000-00000000f504'
              AND status = 'DISPATCHED'
           FROM sync_pause_admission_diagnostic_replay),
    'diagnostic CONFLICT must not replace the primary DISPATCHED replay status'
);
COMMIT;
RESET ROLE;
REVOKE SELECT, INSERT ON engram.sync_control_outcomes FROM engram_app;
GRANT SELECT (
    outcome_id,
    tenant_id,
    site_id,
    robot_id,
    robot_boot_id,
    control_request_id,
    status,
    observed_at,
    reason_code,
    purpose,
    purpose_scope
) ON engram.sync_control_outcomes TO engram_app;

-- Reuse of a command ID in another trusted scope must not disclose the global
-- unique-key collision. Build a valid second-scope head, then assert the
-- function returns the same non-disclosing NOT_FOUND shape and rolls back its
-- tentative audit insert.
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000002';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000102';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000202';
SET LOCAL engram.purpose = 'inspection';
INSERT INTO engram.hub_sync_heads (
    tenant_id, site_id, robot_id, robot_boot_id,
    active_session_id, active_session_epoch, current_cursor_token,
    cursor_receipt_id, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000002',
    '01900000-0000-7000-8000-000000000102',
    '01900000-0000-7000-8000-000000000202',
    '01900000-0000-7000-8000-00000000f901',
    '01900000-0000-7000-8000-00000000fa01', 1,
    decode(repeat('b2', 32), 'hex'),
    '01900000-0000-7000-8000-00000000fb01',
    ARRAY['inspection']
);
CREATE TEMP TABLE sync_pause_admission_cross_scope ON COMMIT DROP AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f501',
    '01900000-0000-7000-8000-000000000202',
    '01900000-0000-7000-8000-00000000f901',
    'cross-scope reuse',
    300000
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'NOT_FOUND'
              AND status = 'NOT_FOUND'
              AND control_request_id IS NULL
              AND audit_event_id IS NULL
           FROM sync_pause_admission_cross_scope)
    AND (SELECT count(*) = 0
           FROM engram.sync_control_audit_events
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f501')
    AND (SELECT count(*) = 0
           FROM engram.sync_control_requests
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f501'),
    'cross-scope command-ID reuse must be hidden and roll back its tentative audit'
);
ROLLBACK;
RESET ROLE;

SELECT pg_temp.assert_true(
    (SELECT request.canonical_request_hash = audit.canonical_request_hash
       FROM engram.sync_control_requests AS request
       JOIN engram.sync_control_audit_events AS audit
         ON audit.audit_event_id = request.audit_event_id
      WHERE request.control_request_id = '01900000-0000-7000-8000-00000000f501')
    AND (SELECT request.canonical_request_hash = engram.sync_control_request_hash(
                request.control_request_id,
                request.tenant_id,
                request.site_id,
                request.robot_id,
                request.robot_boot_id,
                request.requested_by,
                request.trace_id,
                request.lane,
                request.command_type,
                request.reason,
                request.requested_at,
                request.expires_at,
                request.authorization_profile,
                request.audit_event_id,
                request.purpose
            )
       FROM engram.sync_control_requests AS request
      WHERE request.control_request_id = '01900000-0000-7000-8000-00000000f501'),
    'admission must persist the generated canonical hash over the exact request'
);
SELECT pg_temp.assert_true(
    has_function_privilege(
        'engram_app',
        'engram.admit_sync_pause(uuid,uuid,uuid,text,bigint)',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.admit_sync_pause(uuid,uuid,uuid,text,bigint)',
        'EXECUTE'
    )
    AND NOT has_table_privilege(
        'engram_app', 'engram.sync_control_audit_events', 'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_app', 'engram.sync_control_requests', 'INSERT'
    )
    AND NOT has_function_privilege(
        'engram_app',
        'engram.sync_control_request_hash(uuid,uuid,uuid,uuid,uuid,uuid,bytea,text,text,text,timestamptz,timestamptz,text,uuid,text)',
        'EXECUTE'
    ),
    'admission must be the only application write seam and readonly must not execute it'
);

-- The authenticated Hub outcome writer exposes delivery identity only from a
-- second call after the dispatch transaction commits, then records only an
-- exact acknowledgement for that committed dispatch.
SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_writer_admission AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'durable outcome writer proof',
    300000
);
CREATE TEMP TABLE sync_pause_same_transaction_dispatch AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT admission_result = 'CREATED'
       FROM sync_pause_writer_admission)
    AND (SELECT writer_result = 'NOT_FOUND'
                  AND directive_id IS NULL
           FROM sync_pause_same_transaction_dispatch),
    'an uncommitted admission must not become dispatchable in the same transaction'
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_dispatch_created AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
CREATE TEMP TABLE sync_pause_dispatch_before_commit AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT created.writer_result = 'CREATED'
              AND created.status = 'DISPATCHED'
              AND created.outcome_id IS NOT NULL
              AND uuid_extract_version(created.outcome_id) = 7
              AND created.trace_id IS NULL
              AND created.reason IS NULL
              AND created.expires_at IS NULL
              AND created.session_id IS NULL
              AND created.session_epoch IS NULL
              AND created.directive_id IS NULL
              AND created.directive_revision IS NULL
              AND created.selected_protocol_version IS NULL
       FROM sync_pause_dispatch_created AS created)
    AND (SELECT pending.writer_result = 'PENDING_COMMIT'
                  AND pending.outcome_id IS NULL
                  AND pending.trace_id IS NULL
                  AND pending.directive_id IS NULL
           FROM sync_pause_dispatch_before_commit AS pending),
    'the creating transaction must receive no delivery identity before commit'
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_dispatch_replay AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT replay.writer_result = 'EXACT_REPLAY'
              AND replay.status = 'DISPATCHED'
              AND replay.outcome_id = created.outcome_id
              AND uuid_extract_version(replay.directive_id) = 7
              AND replay.directive_revision = 1
              AND replay.session_id = '01900000-0000-7000-8000-00000000f102'
              AND replay.session_epoch = 2
              AND replay.selected_protocol_version = '1.0.0-draft.1'
              AND replay.trace_id IS NOT NULL
              AND replay.reason = 'durable outcome writer proof'
              AND replay.expires_at IS NOT NULL
       FROM sync_pause_dispatch_replay AS replay
       CROSS JOIN sync_pause_dispatch_created AS created),
    'only a post-commit exact replay may return the durable delivery identity'
);
CREATE TEMP TABLE sync_pause_dispatch_wrong_lease AS
SELECT writer_result, status
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f101',
    1,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'NOT_FOUND' AND status = 'NOT_FOUND'
       FROM sync_pause_dispatch_wrong_lease),
    'a superseded session must not observe or dispatch the command'
);
CREATE TEMP TABLE sync_pause_ack_created AS
SELECT *
FROM engram.record_sync_pause_ack(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    (SELECT directive_id FROM sync_pause_dispatch_replay),
    1,
    '01900000-0000-7000-8000-00000000f602',
    decode(repeat('62', 32), 'hex'),
    'APPLIED'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'CREATED'
              AND status = 'APPLIED'
              AND outcome_id IS NOT NULL
       FROM sync_pause_ack_created),
    'the exact Edge acknowledgement must append one terminal fact after dispatch'
);
CREATE TEMP TABLE sync_pause_ack_before_commit AS
SELECT *
FROM engram.record_sync_pause_ack(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    (SELECT directive_id FROM sync_pause_dispatch_replay),
    1,
    '01900000-0000-7000-8000-00000000f602',
    decode(repeat('62', 32), 'hex'),
    'APPLIED'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'PENDING_COMMIT'
              AND outcome_id IS NULL
              AND status IS NULL
       FROM sync_pause_ack_before_commit),
    'an acknowledgement cannot claim exact durable replay before its transaction commits'
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_ack_replay AS
SELECT *
FROM engram.record_sync_pause_ack(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    (SELECT directive_id FROM sync_pause_dispatch_replay),
    1,
    '01900000-0000-7000-8000-00000000f602',
    decode(repeat('62', 32), 'hex'),
    'APPLIED'
);
CREATE TEMP TABLE sync_pause_ack_conflict AS
SELECT *
FROM engram.record_sync_pause_ack(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    (SELECT directive_id FROM sync_pause_dispatch_replay),
    1,
    '01900000-0000-7000-8000-00000000f602',
    decode(repeat('63', 32), 'hex'),
    'APPLIED'
);
SELECT pg_temp.assert_true(
    (SELECT replay.writer_result = 'EXACT_REPLAY'
              AND replay.outcome_id = created.outcome_id
       FROM sync_pause_ack_replay AS replay
       CROSS JOIN sync_pause_ack_created AS created)
    AND (SELECT writer_result = 'IDEMPOTENCY_CONFLICT'
           FROM sync_pause_ack_conflict),
    'ack replay must be exact and changed bytes must conflict without another outcome'
);
CREATE TEMP TABLE sync_pause_dispatch_after_terminal AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f601',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'ALREADY_RECORDED'
              AND status = 'APPLIED'
              AND session_id IS NULL
              AND session_epoch IS NULL
              AND directive_id IS NULL
              AND directive_revision IS NULL
       FROM sync_pause_dispatch_after_terminal),
    'a terminal command must never return a wire identity for redispatch'
);

COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_expiry_admission AS
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f603',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'expire before delivery',
    1
);
COMMIT;

SELECT pg_sleep(0.01);
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_expired_before_dispatch AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f603',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'CREATED'
              AND status = 'EXPIRED'
              AND session_id IS NULL
              AND session_epoch IS NULL
              AND directive_id IS NULL
              AND directive_revision IS NULL
       FROM sync_pause_expired_before_dispatch)
    ,
    'an expired request must append a pre-dispatch terminal fact without delivery identity'
);
COMMIT;
RESET ROLE;

SELECT pg_temp.assert_true(
    (SELECT array_agg(status ORDER BY observed_at, outcome_id)
       FROM engram.sync_control_outcomes
      WHERE control_request_id = '01900000-0000-7000-8000-00000000f601')
        = ARRAY['DISPATCHED', 'APPLIED']
    AND (SELECT count(*) = 1
           FROM engram.sync_control_outcomes
          WHERE control_request_id = '01900000-0000-7000-8000-00000000f603'
            AND status = 'EXPIRED'),
    'committed outcome history must contain one dispatch, one Ack, and one pre-dispatch expiry'
);

SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
SELECT *
FROM engram.admit_sync_pause(
    '01900000-0000-7000-8000-00000000f604',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    'cross-request Ack identity proof',
    300000
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_session_limit AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f604',
    '01900000-0000-7000-8000-00000000f102',
    2,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'SESSION_LIMIT'
              AND outcome_id IS NULL
              AND control_request_id = '01900000-0000-7000-8000-00000000f604'
              AND status IS NULL
              AND trace_id IS NULL
              AND session_id IS NULL
              AND directive_id IS NULL
       FROM sync_pause_session_limit),
    'a second distinct Pause must remain pending after one directive in the session'
);
COMMIT;
RESET ROLE;

BEGIN;
INSERT INTO engram.hub_sync_sessions (
    tenant_id, site_id, robot_id, robot_boot_id,
    session_id, session_epoch, selected_protocol_version,
    presented_cursor_token, purpose_scope
) VALUES (
    '01900000-0000-7000-8000-000000000001',
    '01900000-0000-7000-8000-000000000101',
    '01900000-0000-7000-8000-000000000201',
    '01900000-0000-7000-8000-00000000f001',
    '01900000-0000-7000-8000-00000000f103', 3,
    '1.0.0-draft.1', decode(repeat('a1', 32), 'hex'),
    ARRAY['maintenance']
);
UPDATE engram.hub_sync_heads
SET active_session_id = '01900000-0000-7000-8000-00000000f103',
    active_session_epoch = 3
WHERE tenant_id = '01900000-0000-7000-8000-000000000001'
  AND site_id = '01900000-0000-7000-8000-000000000101'
  AND robot_id = '01900000-0000-7000-8000-000000000201'
  AND robot_boot_id = '01900000-0000-7000-8000-00000000f001';
COMMIT;

SET ROLE engram_app;
BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_second_dispatch_commit AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f604',
    '01900000-0000-7000-8000-00000000f103',
    3,
    '1.0.0-draft.1'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'CREATED'
              AND outcome_id IS NOT NULL
              AND directive_id IS NULL
       FROM sync_pause_second_dispatch_commit),
    'the later-session dispatch must commit before exposing delivery identity'
);
COMMIT;

BEGIN;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
CREATE TEMP TABLE sync_pause_second_dispatch_replay AS
SELECT *
FROM engram.dispatch_sync_pause(
    '01900000-0000-7000-8000-00000000f604',
    '01900000-0000-7000-8000-00000000f103',
    3,
    '1.0.0-draft.1'
);
CREATE TEMP TABLE sync_pause_cross_request_ack_conflict AS
SELECT *
FROM engram.record_sync_pause_ack(
    '01900000-0000-7000-8000-00000000f604',
    '01900000-0000-7000-8000-00000000f103',
    3,
    (SELECT directive_id FROM sync_pause_second_dispatch_replay),
    1,
    '01900000-0000-7000-8000-00000000f602',
    decode(repeat('64', 32), 'hex'),
    'APPLIED'
);
SELECT pg_temp.assert_true(
    (SELECT writer_result = 'IDEMPOTENCY_CONFLICT'
              AND outcome_id IS NULL
              AND control_request_id = '01900000-0000-7000-8000-00000000f604'
              AND status IS NULL
       FROM sync_pause_cross_request_ack_conflict),
    'cross-request Ack identity reuse must be a bounded non-disclosing conflict without aborting the transaction'
);
COMMIT;
RESET ROLE;

SELECT pg_temp.assert_true(
    (SELECT array_agg(status ORDER BY observed_at, outcome_id)
       FROM engram.sync_control_outcomes
      WHERE control_request_id = '01900000-0000-7000-8000-00000000f604')
        = ARRAY['DISPATCHED'],
    'a cross-request Ack identity collision must not append a terminal outcome'
);

SELECT pg_temp.assert_true(
    (SELECT position('FOR UPDATE' IN pg_get_functiondef(
                'engram.dispatch_sync_pause(uuid,uuid,numeric,text)'::regprocedure
            )) > 0)
    AND (SELECT position(
                $needle$request_row.tenant_id::text || ':'$needle$
                IN procedure.prosrc
            ) > 0
           AND position('hashtextextended' IN procedure.prosrc) > 0
           AND position('read committed' IN procedure.prosrc) > 0
           FROM pg_proc AS procedure
          WHERE procedure.oid =
              'engram.dispatch_sync_pause(uuid,uuid,numeric,text)'::regprocedure)
    AND (SELECT position('read committed' IN procedure.prosrc) > 0
           FROM pg_proc AS procedure
          WHERE procedure.oid =
              'engram.record_sync_pause_ack(uuid,uuid,numeric,uuid,numeric,uuid,bytea,text)'::regprocedure),
    'the outcome writers must pin READ COMMITTED and dispatch must lock the canonical Hub Scope/head'
);

SET ROLE engram_app;
BEGIN;
SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.expect_error(
    '25001',
    $statement$
        SELECT *
        FROM engram.dispatch_sync_pause(
            '01900000-0000-7000-8000-00000000f601',
            '01900000-0000-7000-8000-00000000f102',
            2,
            '1.0.0-draft.1'
        )
    $statement$
);
ROLLBACK;

BEGIN;
SET TRANSACTION ISOLATION LEVEL REPEATABLE READ;
SET LOCAL engram.tenant_id = '01900000-0000-7000-8000-000000000001';
SET LOCAL engram.site_id = '01900000-0000-7000-8000-000000000101';
SET LOCAL engram.actor_id = '01900000-0000-7000-8000-000000000204';
SET LOCAL engram.purpose = 'maintenance';
SELECT pg_temp.expect_error(
    '25001',
    $statement$
        SELECT *
        FROM engram.record_sync_pause_ack(
            '01900000-0000-7000-8000-00000000f601',
            '01900000-0000-7000-8000-00000000f102',
            2,
            '01900000-0000-7000-8000-00000000f505',
            1,
            '01900000-0000-7000-8000-00000000f602',
            decode(repeat('62', 32), 'hex'),
            'APPLIED'
        )
    $statement$
);
ROLLBACK;
RESET ROLE;

SELECT pg_temp.assert_true(
    has_function_privilege(
        'engram_app',
        'engram.dispatch_sync_pause(uuid,uuid,numeric,text)',
        'EXECUTE'
    )
    AND has_function_privilege(
        'engram_app',
        'engram.record_sync_pause_ack(uuid,uuid,numeric,uuid,numeric,uuid,bytea,text)',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.dispatch_sync_pause(uuid,uuid,numeric,text)',
        'EXECUTE'
    )
    AND NOT has_function_privilege(
        'engram_readonly',
        'engram.record_sync_pause_ack(uuid,uuid,numeric,uuid,numeric,uuid,bytea,text)',
        'EXECUTE'
    )
    AND NOT has_table_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'INSERT'
    )
    AND NOT has_table_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'SELECT'
    )
    AND has_column_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'status', 'SELECT'
    )
    AND NOT has_column_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'trace_id', 'SELECT'
    )
    AND NOT has_column_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'session_id', 'SELECT'
    )
    AND NOT has_column_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'directive_id', 'SELECT'
    )
    AND NOT has_column_privilege(
        'engram_app', 'engram.sync_control_outcomes', 'ack_message_id', 'SELECT'
    ),
    'only the two narrow Hub functions may append or expose uncommitted control outcomes'
);

SELECT 'database security and invariant tests passed' AS result;
