-- Additive direct-writer exclusion; not qualification or action Authority.
SET LOCAL ROLE engram_owner;
SET LOCAL search_path = pg_catalog;

CREATE FUNCTION engram.lock_homewalk_capability_revocation()
RETURNS trigger
LANGUAGE plpgsql
SECURITY INVOKER
SET search_path = pg_catalog
AS $function$
DECLARE
    token_digest bytea;
    check_round integer;
BEGIN
    -- Repeat the same current scope and visible immutable grant checks after
    -- the wait. No caller-provided digest or new advisory-lock domain is used.
    FOR check_round IN 1..2 LOOP
        IF engram.context_matches(NEW.tenant_id, NEW.site_id, NEW.purpose_scope)
                IS NOT TRUE
            OR NEW.purpose IS DISTINCT FROM engram.current_purpose()
            OR NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]
            OR NEW.revoked_by_actor_id IS DISTINCT FROM engram.current_actor_id()
        THEN
            RAISE EXCEPTION 'Homewalk capability revocation unavailable'
                USING ERRCODE = '42501';
        END IF;

        SELECT g.token_sha256 INTO token_digest
        FROM engram.homewalk_capability_grants AS g
        WHERE g.grant_id = NEW.grant_id
            AND g.tenant_id = NEW.tenant_id AND g.site_id = NEW.site_id
            AND g.purpose = NEW.purpose
            AND g.issuer_actor_id = NEW.revoked_by_actor_id;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'Homewalk capability revocation unavailable'
                USING ERRCODE = '42501';
        END IF;

        IF check_round = 1 THEN
            -- Same signed big-endian first eight SHA-256 bytes as the existing
            -- canonical authorize/revoke owner; do not hash this value again.
            PERFORM pg_catalog.pg_advisory_xact_lock(
                ('x' || pg_catalog.substr(pg_catalog.encode(token_digest, 'hex'), 1, 16))
                    ::bit(64)::bigint
            );
        END IF;
    END LOOP;
    NEW.recorded_at := pg_catalog.clock_timestamp();
    RETURN NEW;
END
$function$;

REVOKE ALL ON FUNCTION engram.lock_homewalk_capability_revocation()
    FROM PUBLIC, engram_app, engram_readonly;

CREATE TRIGGER guard_homewalk_capability_revocation_00_latch
    BEFORE INSERT ON engram.homewalk_capability_revocations
    FOR EACH ROW EXECUTE FUNCTION engram.lock_homewalk_capability_revocation();
