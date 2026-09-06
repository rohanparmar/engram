SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- An external identity is not a candidate assertion or an object label. All
-- currently supported opaque IDs are producer/session-local. The original
-- observed Entity remains fixed after canonical merge/split projection changes.
CREATE TABLE engram.homewalk_external_identities (
    identity_id uuid PRIMARY KEY CHECK (uuid_extract_version(identity_id) IS NOT DISTINCT FROM 7),
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    producer_namespace text NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    source_session_id text NOT NULL CHECK (octet_length(source_session_id) BETWEEN 1 AND 256),
    identity_kind text NOT NULL CHECK (identity_kind IN ('OBJECT','OBSERVED_ANCHOR')),
    external_identity_id text NOT NULL CHECK (octet_length(external_identity_id) BETWEEN 1 AND 256),
    observed_entity_id uuid NOT NULL,
    declaration_event_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, producer_namespace, purpose, source_session_id, identity_kind, external_identity_id),
    UNIQUE (tenant_id, site_id, purpose, identity_id),
    UNIQUE (tenant_id, site_id, observed_entity_id),
    FOREIGN KEY (tenant_id, site_id, observed_entity_id)
        REFERENCES engram.entities (tenant_id, site_id, entity_id),
    FOREIGN KEY (tenant_id, site_id, declaration_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[producer_namespace], 1, 256)),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND purpose <> '*'),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

-- Immutable index of real canonical review effects, never a second resolution
-- authority. A correction has a fresh hypothesis and keeps the previous record.
-- mapping_event_id must be a real admitted mapping-effect Event, not a row UUID
-- relabelled as an Event. Trusted writers validate its exact signed payload.
CREATE TABLE engram.homewalk_identity_reviews (
    mapping_event_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    identity_id uuid NOT NULL,
    candidate_batch_event_id uuid NOT NULL,
    external_candidate_id text NOT NULL CHECK (octet_length(external_candidate_id) BETWEEN 1 AND 256),
    candidate_sha256 bytea NOT NULL CHECK (octet_length(candidate_sha256) = 32),
    assessment_event_id uuid NOT NULL,
    review_event_id uuid NOT NULL,
    hypothesis_id uuid NOT NULL,
    resolution_id uuid,
    compensation_split_id uuid,
    supersedes_mapping_event_id uuid,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (tenant_id, site_id, purpose, identity_id, mapping_event_id),
    UNIQUE (tenant_id, site_id, review_event_id),
    UNIQUE (tenant_id, site_id, hypothesis_id),
    FOREIGN KEY (tenant_id, site_id, purpose, identity_id)
        REFERENCES engram.homewalk_external_identities (tenant_id, site_id, purpose, identity_id),
    FOREIGN KEY (tenant_id, site_id, mapping_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, candidate_batch_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, assessment_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, review_event_id)
        REFERENCES engram.event_admission_records (tenant_id, site_id, event_id),
    FOREIGN KEY (tenant_id, site_id, hypothesis_id)
        REFERENCES engram.identity_hypotheses (tenant_id, site_id, hypothesis_id),
    FOREIGN KEY (tenant_id, site_id, resolution_id)
        REFERENCES engram.identity_resolution_outcomes (tenant_id, site_id, resolution_id),
    FOREIGN KEY (tenant_id, site_id, compensation_split_id)
        REFERENCES engram.entity_splits (tenant_id, site_id, split_id),
    FOREIGN KEY (tenant_id, site_id, purpose, identity_id, supersedes_mapping_event_id)
        REFERENCES engram.homewalk_identity_reviews (tenant_id, site_id, purpose, identity_id, mapping_event_id),
    CHECK (supersedes_mapping_event_id IS NULL OR supersedes_mapping_event_id <> mapping_event_id),
    CHECK (compensation_split_id IS NULL OR supersedes_mapping_event_id IS NOT NULL),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

-- Exact signed MCAP selectors receive once-allocated canonical EvidenceSegment
-- IDs. Sub-microsecond and half-open coordinates stay in the existing selector
-- owner; the segment stores an exact profile/selector projection, not a rounded
-- or invented timestamp. This index is not evidence-byte verification itself.
CREATE TABLE engram.homewalk_identity_evidence (
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    purpose text NOT NULL,
    purpose_scope text[] NOT NULL,
    source_event_id uuid NOT NULL,
    reference_ordinal integer NOT NULL,
    evidence_segment_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (tenant_id, site_id, purpose, source_event_id, reference_ordinal),
    UNIQUE (tenant_id, site_id, evidence_segment_id),
    FOREIGN KEY (tenant_id, site_id, source_event_id, reference_ordinal)
        REFERENCES engram.event_mcap_evidence_references (tenant_id, site_id, event_id, reference_ordinal),
    FOREIGN KEY (tenant_id, site_id, evidence_segment_id)
        REFERENCES engram.evidence_segments (tenant_id, site_id, evidence_segment_id),
    CHECK (reference_ordinal BETWEEN 0 AND 255),
    CHECK (engram.bounded_unique_ascii_tokens(ARRAY[purpose], 1, 256) AND purpose <> '*'),
    CHECK (purpose_scope = ARRAY[purpose]),
    CHECK (isfinite(recorded_at))
);

DO $guards$
DECLARE table_name text;
BEGIN
    FOREACH table_name IN ARRAY ARRAY['homewalk_external_identities','homewalk_identity_reviews','homewalk_identity_evidence']
    LOOP
        EXECUTE format('ALTER TABLE engram.%I ENABLE ROW LEVEL SECURITY', table_name);
        EXECUTE format('ALTER TABLE engram.%I FORCE ROW LEVEL SECURITY', table_name);
        EXECUTE format(
            'CREATE POLICY engram_context_guard ON engram.%1$I '
            'AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly '
            'USING (engram.context_matches(tenant_id, site_id, purpose_scope)) '
            'WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope))', table_name);
        EXECUTE format(
            'CREATE POLICY engram_app_operation ON engram.%1$I '
            'AS PERMISSIVE FOR ALL TO engram_app USING (true) WITH CHECK (true)', table_name);
        EXECUTE format(
            'CREATE POLICY engram_readonly_operation ON engram.%1$I '
            'AS PERMISSIVE FOR SELECT TO engram_readonly USING (false)', table_name);
        EXECUTE format(
            'CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I '
            'FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation()', table_name);
        EXECUTE format(
            'CREATE TRIGGER stamp_recorded_at BEFORE INSERT ON engram.%1$I '
            'FOR EACH ROW EXECUTE FUNCTION engram.stamp_homewalk_model_recorded_at()', table_name);
        EXECUTE format('REVOKE ALL ON engram.%I FROM PUBLIC, engram_readonly', table_name);
        EXECUTE format('GRANT SELECT, INSERT ON engram.%I TO engram_app', table_name);
    END LOOP;
END
$guards$;
