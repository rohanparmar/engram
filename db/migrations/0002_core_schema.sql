SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE FUNCTION engram.emp_time_interval(value tstzrange)
RETURNS boolean
LANGUAGE sql
IMMUTABLE
STRICT
PARALLEL SAFE
SET search_path = pg_catalog
RETURN
    NOT isempty(value)
    AND lower(value) IS NOT NULL
    AND isfinite(lower(value))
    AND lower_inc(value)
    AND (
        upper(value) IS NULL
        OR (isfinite(upper(value)) AND NOT upper_inc(value))
    );

CREATE TABLE engram.tenants (
    tenant_id uuid PRIMARY KEY DEFAULT uuidv7(),
    status engram.tenant_status NOT NULL DEFAULT 'ACTIVE',
    display_name text NOT NULL CHECK (btrim(display_name) <> ''),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK (uuid_extract_version(tenant_id) IS NOT DISTINCT FROM 7)
);

CREATE TABLE engram.sites (
    site_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL REFERENCES engram.tenants (tenant_id),
    display_name text NOT NULL CHECK (btrim(display_name) <> ''),
    purpose_scope text[] NOT NULL DEFAULT ARRAY['*']::text[],
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    retired_at timestamptz,
    UNIQUE (tenant_id, site_id),
    CHECK (uuid_extract_version(site_id) IS NOT DISTINCT FROM 7),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (retired_at IS NULL OR retired_at >= created_at)
);

CREATE TABLE engram.actors (
    actor_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_type text NOT NULL CHECK (btrim(actor_type) <> ''),
    display_name text,
    purpose_scope text[] NOT NULL DEFAULT ARRAY['*']::text[],
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    CHECK (uuid_extract_version(actor_id) IS NOT DISTINCT FROM 7),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (jsonb_typeof(metadata) = 'object')
);

