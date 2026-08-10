SET LOCAL ROLE engram_owner;
SET LOCAL search_path = engram, public, pg_catalog;

CREATE TABLE engram.procedure_run_reservations (
    execution_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_proposal_id uuid NOT NULL,
    decision_id uuid NOT NULL,
    idempotency_key text NOT NULL,
    semantic_request_hash bytea NOT NULL,
    decision_input_snapshot_hash text NOT NULL,
    procedure_id text NOT NULL,
    procedure_version text NOT NULL,
    source_procedure_hash text NOT NULL,
    target_binding_hash text NOT NULL,
    robot_id text NOT NULL,
    robot_manifest_version text NOT NULL,
    adapter_id text NOT NULL,
    adapter_version text NOT NULL,
    committed_at timestamptz NOT NULL,
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, execution_id),
    UNIQUE (tenant_id, site_id, idempotency_key),
    UNIQUE (tenant_id, site_id, action_proposal_id, decision_id),
    FOREIGN KEY (tenant_id, site_id, action_proposal_id, decision_id)
        REFERENCES engram.authorization_decisions (
            tenant_id,
            site_id,
            action_proposal_id,
            decision_id
        ),
    CHECK (uuid_extract_version(execution_id) IS NOT DISTINCT FROM 7),
    CHECK (octet_length(idempotency_key) BETWEEN 1 AND 128),
    CHECK (btrim(idempotency_key) = idempotency_key),
    CHECK (octet_length(semantic_request_hash) = 32),
    CHECK (source_procedure_hash ~ '^[0-9a-f]{64}$'),
    CHECK (target_binding_hash ~ '^[0-9a-f]{64}$'),
    CHECK (btrim(decision_input_snapshot_hash) <> ''),
    CHECK (btrim(procedure_id) <> ''),
    CHECK (btrim(procedure_version) <> ''),
    CHECK (robot_id IN ('robot_a', 'robot_b')),
    CHECK (btrim(robot_manifest_version) <> ''),
    CHECK (btrim(adapter_id) <> ''),
    CHECK (btrim(adapter_version) <> ''),
    CHECK (cardinality(purpose_scope) > 0)
);

CREATE TABLE engram.procedure_run_receipts (
    execution_id uuid PRIMARY KEY,
    tenant_id uuid NOT NULL,
    site_id uuid NOT NULL,
    action_outcome_id uuid NOT NULL,
    status engram.action_outcome_status NOT NULL,
    simulation_receipt jsonb NOT NULL,
    response_receipt jsonb NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    purpose_scope text[] NOT NULL,
    UNIQUE (tenant_id, site_id, execution_id),
    UNIQUE (tenant_id, site_id, action_outcome_id),
    FOREIGN KEY (tenant_id, site_id, execution_id)
        REFERENCES engram.procedure_run_reservations (
            tenant_id,
            site_id,
            execution_id
        ),
    FOREIGN KEY (tenant_id, site_id, action_outcome_id)
        REFERENCES engram.action_outcomes (
            tenant_id,
            site_id,
            action_outcome_id
        ),
    CHECK (jsonb_typeof(simulation_receipt) = 'object'),
    CHECK (jsonb_typeof(response_receipt) = 'object'),
    CHECK (cardinality(purpose_scope) > 0)
);

ALTER TABLE engram.procedure_run_reservations ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_run_reservations FORCE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_run_receipts ENABLE ROW LEVEL SECURITY;
ALTER TABLE engram.procedure_run_receipts FORCE ROW LEVEL SECURITY;

CREATE POLICY engram_context_guard ON engram.procedure_run_reservations
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.procedure_run_reservations
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.procedure_run_reservations
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE POLICY engram_context_guard ON engram.procedure_run_receipts
    AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly
    USING (engram.context_matches(tenant_id, site_id, purpose_scope))
    WITH CHECK (engram.context_matches(tenant_id, site_id, purpose_scope));
CREATE POLICY engram_app_operation ON engram.procedure_run_receipts
    AS PERMISSIVE FOR ALL TO engram_app
    USING (true) WITH CHECK (true);
CREATE POLICY engram_readonly_operation ON engram.procedure_run_receipts
    AS PERMISSIVE FOR SELECT TO engram_readonly USING (true);

CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.procedure_run_reservations
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();
CREATE TRIGGER reject_immutable_mutation
    BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.procedure_run_receipts
    FOR EACH STATEMENT EXECUTE FUNCTION engram.reject_immutable_mutation();

REVOKE ALL ON engram.procedure_run_reservations FROM PUBLIC;
REVOKE ALL ON engram.procedure_run_receipts FROM PUBLIC;
GRANT SELECT ON engram.procedure_run_reservations TO engram_app, engram_readonly;
GRANT SELECT ON engram.procedure_run_receipts TO engram_app, engram_readonly;
GRANT INSERT ON engram.procedure_run_reservations TO engram_app;
GRANT INSERT ON engram.procedure_run_receipts TO engram_app;
