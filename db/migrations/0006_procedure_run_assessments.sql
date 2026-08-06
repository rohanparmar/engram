SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE TABLE engram.procedure_run_assessments (
    assessment_id uuid PRIMARY KEY,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    revision bigint NOT NULL,
    request_hash bytea NOT NULL,
    previous_projection_hash bytea NOT NULL,
    projection_hash bytea NOT NULL,
    refinement jsonb NOT NULL,
    resulting_projection jsonb NOT NULL,
    assessed_by uuid NOT NULL,
    projector_id text NOT NULL,
    projector_version text NOT NULL,
    recorded_at timestamptz NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, execution_id, revision),
    FOREIGN KEY (tenant_id, site_id, execution_id)
        REFERENCES engram.procedure_run_receipts (
            tenant_id,
            site_id,
            execution_id
        ),
    FOREIGN KEY (tenant_id, site_id, assessed_by)
        REFERENCES engram.actors (
            tenant_id,
            site_id,
            actor_id
        ),
    CHECK (uuid_extract_version(assessment_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(execution_id) IS NOT DISTINCT FROM 7),
    CHECK (revision BETWEEN 1 AND 9007199254740991),
    CHECK (octet_length(request_hash) = 32),
    CHECK (octet_length(previous_projection_hash) = 32),
    CHECK (octet_length(projection_hash) = 32),
    CHECK (jsonb_typeof(refinement) = 'object'),
    CHECK (jsonb_typeof(resulting_projection) = 'object'),
    CHECK (btrim(projector_id) <> ''),
    CHECK (btrim(projector_version) <> ''),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.procedure_run_assessments ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_run_assessments FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.procedure_run_assessments
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.procedure_run_assessments
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.procedure_run_assessments
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.procedure_run_assessments
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.procedure_run_assessments FROM PUBLIC;
GRANT SELECT ON engram.procedure_run_assessments TO engram_app, engram_readonly;
GRANT INSERT ON engram.procedure_run_assessments TO engram_app;
