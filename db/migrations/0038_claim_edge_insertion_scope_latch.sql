-- Additive insertion exclusion prerequisite; this does not qualify a source,
-- authorize projection, or alter the existing SERIALIZABLE projection owner.
SET LOCAL search_path = pg_catalog;
SET LOCAL ROLE engram_owner;

CREATE FUNCTION engram.lock_claim_edge_insertion_scope()
RETURNS trigger
LANGUAGE plpgsql
SECURITY INVOKER
SET search_path = pg_catalog
AS $function$
BEGIN
    -- Check only the existing scalar receiving scope before any wait. The
    -- unchanged parent guard still proves real parent visibility afterwards.
    IF NEW.claim_edge_contract_version IS DISTINCT FROM 1
        OR engram.current_tenant_id() IS NULL
        OR engram.current_site_id() IS NULL
        OR engram.current_actor_id() IS NULL
        OR engram.current_purpose() IS NULL
        OR NEW.tenant_id IS DISTINCT FROM engram.current_tenant_id()
        OR NEW.site_id IS DISTINCT FROM engram.current_site_id()
        OR NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
    THEN
        RAISE EXCEPTION 'claim edge parent invariant violation'
            USING ERRCODE = '23514';
    END IF;

    -- ponytail: serialize all Edge insertions in one exact scope. Refine only
    -- after measured contention and a separately proved complete-graph protocol.
    -- No graph read occurs here: old non-cycle isolation compatibility remains.
    PERFORM pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtextextended(
        'engram.claim-edge-insertion-scope/v1' || chr(31)
            || NEW.tenant_id::text || chr(31)
            || NEW.site_id::text || chr(31) || NEW.purpose_scope[1],
        0
    ));
    RETURN NEW;
END
$function$;

REVOKE ALL ON FUNCTION engram.lock_claim_edge_insertion_scope()
    FROM PUBLIC, engram_app, engram_readonly;

-- Same-event triggers run by name: scope latch, parent checks, family cycle
-- latch, then database record time. No future reader receives a public permit.
CREATE TRIGGER guard_claim_edge_00_scope_latch
    BEFORE INSERT ON engram.claim_edges
    FOR EACH ROW EXECUTE FUNCTION engram.lock_claim_edge_insertion_scope();
