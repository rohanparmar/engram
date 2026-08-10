SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

ALTER TABLE engram.procedure_run_assessments
    ADD CONSTRAINT procedure_run_assessments_scoped_assessment_key
    UNIQUE (tenant_id, site_id, execution_id, assessment_id);

CREATE TABLE engram.procedure_assessment_access_receipts (
    assessment_id uuid PRIMARY KEY,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    receipt jsonb NOT NULL,
    receipt_hash bytea NOT NULL,
    purpose_scope text[] NOT NULL,
    FOREIGN KEY (tenant_id, site_id, execution_id, assessment_id)
        REFERENCES engram.procedure_run_assessments (
            tenant_id,
            site_id,
            execution_id,
            assessment_id
        ),
    CHECK (uuid_extract_version(assessment_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(execution_id) IS NOT DISTINCT FROM 7),
    CHECK (jsonb_typeof(receipt) = 'object'),
    CHECK (octet_length(receipt_hash) = 32),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE INDEX procedure_assessment_access_receipts_execution_idx
    ON engram.procedure_assessment_access_receipts (
        tenant_id,
        site_id,
        execution_id,
        assessment_id
    );

ALTER TABLE engram.procedure_assessment_access_receipts ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_assessment_access_receipts FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.procedure_assessment_access_receipts
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.procedure_assessment_access_receipts
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.procedure_assessment_access_receipts
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE
    ON engram.procedure_assessment_access_receipts
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.procedure_assessment_access_receipts FROM PUBLIC;
GRANT SELECT ON engram.procedure_assessment_access_receipts TO engram_app, engram_readonly;
GRANT INSERT ON engram.procedure_assessment_access_receipts TO engram_app;
