SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

-- Append-only index of admitted exact Cedar bundles. The mission row lock
-- serializes epoch advancement with request commit and command release.
-- Complete bundle bytes live only in the canonical admitted Event.
CREATE TABLE engram.swarm_execution_policies (
    tenant_id uuid NOT NULL, site_id uuid NOT NULL, purpose text NOT NULL,
    purpose_scope text[] NOT NULL CHECK (purpose_scope=ARRAY[purpose]),
    mission_id uuid NOT NULL,
    policy_epoch numeric(20,0) NOT NULL CHECK (policy_epoch BETWEEN 1 AND 18446744073709551615),
    bundle_sha256 bytea NOT NULL CHECK (octet_length(bundle_sha256)=32),
    event_id uuid NOT NULL,
    PRIMARY KEY (tenant_id,site_id,purpose,mission_id,policy_epoch),
    FOREIGN KEY (tenant_id,site_id,purpose,mission_id) REFERENCES engram.swarm_missions(tenant_id,site_id,purpose,mission_id),
    FOREIGN KEY (tenant_id,site_id,event_id) REFERENCES engram.event_admission_records(tenant_id,site_id,event_id)
);
ALTER TABLE engram.swarm_execution_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.swarm_execution_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY engram_context_guard ON engram.swarm_execution_policies AS RESTRICTIVE FOR ALL TO engram_app,engram_readonly
    USING (engram.context_matches(tenant_id,site_id,purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id,site_id,purpose_scope));
CREATE POLICY engram_app_operation ON engram.swarm_execution_policies AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.swarm_execution_policies AS PERMISSIVE FOR SELECT TO engram_readonly
    USING (true);
REVOKE ALL ON engram.swarm_execution_policies FROM PUBLIC,engram_readonly;
GRANT SELECT,INSERT ON engram.swarm_execution_policies TO engram_app;
CREATE TRIGGER reject_immutable_mutation BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.swarm_execution_policies
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
