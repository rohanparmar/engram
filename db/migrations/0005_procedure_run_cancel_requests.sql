SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE TABLE engram.procedure_run_cancel_requests (
    cancel_request_id uuid PRIMARY KEY,
    execution_id uuid NOT NULL,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    requested_by uuid NOT NULL,
    reason text NOT NULL,
    requested_at timestamptz NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, cancel_request_id),
    UNIQUE (tenant_id, site_id, execution_id),
    FOREIGN KEY (tenant_id, site_id, execution_id)
        REFERENCES engram.procedure_run_reservations (
            tenant_id,
            site_id,
            execution_id
        ),
    FOREIGN KEY (tenant_id, site_id, requested_by)
        REFERENCES engram.actors (
            tenant_id,
            site_id,
            actor_id
        ),
    CHECK (uuid_extract_version(cancel_request_id) IS NOT DISTINCT FROM 7),
    CHECK (uuid_extract_version(execution_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(reason) BETWEEN 1 AND 256),
    CHECK (btrim(reason) = reason),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.procedure_run_cancel_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_run_cancel_requests FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.procedure_run_cancel_requests
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.procedure_run_cancel_requests
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.procedure_run_cancel_requests
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.procedure_run_cancel_requests
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.procedure_run_cancel_requests FROM PUBLIC;
GRANT SELECT ON engram.procedure_run_cancel_requests TO engram_app, engram_readonly;
GRANT INSERT ON engram.procedure_run_cancel_requests TO engram_app;