CREATE TABLE engram.events (
    event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    source_actor_id uuid NOT NULL,
    robot_id uuid,
    robot_boot_id uuid,
    source_sequence numeric(20, 0),
    observed_at timestamptz NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    clock_uncertainty_ms bigint NOT NULL
        CHECK (clock_uncertainty_ms BETWEEN 0 AND 4294967295),
    hlc_physical_ms bigint NOT NULL,
    hlc_logical bigint NOT NULL CHECK (hlc_logical BETWEEN 0 AND 4294967295),
    hlc_node_id bytea NOT NULL CHECK (octet_length(hlc_node_id) > 0),
    hlc_source_clock_uncertainty_ms bigint NOT NULL
        CHECK (hlc_source_clock_uncertainty_ms BETWEEN 0 AND 4294967295),
    event_type text NOT NULL CHECK (btrim(event_type) <> ''),
    schema_version text NOT NULL CHECK (btrim(schema_version) <> ''),
    payload bytea NOT NULL CHECK (octet_length(payload) > 0),
    trace_id bytea CHECK (trace_id IS NULL OR octet_length(trace_id) = 16),
    content_hash bytea NOT NULL CHECK (octet_length(content_hash) = 32),
    signature bytea,
    privacy_class engram.privacy_class NOT NULL,
    retention_class engram.retention_class NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, source_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (
        (robot_id IS NULL AND robot_boot_id IS NULL AND source_sequence IS NULL)
        OR
        (robot_id IS NOT NULL AND robot_boot_id IS NOT NULL AND source_sequence IS NOT NULL)
    ),
    CHECK (
        source_sequence IS NULL
        OR source_sequence BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (uuid_extract_version(event_id) IS NOT DISTINCT FROM 7),
    CHECK (
        robot_boot_id IS NULL
        OR uuid_extract_version(robot_boot_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE UNIQUE INDEX events_source_sequence_unique
    ON engram.events (
        tenant_id,
        site_id,
        robot_id,
        robot_boot_id,
        source_sequence
    )
    WHERE robot_id IS NOT NULL;
CREATE INDEX events_recorded_at_idx
    ON engram.events (tenant_id, site_id, recorded_at, event_id);
CREATE INDEX events_observed_at_idx
    ON engram.events (tenant_id, site_id, observed_at, event_id);

CREATE TABLE engram.evidence_objects (
    evidence_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    kind engram.evidence_kind NOT NULL,
    uri text NOT NULL CHECK (btrim(uri) <> ''),
    mime_type text NOT NULL CHECK (btrim(mime_type) <> ''),
    byte_size numeric(20, 0) NOT NULL
        CHECK (byte_size BETWEEN 0 AND 18446744073709551615),
    sha256 bytea NOT NULL CHECK (octet_length(sha256) = 32),
    created_at timestamptz NOT NULL,
    encrypted boolean NOT NULL DEFAULT false,
    key_reference bytea,
    retention_class engram.retention_class NOT NULL,
    privacy_class engram.privacy_class NOT NULL,
    source_actor_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, evidence_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, source_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (
        NOT encrypted
        OR (key_reference IS NOT NULL AND octet_length(key_reference) > 0)
    ),
    CHECK (uuid_extract_version(evidence_id) IS NOT DISTINCT FROM 7),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX evidence_created_at_idx
    ON engram.evidence_objects (tenant_id, site_id, created_at, evidence_id);

CREATE TABLE engram.evidence_segments (
    evidence_segment_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    start_time timestamptz,
    end_time timestamptz,
    frame_start numeric(20, 0),
    frame_end numeric(20, 0),
    region_2d geometry,
    region_3d geometry,
    coordinate_frame text,
    channel_or_topic text,
    transcript_span text,
    purpose_scope text[] NOT NULL,
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (tenant_id, site_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, evidence_id)
        REFERENCES engram.evidence_objects (tenant_id, site_id, evidence_id),
    CHECK (end_time IS NULL OR start_time IS NULL OR end_time >= start_time),
    CHECK (
        frame_start IS NULL
        OR frame_start BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (
        frame_end IS NULL
        OR frame_end BETWEEN 0 AND 18446744073709551615
    ),
    CHECK (frame_end IS NULL OR frame_start IS NULL OR frame_end >= frame_start),
    CHECK (uuid_extract_version(evidence_segment_id) IS NOT DISTINCT FROM 7),
    CHECK (transcript_span IS NULL OR btrim(transcript_span) <> ''),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (jsonb_typeof(metadata) = 'object')
);

CREATE INDEX evidence_segments_evidence_idx
    ON engram.evidence_segments (tenant_id, site_id, evidence_id);
CREATE INDEX evidence_segments_region_2d_idx
    ON engram.evidence_segments USING gist (region_2d);
CREATE INDEX evidence_segments_region_3d_idx
    ON engram.evidence_segments USING gist (region_3d);

CREATE TABLE engram.event_causal_parents (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    parent_event_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, event_id, parent_event_id),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, parent_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    CHECK (event_id <> parent_event_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.event_evidence_segments (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    event_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, event_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (tenant_id, site_id, evidence_segment_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.entities (
    entity_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    entity_type text NOT NULL CHECK (btrim(entity_type) <> ''),
    canonical_name text,
    display_name text,
    status engram.entity_status NOT NULL DEFAULT 'UNRESOLVED',
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    retired_at timestamptz,
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    privacy_scope text[] NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    CHECK (retired_at IS NULL OR retired_at >= created_at),
    CHECK (uuid_extract_version(entity_id) IS NOT DISTINCT FROM 7),
    CHECK (jsonb_typeof(metadata) = 'object'),
    CHECK (cardinality(privacy_scope) > 0),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX entities_type_idx
    ON engram.entities (tenant_id, site_id, entity_type, status);

CREATE TABLE engram.entity_aliases (
    alias_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    entity_id uuid NOT NULL,
    alias_kind text NOT NULL CHECK (btrim(alias_kind) <> ''),
    alias_value text NOT NULL CHECK (btrim(alias_value) <> ''),
    valid_time tstzrange NOT NULL,
    source_event_id uuid NOT NULL,
    version integer NOT NULL CHECK (version > 0),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, alias_id),
    FOREIGN KEY (tenant_id, site_id, entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    CHECK (engram.emp_time_interval(valid_time)),
    CHECK (uuid_extract_version(alias_id) IS NOT DISTINCT FROM 7),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX entity_aliases_lookup_idx
    ON engram.entity_aliases (tenant_id, site_id, alias_kind, alias_value);

CREATE TABLE engram.claims (
    claim_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    subject_entity_id uuid NOT NULL,
    predicate text NOT NULL CHECK (btrim(predicate) <> ''),
    object_entity_id uuid,
    scalar_text text,
    scalar_integer bigint,
    scalar_float double precision,
    scalar_boolean boolean,
    scalar_timestamp timestamptz,
    scalar_duration interval,
    scalar_geometry geometry,
    extension_value jsonb,
    unit text,
    valid_time tstzrange NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    source_event_id uuid NOT NULL,
    proposed_by_actor_id uuid NOT NULL,
    proposer_type text NOT NULL CHECK (btrim(proposer_type) <> ''),
    proposer_version text NOT NULL CHECK (btrim(proposer_version) <> ''),
    model_id text,
    input_hash bytea,
    prompt_hash bytea,
    initial_confidence double precision NOT NULL,
    organization_scope_id uuid,
    household_scope_id uuid,
    user_scope_id uuid,
    robot_scope_id uuid,
    task_scope_id uuid,
    purpose_scope text[] NOT NULL,
    scope_time tstzrange,
    privacy_class engram.privacy_class NOT NULL,
    status engram.claim_status NOT NULL DEFAULT 'PROPOSED',
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (tenant_id, site_id, claim_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, subject_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, object_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, proposed_by_actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (
        num_nonnulls(
            object_entity_id,
            scalar_text,
            scalar_integer,
            scalar_float,
            scalar_boolean,
            scalar_timestamp,
            scalar_duration,
            scalar_geometry,
            extension_value
        ) = 1
    ),
    CHECK (
        scalar_float IS NULL
        OR scalar_float NOT IN ('NaN'::double precision, 'Infinity'::double precision, '-Infinity'::double precision)
    ),
    CHECK (input_hash IS NULL OR octet_length(input_hash) = 32),
    CHECK (prompt_hash IS NULL OR octet_length(prompt_hash) = 32),
    CHECK (
        upper(btrim(proposer_type)) <> 'MODEL'
        OR (
            NULLIF(btrim(model_id), '') IS NOT NULL
            AND input_hash IS NOT NULL
            AND prompt_hash IS NOT NULL
        )
    ),
    CHECK (initial_confidence >= 0.0 AND initial_confidence <= 1.0),
    CHECK (uuid_extract_version(claim_id) IS NOT DISTINCT FROM 7),
    CHECK (
        organization_scope_id IS NULL
        OR uuid_extract_version(organization_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        household_scope_id IS NULL
        OR uuid_extract_version(household_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        user_scope_id IS NULL
        OR uuid_extract_version(user_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        robot_scope_id IS NULL
        OR uuid_extract_version(robot_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        task_scope_id IS NULL
        OR uuid_extract_version(task_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (engram.emp_time_interval(valid_time)),
    CHECK (scope_time IS NULL OR engram.emp_time_interval(scope_time)),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (extension_value IS NULL OR jsonb_typeof(extension_value) = 'object'),
    CHECK (jsonb_typeof(metadata) = 'object')
);

CREATE INDEX claims_subject_predicate_idx
    ON engram.claims (tenant_id, site_id, subject_entity_id, predicate, recorded_at);
CREATE INDEX claims_valid_time_idx
    ON engram.claims USING gist (tenant_id, site_id, valid_time);

CREATE TABLE engram.claim_edges (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    from_claim_id uuid NOT NULL,
    to_claim_id uuid NOT NULL,
    edge_kind engram.claim_edge_kind NOT NULL,
    source_event_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, from_claim_id, to_claim_id, edge_kind),
    FOREIGN KEY (tenant_id, site_id, from_claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, to_claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    CHECK (from_claim_id <> to_claim_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.beliefs_current (
    belief_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    subject_entity_id uuid NOT NULL,
    predicate text NOT NULL CHECK (btrim(predicate) <> ''),
    selected_value jsonb,
    alternative_values jsonb NOT NULL DEFAULT '[]'::jsonb,
    probability double precision NOT NULL,
    status engram.belief_status NOT NULL,
    valid_time tstzrange NOT NULL,
    computed_at timestamptz NOT NULL,
    projection_version text NOT NULL CHECK (btrim(projection_version) <> ''),
    adjudicator_version text NOT NULL CHECK (btrim(adjudicator_version) <> ''),
    independent_evidence_count bigint NOT NULL DEFAULT 0,
    organization_scope_id uuid,
    household_scope_id uuid,
    user_scope_id uuid,
    robot_scope_id uuid,
    task_scope_id uuid,
    purpose_scope text[] NOT NULL,
    scope_time tstzrange,
    privacy_class engram.privacy_class NOT NULL,
    actionability_summary jsonb NOT NULL DEFAULT '{}'::jsonb,
    UNIQUE (tenant_id, site_id, belief_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, subject_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    CHECK (probability >= 0.0 AND probability <= 1.0),
    CHECK (uuid_extract_version(belief_id) IS NOT DISTINCT FROM 7),
    CHECK (
        organization_scope_id IS NULL
        OR uuid_extract_version(organization_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        household_scope_id IS NULL
        OR uuid_extract_version(household_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        user_scope_id IS NULL
        OR uuid_extract_version(user_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        robot_scope_id IS NULL
        OR uuid_extract_version(robot_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (
        task_scope_id IS NULL
        OR uuid_extract_version(task_scope_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (engram.emp_time_interval(valid_time)),
    CHECK (scope_time IS NULL OR engram.emp_time_interval(scope_time)),
    CHECK (independent_evidence_count BETWEEN 0 AND 4294967295),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (jsonb_typeof(alternative_values) = 'array'),
    CHECK (jsonb_typeof(actionability_summary) = 'object')
);

CREATE INDEX beliefs_current_lookup_idx
    ON engram.beliefs_current (tenant_id, site_id, subject_entity_id, predicate);

CREATE TABLE engram.belief_history (
    belief_history_id uuid PRIMARY KEY DEFAULT uuidv7(),
    belief_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    snapshot jsonb NOT NULL,
    projection_version text NOT NULL CHECK (btrim(projection_version) <> ''),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, belief_history_id),
    UNIQUE (tenant_id, site_id, belief_history_id, belief_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    CHECK (uuid_extract_version(belief_history_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(belief_id) IS NOT DISTINCT FROM 7),
    CHECK (jsonb_typeof(snapshot) = 'object'),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX belief_history_lookup_idx
    ON engram.belief_history (tenant_id, site_id, belief_id, recorded_at);

CREATE TABLE engram.belief_current_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    relationship engram.claim_edge_kind NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_id, claim_id, relationship),
    FOREIGN KEY (tenant_id, site_id, belief_id)
        REFERENCES engram.beliefs_current (tenant_id, site_id, belief_id),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CHECK (relationship IN ('SUPPORTS', 'CONTRADICTS')),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.belief_history_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    relationship engram.claim_edge_kind NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, belief_history_id, claim_id, relationship),
    FOREIGN KEY (tenant_id, site_id, belief_history_id)
        REFERENCES engram.belief_history (tenant_id, site_id, belief_history_id),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CHECK (relationship IN ('SUPPORTS', 'CONTRADICTS')),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.action_proposals (
    action_proposal_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    robot_id uuid NOT NULL,
    task_id uuid,
    skill text NOT NULL CHECK (btrim(skill) <> ''),
    parameters jsonb NOT NULL,
    expected_effects jsonb NOT NULL,
    planner_version text NOT NULL CHECK (btrim(planner_version) <> ''),
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, action_proposal_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, robot_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (jsonb_typeof(parameters) = 'object'),
    CHECK (jsonb_typeof(expected_effects) = 'array'),
    CHECK (uuid_extract_version(action_proposal_id) IS NOT DISTINCT FROM 7),
    CHECK (
        task_id IS NULL
        OR uuid_extract_version(task_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.action_proposal_beliefs (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    belief_id uuid NOT NULL,
    belief_history_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, action_proposal_id, belief_id),
    FOREIGN KEY (tenant_id, site_id, action_proposal_id)
        REFERENCES engram.action_proposals (tenant_id, site_id, action_proposal_id),
    FOREIGN KEY (tenant_id, site_id, belief_history_id, belief_id)
        REFERENCES engram.belief_history (
            tenant_id,
            site_id,
            belief_history_id,
            belief_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.action_proposal_claims (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    claim_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, action_proposal_id, claim_id),
    FOREIGN KEY (tenant_id, site_id, action_proposal_id)
        REFERENCES engram.action_proposals (tenant_id, site_id, action_proposal_id),
    FOREIGN KEY (tenant_id, site_id, claim_id)
        REFERENCES engram.claims (tenant_id, site_id, claim_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.authorization_decisions (
    decision_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    policy_result engram.evaluation_result_kind NOT NULL,
    authority_result engram.evaluation_result_kind NOT NULL,
    memtrust_result engram.evaluation_result_kind NOT NULL,
    final_decision engram.decision_kind NOT NULL,
    reason_codes text[] NOT NULL,
    risk_group engram.risk_group_kind NOT NULL,
    risk_budget double precision NOT NULL,
    risk_upper_bound double precision NOT NULL,
    validity_estimates jsonb NOT NULL,
    repair_options jsonb NOT NULL DEFAULT '[]'::jsonb,
    expires_at timestamptz NOT NULL,
    policy_version text NOT NULL CHECK (btrim(policy_version) <> ''),
    authority_epoch numeric(20, 0) NOT NULL
        CHECK (authority_epoch BETWEEN 0 AND 18446744073709551615),
    model_versions jsonb NOT NULL DEFAULT '[]'::jsonb,
    decided_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, decision_id),
    UNIQUE (tenant_id, site_id, action_proposal_id, decision_id),
    FOREIGN KEY (tenant_id, site_id, action_proposal_id)
        REFERENCES engram.action_proposals (tenant_id, site_id, action_proposal_id),
    CHECK (risk_budget >= 0.0 AND risk_budget <= 1.0),
    CHECK (risk_upper_bound >= 0.0 AND risk_upper_bound <= 1.0),
    CHECK (jsonb_typeof(validity_estimates) = 'array'),
    CHECK (jsonb_typeof(repair_options) = 'array'),
    CHECK (jsonb_typeof(model_versions) = 'array'),
    CHECK (uuid_extract_version(decision_id) IS NOT DISTINCT FROM 7),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX authorization_decisions_proposal_idx
    ON engram.authorization_decisions (tenant_id, site_id, action_proposal_id);

CREATE TABLE engram.action_outcomes (
    action_outcome_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    started_at timestamptz NOT NULL,
    ended_at timestamptz,
    status engram.action_outcome_status NOT NULL,
    observed_effects jsonb NOT NULL DEFAULT '[]'::jsonb,
    failure_codes text[] NOT NULL DEFAULT '{}'::text[],
    human_correction text,
    robot_telemetry_evidence_segment_id uuid,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, action_outcome_id),
    FOREIGN KEY (tenant_id, site_id, action_proposal_id, decision_id)
        REFERENCES engram.authorization_decisions (
            tenant_id,
            site_id,
            action_proposal_id,
            decision_id
        ),
    FOREIGN KEY (tenant_id, site_id, robot_telemetry_evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (ended_at IS NULL OR ended_at >= started_at),
    CHECK (uuid_extract_version(action_outcome_id) IS NOT DISTINCT FROM 7),
    CHECK (jsonb_typeof(observed_effects) = 'array'),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.action_outcome_evidence (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_outcome_id uuid NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        action_outcome_id,
        evidence_segment_id
    ),
    FOREIGN KEY (tenant_id, site_id, action_outcome_id)
        REFERENCES engram.action_outcomes (tenant_id, site_id, action_outcome_id),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.procedures (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    version text NOT NULL CHECK (btrim(version) <> ''),
    goal text NOT NULL CHECK (btrim(goal) <> ''),
    parameters jsonb NOT NULL DEFAULT '[]'::jsonb,
    preconditions jsonb NOT NULL DEFAULT '[]'::jsonb,
    desired_effects jsonb NOT NULL DEFAULT '[]'::jsonb,
    constraints jsonb NOT NULL DEFAULT '[]'::jsonb,
    skill_slots jsonb NOT NULL DEFAULT '[]'::jsonb,
    checkpoints jsonb NOT NULL DEFAULT '[]'::jsonb,
    failure_recovery jsonb NOT NULL DEFAULT '[]'::jsonb,
    embodiment_requirements jsonb NOT NULL DEFAULT '[]'::jsonb,
    success_statistics jsonb NOT NULL DEFAULT '{}'::jsonb,
    validity_conditions jsonb NOT NULL DEFAULT '[]'::jsonb,
    source_event_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (tenant_id, site_id, procedure_id, version),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    CHECK (uuid_extract_version(procedure_id) IS NOT DISTINCT FROM 7),
    CHECK (jsonb_typeof(parameters) = 'array'),
    CHECK (jsonb_typeof(preconditions) = 'array'),
    CHECK (jsonb_typeof(desired_effects) = 'array'),
    CHECK (jsonb_typeof(constraints) = 'array'),
    CHECK (jsonb_typeof(skill_slots) = 'array'),
    CHECK (jsonb_typeof(checkpoints) = 'array'),
    CHECK (jsonb_typeof(failure_recovery) = 'array'),
    CHECK (jsonb_typeof(embodiment_requirements) = 'array'),
    CHECK (jsonb_typeof(success_statistics) = 'object'),
    CHECK (jsonb_typeof(validity_conditions) = 'array'),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.procedure_demonstrations (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    procedure_version text NOT NULL,
    evidence_segment_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        procedure_id,
        procedure_version,
        evidence_segment_id
    ),
    FOREIGN KEY (tenant_id, site_id, procedure_id, procedure_version)
        REFERENCES engram.procedures (tenant_id, site_id, procedure_id, version),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (
            tenant_id,
            site_id,
            evidence_segment_id
        ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.procedure_source_outcomes (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    procedure_id uuid NOT NULL,
    procedure_version text NOT NULL,
    action_outcome_id uuid NOT NULL,
    purpose_scope text[] NOT NULL,
    PRIMARY KEY (
        tenant_id,
        site_id,
        procedure_id,
        procedure_version,
        action_outcome_id
    ),
    FOREIGN KEY (tenant_id, site_id, procedure_id, procedure_version)
        REFERENCES engram.procedures (tenant_id, site_id, procedure_id, version),
    FOREIGN KEY (tenant_id, site_id, action_outcome_id)
        REFERENCES engram.action_outcomes (tenant_id, site_id, action_outcome_id),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.commitments (
    commitment_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    assigned_to uuid,
    beneficiary uuid,
    purpose text NOT NULL CHECK (btrim(purpose) <> ''),
    requested_effect jsonb NOT NULL,
    deadline timestamptz,
    priority bigint NOT NULL DEFAULT 0,
    status engram.commitment_status NOT NULL DEFAULT 'OPEN',
    created_event_id uuid NOT NULL,
    completion_event_id uuid,
    cancel_event_id uuid,
    purpose_scope text[] NOT NULL,
    created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, commitment_id),
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, requested_by)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, assigned_to)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    FOREIGN KEY (tenant_id, site_id, beneficiary)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, created_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, completion_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, cancel_event_id)
        REFERENCES engram.events (tenant_id, site_id, event_id),
    CHECK (jsonb_typeof(requested_effect) = 'object'),
    CHECK (priority BETWEEN 0 AND 4294967295),
    CHECK (uuid_extract_version(commitment_id) IS NOT DISTINCT FROM 7),
    CHECK (
        beneficiary IS NULL
        OR uuid_extract_version(beneficiary) IS NOT DISTINCT FROM 7
    ),
    CHECK (cardinality(purpose_scope) > 0),
    CHECK (status <> 'COMPLETED' OR completion_event_id IS NOT NULL),
    CHECK (status <> 'CANCELLED' OR cancel_event_id IS NOT NULL)
);

CREATE INDEX commitments_status_idx
    ON engram.commitments (tenant_id, site_id, status, deadline);

CREATE TABLE engram.audit_events (
    audit_event_id uuid PRIMARY KEY DEFAULT uuidv7(),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    action text NOT NULL CHECK (btrim(action) <> ''),
    resource_type text NOT NULL CHECK (btrim(resource_type) <> ''),
    resource_id uuid,
    purpose text NOT NULL CHECK (btrim(purpose) <> ''),
    decision engram.decision_kind NOT NULL,
    reason_codes text[] NOT NULL DEFAULT '{}'::text[],
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    trace_id bytea CHECK (trace_id IS NULL OR octet_length(trace_id) = 16),
    event_hash bytea NOT NULL CHECK (octet_length(event_hash) = 32),
    purpose_scope text[] NOT NULL,
    FOREIGN KEY (tenant_id, site_id)
        REFERENCES engram.sites (tenant_id, site_id),
    FOREIGN KEY (tenant_id, site_id, actor_id)
        REFERENCES engram.actors (tenant_id, site_id, actor_id),
    CHECK (uuid_extract_version(audit_event_id) IS NOT DISTINCT FROM 7),
    CHECK (
        resource_id IS NULL
        OR uuid_extract_version(resource_id) IS NOT DISTINCT FROM 7
    ),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX audit_events_lookup_idx
    ON engram.audit_events (tenant_id, site_id, occurred_at, audit_event_id);
